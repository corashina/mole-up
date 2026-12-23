//! The mole's explosive charge: a round cartoon bomb with a fuse that burns down.

use std::f32::consts::PI;

use glam::{Mat4, Quat, Vec3, vec3};

use crate::mesh::{Material, Mesh, Surface};
use crate::palette;
use crate::shader::MAX_JOINTS;

/// The charge is planted at the middle of the mole, and this far below lies the floor.
const FLOOR: f32 = -0.32;
const SIZE: f32 = 0.18;
/// Joints: the bomb is 0, then the fuse from the bomb to its tip, then the flame.
const LENGTHS: usize = 6;
const FLAME: usize = LENGTHS + 1;

/// Points on the fuse, from 0 at the bomb to 1 at the tip.
fn fuse(along: f32) -> Vec3 {
    let turn = along * 1.3 * PI;
    let neck = vec3(0.0, FLOOR + SIZE * 2.0 + 0.03, 0.0);
    neck + vec3(
        0.11 * (1.0 - turn.cos()),
        0.16 * along + 0.09 * turn.sin(),
        0.05 * along,
    )
}

/// Lies on the floor below the origin, about 0.4 m wide.
#[inline(never)]
pub fn build() -> Mesh {
    let mut m = Mesh::new();
    let middle = vec3(0.0, FLOOR + SIZE, 0.0);
    let bomb = Surface::new(palette::MOLE_FUR, Material::Shiny);
    let round = |from: f32, to: f32, size: f32| -> Vec<(f32, f32)> {
        (0..=6)
            .map(|i| {
                let (sin, cos) = (PI * (from + (to - from) * i as f32 / 6.0)).sin_cos();
                (size * sin, -size * cos)
            })
            .collect()
    };
    m.lathe(middle, &round(0.0, 1.0, SIZE), 14, bomb);
    m.lathe(
        middle,
        &round(0.42, 0.58, SIZE * 1.035),
        14,
        Surface::paint(palette::CLAW),
    );
    m.lathe(
        middle + Vec3::Y * SIZE * 0.93,
        &[(0.065, 0.0), (0.065, 0.045), (0.045, 0.055), (0.0, 0.055)],
        12,
        Surface::new(palette::METAL, Material::Shiny),
    );
    for i in 0..LENGTHS {
        let ends = [i, i + 1].map(|k| (fuse(k as f32 / LENGTHS as f32), 0.014));
        let rope = Surface::new(palette::WOOD_LIGHT, Material::Soft);
        m.tube(&ends, 5, rope.joint(i as u8 + 1));
    }
    let glow = |color| Surface::new(color, Material::Glow).joint(FLAME as u8);
    m.ball(
        Vec3::ZERO,
        Vec3::splat(0.026),
        Quat::IDENTITY,
        5,
        glow(palette::EYE_WHITE),
    );
    // Four crossed points make a star from every side.
    for (x, z) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let to = vec3(x, 1.0, z) * 0.045;
        let path = [(-to, 0.002), (Vec3::ZERO, 0.02), (to, 0.002)];
        m.tube(&path, 5, glow(palette::HAZARD));
    }
    m
}

/// Where the flame is, for sparks. `left` goes from 1 when the fuse is lit to 0 at the bang.
pub fn flame(left: f32) -> Vec3 {
    fuse(left.clamp(0.0, 1.0))
}

/// The bomb and what is left of its fuse at a place.
pub fn pose(left: f32, place: Mat4) -> [Mat4; MAX_JOINTS] {
    let left = left.clamp(0.0, 1.0);
    // It swells faster and faster, as if it held its breath.
    let burnt = 1.0 - left;
    let swell = 1.0 + 0.1 * burnt * (burnt * burnt * 60.0).sin().max(0.0);
    let floor = Vec3::Y * FLOOR;
    let place = place
        * Mat4::from_translation(floor)
        * Mat4::from_scale(Vec3::splat(swell))
        * Mat4::from_translation(-floor);
    let mut joints = [place; MAX_JOINTS];
    for (i, joint) in joints[1..=LENGTHS].iter_mut().enumerate() {
        let part = (left * LENGTHS as f32 - i as f32).clamp(0.0, 1.0);
        let start = fuse(i as f32 / LENGTHS as f32);
        *joint = place
            * Mat4::from_translation(start)
            * Mat4::from_scale(Vec3::splat(part))
            * Mat4::from_translation(-start);
    }
    let flicker = 1.0 + 0.3 * (left * 260.0).sin();
    joints[FLAME] = place
        * Mat4::from_translation(flame(left))
        * Mat4::from_rotation_y(left * 90.0)
        * Mat4::from_scale(Vec3::splat(flicker));
    joints
}

#[cfg(test)]
mod tests {
    use super::*;

    fn top(left: f32) -> f32 {
        let joints = pose(left, Mat4::IDENTITY);
        let rope = |v: &&crate::mesh::Vertex| (1..=LENGTHS).contains(&(v.info[1] as usize));
        build()
            .vertices
            .iter()
            .filter(rope)
            .map(|v| joints[v.info[1] as usize].transform_point3(v.position()).x)
            .fold(0.0, f32::max)
    }

    #[test]
    fn the_fuse_gets_shorter() {
        let m = build();
        assert!(m.triangle_count() < 1_100, "{}", m.triangle_count());
        let (low, _) = m.bounds().expect("it has corners");
        assert!((low.y - FLOOR).abs() < 0.01, "it lies on the floor: {low}");
        assert!(top(1.0) > top(0.4) && top(0.4) > top(0.1));
        for left in [0.0, 0.5, 1.0] {
            let all = pose(left, Mat4::IDENTITY);
            assert!(all.iter().all(|m| m.is_finite()));
        }
    }
}
