//! The garden in patches, so that a frame draws only what is in the picture.

use std::ops::Range;

use glam::{Mat4, Vec3};
use mole_art::mesh::Mesh;

use crate::gl::ball_seen;

/// Side of a patch in metres.
const SIDE: f32 = 9.0;
/// Patches from the middle to the edge. The outermost ones hold everything beyond, because the
/// hills and houses around the plot have few triangles.
const REACH: i32 = 2;
/// Things sink when the soil under them goes, so a patch reaches a little farther than its mesh.
const SINK: f32 = 1.0;

pub struct Patch {
    triangles: Range<u32>,
    middle: Vec3,
    radius: f32,
}

/// Sorts the triangles of `mesh` by where they are, and returns the patches in that order.
pub fn sort(mesh: &mut Mesh) -> Vec<Patch> {
    let cell = |x: f32| ((x / SIDE).round() as i32).clamp(-REACH, REACH);
    let mut all: Vec<((i32, i32), [u32; 3])> = mesh
        .indices
        .chunks_exact(3)
        .map(|t| {
            let corner = |i: usize| mesh.vertices[t[i] as usize].position();
            let middle = (corner(0) + corner(1) + corner(2)) / 3.0;
            ((cell(middle.x), cell(middle.z)), [t[0], t[1], t[2]])
        })
        .collect();
    all.sort_by_key(|(cell, _)| *cell);
    let mut patches = Vec::new();
    let mut start = 0;
    for patch in all.chunk_by(|a, b| a.0 == b.0) {
        let places = || {
            patch
                .iter()
                .flat_map(|(_, t)| t)
                .map(|&i| mesh.vertices[i as usize].position())
        };
        let lo = places().fold(Vec3::MAX, Vec3::min);
        let hi = places().fold(Vec3::MIN, Vec3::max);
        let end = start + patch.len() as u32;
        patches.push(Patch {
            triangles: start..end,
            middle: lo.midpoint(hi),
            radius: lo.distance(hi) * 0.5 + SINK,
        });
        start = end;
    }
    mesh.indices.clear();
    mesh.indices.extend(all.iter().flat_map(|(_, t)| t));
    patches
}

/// The triangles in the picture, as few ranges as possible.
pub fn seen(patches: &[Patch], view_proj: &Mat4) -> Vec<Range<u32>> {
    let mut all: Vec<Range<u32>> = Vec::new();
    for p in patches {
        if !ball_seen(view_proj, p.middle, p.radius) {
            continue;
        }
        match all.last_mut() {
            Some(last) if last.end == p.triangles.start => last.end = p.triangles.end,
            _ => all.push(p.triangles.clone()),
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::{proj::opengl, view};
    use mole_art::mesh::Surface;
    use mole_art::palette;

    #[test]
    fn a_look_to_one_side_leaves_out_the_other() {
        let mut mesh = Mesh::new();
        for x in [-15.0, 15.0, -16.0] {
            mesh.block(
                Vec3::X * x,
                Vec3::ONE,
                0.0,
                Surface::paint(palette::DOOR_RED),
            );
        }
        let total = mesh.triangle_count() as u32;
        let patches = sort(&mut mesh);
        assert_eq!(mesh.triangle_count() as u32, total);
        assert_eq!(patches.len(), 2);
        let look = |to: Vec3| {
            opengl::perspective(1.2, 1.6, 0.1, 100.0) * view::look_at_mat4(Vec3::ZERO, to, Vec3::Y)
        };
        let left = 0..total / 3 * 2;
        assert_eq!(seen(&patches, &look(Vec3::NEG_X)), vec![left.clone()]);
        let right = left.end..total;
        assert_eq!(seen(&patches, &look(Vec3::X)), vec![right]);
    }
}
