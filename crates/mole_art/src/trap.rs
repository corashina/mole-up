//! The gardener's snap trap: two toothed jaws, a plate with a cheese, and a red light.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec3, vec3};

use crate::mesh::{Material, Mesh, Surface};
use crate::palette;
use crate::shader::MAX_JOINTS;

/// Joints: the base is 0 and the jaws are 1 and 2.
const SIDES: [f32; 2] = [1.0, -1.0];
const HINGE: Vec3 = vec3(0.0, 0.07, 0.0);
const REACH: f32 = 0.34;

/// Lies flat, 0.8 m wide, with its lowest point at the origin. Exaggerated, so that a mole sees it
/// in lamp light.
#[inline(never)]
pub fn build() -> Mesh {
    let mut m = Mesh::new();
    let steel = Surface::new(palette::METAL, Material::Shiny);
    let dark = Surface::new(palette::METAL_DARK, Material::Shiny);
    m.lathe(
        Vec3::ZERO,
        &[
            (0.0, 0.0),
            (0.30, 0.0),
            (0.32, 0.03),
            (0.28, 0.06),
            (0.0, 0.06),
        ],
        16,
        dark,
    );
    // The plate and its bait.
    m.lathe(
        vec3(0.0, 0.06, 0.0),
        &[(0.15, 0.0), (0.16, 0.025), (0.13, 0.04), (0.0, 0.045)],
        12,
        Surface::paint(palette::HAZARD),
    );
    m.block(
        vec3(0.0, 0.14, 0.0),
        vec3(0.12, 0.08, 0.10),
        0.015,
        Surface::paint(palette::PIPE_GAS),
    );
    for x in SIDES {
        // Springs at both ends of the hinge, one with the light.
        m.ball(
            vec3(0.0, 0.07, 0.36 * x),
            vec3(0.09, 0.07, 0.07),
            Quat::IDENTITY,
            5,
            steel,
        );
    }
    m.ball(
        vec3(0.0, 0.16, 0.36),
        Vec3::splat(0.035),
        Quat::IDENTITY,
        5,
        Surface::new(palette::ALERT, Material::Glow),
    );
    for (i, side) in SIDES.into_iter().enumerate() {
        let joint = i as u8 + 1;
        // Built lying open; closing turns it up about the hinge.
        let at = |a: f32, r: f32, up: f32| HINGE + vec3(side * r * a.sin(), up, r * a.cos());
        let arc: Vec<(Vec3, f32)> = (0..=8)
            .map(|k| (at(PI * k as f32 / 8.0, REACH, 0.0), 0.024))
            .collect();
        m.tube(&arc, 6, steel.joint(joint));
        for k in 1..7 {
            let a = PI * k as f32 / 7.0;
            let path = [(at(a, REACH, 0.0), 0.030), (at(a, REACH, 0.11), 0.006)];
            m.tube(&path, 5, Surface::paint(palette::CLAW).joint(joint));
        }
    }
    m
}

/// The jaws at a place. `open` is 0 when they are shut and 1 when the trap is armed.
pub fn pose(open: f32, place: Mat4) -> [Mat4; MAX_JOINTS] {
    let mut joints = [place; MAX_JOINTS];
    // Armed jaws stay a little up, so that the teeth show from the side.
    let up = (1.0 - open.clamp(0.0, 1.0)) * 0.21 + 0.035;
    for (joint, side) in joints[1..].iter_mut().zip(SIDES) {
        *joint = place
            * Mat4::from_translation(HINGE)
            * Mat4::from_rotation_z(side * up * TAU)
            * Mat4::from_translation(-HINGE);
    }
    joints
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jaws_open_wide_and_shut_upwards() {
        let m = build();
        assert!(m.triangle_count() < 1_500, "{}", m.triangle_count());
        let size = |open: f32| {
            let joints = pose(open, Mat4::IDENTITY);
            m.vertices
                .iter()
                .map(|v| joints[v.info[1] as usize].transform_point3(v.position()))
                .fold(Vec3::ZERO, |most, p| most.max(p.abs()))
        };
        let (armed, shut) = (size(1.0), size(0.0));
        assert!(armed.x > 0.33 && armed.y < 0.3, "{armed}");
        assert!(shut.x < armed.x && shut.y > 0.35, "{shut}");
    }
}
