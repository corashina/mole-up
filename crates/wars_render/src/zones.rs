//! Sorts a large mesh by place, so that a picture can leave out what is behind the eye.

use std::ops::Range;

use glam::{Mat4, Vec3};
use wars_art::coarse;
use wars_art::mesh::Mesh;

use crate::gl::ball_seen;
use crate::runs::{Need, joined, runs};

/// Side of a zone in metres.
const SIZE: f32 = 5.0;
/// Everything beyond this many zones from the middle belongs to the last one on that side.
const LAST: f32 = 5.0;
/// Room for things that fall into holes or lean, in metres.
const SLACK: f32 = 1.5;

/// Zones that are farther than the first number from the eye show a copy with fewer corners. In the
/// copy, corners closer to each other than the second number are one. Both in metres.
const LEVELS: [(f32, f32); 2] = [(7.0, 0.12), (14.0, 0.24)];

/// The triangles of one zone and a ball around them.
struct Zone {
    /// In full, then the copy of each level.
    versions: [Range<u32>; LEVELS.len() + 1],
    middle: Vec3,
    radius: f32,
}

#[derive(Default)]
pub struct Zones(Vec<Zone>);

impl Zones {
    /// Puts the triangles of each zone next to each other, and the copies for the distance after
    /// them.
    pub fn sort(mesh: &mut Mesh) -> Self {
        let (mut zones, mut end) = (Self::split(mesh, 0..mesh.triangle_count() as u32), 0);
        // Level by level, so that zones next to each other are one range.
        for (number, (_, cell)) in LEVELS.into_iter().enumerate() {
            for zone in &mut zones {
                let own = &zone.versions[0];
                let own = own.start as usize * 3..own.end as usize * 3;
                let from = mesh.triangle_count() as u32;
                coarse::add(mesh, own, cell);
                end = mesh.triangle_count() as u32;
                zone.versions[number + 1] = from..end;
            }
        }
        debug_assert_eq!(end, mesh.triangle_count() as u32);
        Self(zones)
    }

    /// The same without copies, for [`Self::near`].
    pub fn only(mesh: &mut Mesh) -> Self {
        Self::part(mesh, 0..mesh.triangle_count() as u32)
    }

    /// The same for some of the triangles. The others keep their places.
    pub fn part(mesh: &mut Mesh, triangles: Range<u32>) -> Self {
        Self(Self::split(mesh, triangles))
    }

    fn split(mesh: &mut Mesh, triangles: Range<u32>) -> Vec<Zone> {
        let mut start = triangles.start;
        let triangles = triangles.start as usize * 3..triangles.end as usize * 3;
        let at = |i: u32| mesh.vertices[i as usize].position();
        let place = |t: &[u32; 3]| {
            let middle = (at(t[0]) + at(t[1]) + at(t[2])) / 3.0;
            let cell = |v: f32| (v / SIZE).round().clamp(-LAST, LAST) as i32;
            (cell(middle.x), cell(middle.z))
        };
        let mut all: Vec<[u32; 3]> = mesh.indices[triangles.clone()]
            .chunks_exact(3)
            .map(|t| [t[0], t[1], t[2]])
            .collect();
        all.sort_by_cached_key(place);
        let zones = all
            .chunk_by(|a, b| place(a) == place(b))
            .map(|own| {
                let corners = || own.iter().flatten().map(|&i| at(i));
                let lo = corners().fold(Vec3::MAX, Vec3::min);
                let hi = corners().fold(Vec3::MIN, Vec3::max);
                let from = start;
                start += own.len() as u32;
                Zone {
                    versions: std::array::from_fn(|_| from..start),
                    middle: (lo + hi) * 0.5,
                    radius: lo.distance(hi) * 0.5 + SLACK,
                }
            })
            .collect();
        mesh.indices[triangles].copy_from_slice(all.as_flattened());
        zones
    }

    /// The triangles in zones that reach into `reach` metres around the eye.
    pub fn near(&self, camera: &Mat4, eye: Vec3, reach: f32) -> Vec<Range<u32>> {
        let parts = self.0.iter().map(|zone| {
            let near = eye.distance(zone.middle) < zone.radius - SLACK + reach;
            let seen = near && ball_seen(camera, zone.middle, zone.radius);
            let need = if seen { Need::Draw } else { Need::Harmless };
            (zone.versions[0].clone(), need)
        });
        joined(parts, 2500)
    }

    /// The triangles to draw for a look from `eye`, as few ranges as possible.
    pub fn seen(&self, camera: &Mat4, eye: Vec3) -> Vec<Range<u32>> {
        runs(self.0.iter().flat_map(|zone| {
            let seen = ball_seen(camera, zone.middle, zone.radius);
            let away = eye.distance(zone.middle) - zone.radius;
            let wanted = LEVELS.iter().filter(|(from, _)| away > *from).count();
            let need = move |version| match seen {
                false => Need::Harmless,
                true if wanted == version => Need::Draw,
                true => Need::Never,
            };
            (0..)
                .zip(&zone.versions)
                .map(move |(i, v)| (v.clone(), need(i)))
        }))
    }
}
