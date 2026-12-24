//! Sorts a large mesh by place, so that a picture can leave out what is behind the eye.

use std::ops::Range;

use glam::{Mat4, Vec3};
use wars_art::coarse;
use wars_art::mesh::Mesh;

use crate::gl::ball_seen;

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
        let at = |i: u32| mesh.vertices[i as usize].position();
        let place = |t: &[u32; 3]| {
            let middle = (at(t[0]) + at(t[1]) + at(t[2])) / 3.0;
            let cell = |v: f32| (v / SIZE).round().clamp(-LAST, LAST) as i32;
            (cell(middle.x), cell(middle.z))
        };
        let mut all: Vec<[u32; 3]> = mesh
            .indices
            .chunks_exact(3)
            .map(|t| [t[0], t[1], t[2]])
            .collect();
        all.sort_by_cached_key(place);
        let mut start = 0;
        let mut zones: Vec<Zone> = all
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
        mesh.indices = all.concat();
        // Level by level, so that zones next to each other are one range.
        for (number, (_, cell)) in LEVELS.into_iter().enumerate() {
            for zone in &mut zones {
                let own = &zone.versions[0];
                let own = own.start as usize * 3..own.end as usize * 3;
                let from = mesh.triangle_count() as u32;
                coarse::add(mesh, own, cell);
                zone.versions[number + 1] = from..mesh.triangle_count() as u32;
            }
        }
        Self(zones)
    }

    /// The triangles to draw for a look from `eye`, as few ranges as possible.
    pub fn seen(&self, camera: &Mat4, eye: Vec3) -> Vec<Range<u32>> {
        let mut wanted: Vec<&Range<u32>> = self
            .0
            .iter()
            .filter(|zone| ball_seen(camera, zone.middle, zone.radius))
            .map(|zone| {
                let away = eye.distance(zone.middle) - zone.radius;
                &zone.versions[LEVELS.iter().filter(|(from, _)| away > *from).count()]
            })
            .collect();
        wanted.sort_by_key(|r| r.start);
        let mut out: Vec<Range<u32>> = Vec::new();
        for next in wanted {
            match out.last_mut() {
                Some(last) if last.end == next.start => last.end = next.end,
                _ => out.push(next.clone()),
            }
        }
        out
    }
}
