//! Sorts a large mesh by place, so that a picture can leave out what is behind the eye.

use std::ops::Range;

use glam::{Mat4, Vec3};
use mole_art::mesh::Mesh;

use crate::gl::ball_seen;

/// Side of a zone in metres.
const SIZE: f32 = 9.0;
/// Everything beyond this many zones from the middle belongs to the last one on that side.
const LAST: f32 = 3.0;
/// Room for things that fall into holes or lean, in metres.
const SLACK: f32 = 1.5;

/// The triangles of one zone and a ball around them.
struct Zone {
    triangles: Range<u32>,
    middle: Vec3,
    radius: f32,
}

#[derive(Default)]
pub struct Zones(Vec<Zone>);

impl Zones {
    /// Puts the triangles of each zone next to each other.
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
        all.sort_by_key(place);
        let mut start = 0;
        let zones = all
            .chunk_by(|a, b| place(a) == place(b))
            .map(|own| {
                let corners = || own.iter().flatten().map(|&i| at(i));
                let lo = corners().fold(Vec3::MAX, Vec3::min);
                let hi = corners().fold(Vec3::MIN, Vec3::max);
                let from = start;
                start += own.len() as u32;
                Zone {
                    triangles: from..start,
                    middle: (lo + hi) * 0.5,
                    radius: lo.distance(hi) * 0.5 + SLACK,
                }
            })
            .collect();
        mesh.indices = all.concat();
        Self(zones)
    }

    /// The triangles to draw, as few ranges as possible.
    pub fn seen(&self, camera: &Mat4) -> Vec<Range<u32>> {
        let mut out: Vec<Range<u32>> = Vec::new();
        for zone in &self.0 {
            if !ball_seen(camera, zone.middle, zone.radius) {
                continue;
            }
            match out.last_mut() {
                Some(last) if last.end == zone.triangles.start => last.end = zone.triangles.end,
                _ => out.push(zone.triangles.clone()),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::{proj::opengl, view};
    use mole_art::mesh::Surface;
    use mole_art::palette;

    #[test]
    fn what_is_behind_the_eye_is_left_out() {
        let mut mesh = Mesh::new();
        let paint = Surface::paint(palette::DOOR_RED);
        for x in [-20.0, 20.0, -20.0, 20.0] {
            mesh.block(Vec3::X * x, Vec3::ONE, 0.03, paint);
        }
        let all = mesh.triangle_count() as u32;
        let zones = Zones::sort(&mut mesh);
        assert_eq!(mesh.triangle_count() as u32, all);
        let look = |to: Vec3| {
            opengl::perspective(1.2, 1.7, 0.1, 100.0) * view::look_to_mat4(Vec3::ZERO, to, Vec3::Y)
        };
        let half = all / 2;
        let range = |(from, to)| from..to;
        assert!(
            zones
                .seen(&look(Vec3::NEG_X))
                .into_iter()
                .eq([(0, half)].map(range))
        );
        assert!(
            zones
                .seen(&look(Vec3::X))
                .into_iter()
                .eq([(half, all)].map(range))
        );
        assert!(zones.seen(&look(Vec3::Z)).is_empty());
    }
}
