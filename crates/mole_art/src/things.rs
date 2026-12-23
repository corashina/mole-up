//! What flies through a fight or stands in the gardens for it. Fronts look along -Z.

use crate::mesh::{Grain, Material, Mesh, Surface};
use crate::palette;
use crate::soil;
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThingKind {
    /// Thrown by hand. The origin is the middle of everything that flies.
    Rock,
    /// Thrown by the catapult.
    Stone,
    Piano,
    Bathtub,
    /// Stands with its foot at the origin. Its arm is [`ARM`].
    Catapult,
    /// The origin is the hatch in its belly.
    Plane,
    /// A pile that lies on the lawn.
    Planks,
}

/// The joint that turns. Everything else is on joint 0.
pub const ARM: u8 = 1;
/// The axle of the catapult's arm.
const AXLE: Vec3 = Vec3::new(0.0, 0.72, 0.0);

impl ThingKind {
    pub const ALL: [Self; 7] = [
        Self::Rock,
        Self::Stone,
        Self::Piano,
        Self::Bathtub,
        Self::Catapult,
        Self::Plane,
        Self::Planks,
    ];

    /// Middle and radius of a ball around it.
    pub fn ball(self) -> (Vec3, f32) {
        match self {
            Self::Rock => (Vec3::ZERO, 0.2),
            Self::Stone => (Vec3::ZERO, 0.4),
            Self::Piano | Self::Bathtub => (Vec3::ZERO, 1.2),
            Self::Catapult => (Vec3::Y * 0.8, 1.9),
            Self::Plane => (Vec3::ZERO, 4.5),
            Self::Planks => (Vec3::ZERO, 1.2),
        }
    }
}

pub fn mesh(kind: ThingKind) -> Mesh {
    match kind {
        ThingKind::Rock => soil::rock(0.13, 4),
        ThingKind::Stone => soil::rock(0.3, 11),
        ThingKind::Piano => piano(),
        ThingKind::Bathtub => bathtub(),
        ThingKind::Catapult => catapult(),
        ThingKind::Plane => plane(),
        ThingKind::Planks => planks(),
    }
}

/// Matrices for the joints. `bend` turns the arm back, in radians: 0 is upright.
pub fn pose(bend: f32, root: Mat4) -> [Mat4; 2] {
    let arm =
        Mat4::from_translation(AXLE) * Mat4::from_rotation_x(bend) * Mat4::from_translation(-AXLE);
    [root, root * arm]
}

fn piano() -> Mesh {
    let mut m = Mesh::new();
    let wood = Surface::new(
        palette::CABLE_BLACK.mix(palette::ROOF_PLUM, 0.35),
        Material::Shiny,
    );
    let gold = Surface::new(palette::MONEY, Material::Shiny);
    let v = Vec3::new;
    m.block(v(0.0, 0.0, 0.08), v(1.35, 1.15, 0.42), 0.05, wood);
    m.block(v(0.0, -0.1, -0.26), v(1.35, 0.12, 0.34), 0.03, wood);
    m.block(
        v(0.0, -0.03, -0.27),
        v(1.2, 0.05, 0.24),
        0.01,
        Surface::paint(palette::EYE_WHITE),
    );
    for i in 0..9 {
        if i % 4 != 2 {
            let x = -0.52 + i as f32 * 0.13;
            m.block(v(x, 0.01, -0.23), v(0.06, 0.05, 0.14), 0.01, wood);
        }
    }
    for x in [-0.6, 0.6] {
        m.beam(
            v(x, -0.12, -0.36),
            v(x, -0.58, -0.36),
            (0.1, 0.1),
            0.7,
            0.01,
            wood,
        );
        m.ball(
            v(x * 0.7, 0.32, -0.14),
            Vec3::splat(0.05),
            Quat::IDENTITY,
            5,
            gold,
        );
    }
    m
}

fn bathtub() -> Mesh {
    let mut m = Mesh::new();
    let white = Surface::new(palette::EYE_WHITE, Material::Shiny);
    let gold = Surface::new(palette::MONEY, Material::Shiny);
    // Up the outside and down the inside.
    let profile = [
        (0.0, -0.33),
        (0.3, -0.33),
        (0.42, -0.1),
        (0.5, 0.3),
        (0.54, 0.34),
        (0.48, 0.36),
        (0.36, -0.05),
        (0.0, -0.18),
    ];
    m.lathe(Vec3::ZERO, &profile, 18, white);
    m.bend_from(0, |p| p * Vec3::new(1.5, 1.0, 1.0));
    for (x, z) in [(-0.4, -0.22), (0.4, -0.22), (-0.4, 0.22), (0.4, 0.22)] {
        m.ball(
            Vec3::new(x, -0.38, z),
            Vec3::splat(0.09),
            Quat::IDENTITY,
            5,
            gold,
        );
    }
    m.tube(
        &[
            (Vec3::new(0.72, 0.3, 0.0), 0.035),
            (Vec3::new(0.7, 0.55, 0.0), 0.035),
            (Vec3::new(0.52, 0.56, 0.0), 0.03),
        ],
        8,
        gold,
    );
    m
}

fn catapult() -> Mesh {
    let mut m = Mesh::new();
    let v = Vec3::new;
    let dark = Surface::wood(palette::WOOD_DARK, Grain::Z);
    let light = Surface::wood(palette::WOOD_LIGHT, Grain::Y);
    let rope = Surface::new(palette::ROOT, Material::Cloth);
    for x in [-0.45, 0.45] {
        m.block(v(x, 0.14, 0.0), v(0.14, 0.16, 2.0), 0.02, dark);
        m.beam(
            v(x, 0.2, -0.75),
            v(x, 1.0, -0.12),
            (0.1, 0.1),
            0.9,
            0.01,
            light,
        );
        m.beam(
            v(x, 0.2, 0.35),
            v(x, 0.95, -0.05),
            (0.1, 0.1),
            0.9,
            0.01,
            light,
        );
        for z in [-0.75, 0.75] {
            // A wheel lies on its side as a lathe and is stood up.
            let start = m.vertices.len();
            let profile = [
                (0.0, -0.05),
                (0.2, -0.05),
                (0.24, 0.0),
                (0.2, 0.05),
                (0.0, 0.05),
            ];
            m.lathe(Vec3::ZERO, &profile, 14, dark);
            let stand = Quat::from_rotation_z(TAU / 4.0);
            let at = v(x * 1.32, 0.24, z);
            m.transform_from(start, glam::Affine3A::from_rotation_translation(stand, at));
        }
    }
    for z in [-0.85, 0.85] {
        m.block(v(0.0, 0.14, z), v(1.0, 0.14, 0.12), 0.02, dark);
    }
    m.block(v(0.0, 1.0, -0.12), v(1.05, 0.14, 0.16), 0.02, dark);
    m.tube(
        &[(v(-0.45, AXLE.y, 0.0), 0.09), (v(0.45, AXLE.y, 0.0), 0.09)],
        8,
        rope,
    );
    // The arm, standing upright.
    let arm = Surface {
        joint: ARM,
        ..light
    };
    m.beam(
        AXLE - Vec3::Y * 0.1,
        AXLE + Vec3::Y * 1.05,
        (0.13, 0.13),
        0.75,
        0.015,
        arm,
    );
    let bowl = [
        (0.0, -0.12),
        (0.17, -0.06),
        (0.24, 0.08),
        (0.18, 0.08),
        (0.0, -0.02),
    ];
    let start = m.vertices.len();
    m.lathe(Vec3::ZERO, &bowl, 12, Surface { joint: ARM, ..dark });
    let faces = Quat::from_rotation_x(-TAU / 4.0);
    let at = AXLE + v(0.0, 1.12, -0.1);
    m.transform_from(start, glam::Affine3A::from_rotation_translation(faces, at));
    m
}

fn plane() -> Mesh {
    let mut m = Mesh::new();
    let v = Vec3::new;
    let red = Surface::new(palette::DOOR_RED, Material::Shiny);
    let cream = Surface::paint(palette::TRIM_CREAM);
    let dark = Surface::paint(palette::CABLE_BLACK);
    let hull = [
        (v(0.0, 0.75, -2.3), 0.45),
        (v(0.0, 0.8, -1.7), 0.7),
        (v(0.0, 0.85, 0.2), 0.75),
        (v(0.0, 1.0, 1.8), 0.4),
        (v(0.0, 1.15, 3.0), 0.15),
    ];
    m.tube(&hull, 14, red);
    for y in [0.35, 1.75] {
        m.block(v(0.0, y, -0.7), v(7.4, 0.1, 1.1), 0.03, cream);
    }
    for x in [-2.6, -1.1, 1.1, 2.6] {
        m.beam(
            v(x, 0.35, -0.8),
            v(x, 1.75, -0.8),
            (0.08, 0.08),
            1.0,
            0.01,
            dark,
        );
    }
    m.block(v(0.0, 1.2, 2.8), v(2.4, 0.08, 0.6), 0.02, cream);
    m.block(v(0.0, 1.65, 2.85), v(0.08, 0.95, 0.6), 0.02, red);
    m.ball(
        v(0.0, 0.75, -2.8),
        v(0.16, 0.16, 0.25),
        Quat::IDENTITY,
        6,
        dark,
    );
    m.block(v(0.0, 0.75, -2.85), v(1.9, 0.14, 0.05), 0.01, dark);
    m
}

fn planks() -> Mesh {
    let mut m = Mesh::new();
    for i in 0..7 {
        let (row, k) = (i / 3, i % 3);
        let turn = if row == 1 { 0.12 } else { -0.05 * i as f32 };
        let tone = palette::WOOD_LIGHT.shade(0.9 + 0.05 * (i % 4) as f32);
        let start = m.vertices.len();
        m.block(
            Vec3::ZERO,
            Vec3::new(1.9, 0.07, 0.24),
            0.012,
            Surface::wood(tone, Grain::X),
        );
        let at = Vec3::new(
            0.04 * k as f32,
            0.04 + 0.08 * row as f32,
            0.27 * (k as f32 - 1.0),
        );
        m.transform_from(
            start,
            glam::Affine3A::from_rotation_translation(Quat::from_rotation_y(turn), at),
        );
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::house::tests::sound;

    #[test]
    fn things_are_sound_cheap_and_inside_their_ball() {
        for kind in ThingKind::ALL {
            let m = mesh(kind);
            sound(&format!("{kind:?}"), &m);
            assert!(
                m.triangle_count() < 3_000,
                "{kind:?}: {}",
                m.triangle_count()
            );
            let (middle, radius) = kind.ball();
            for bend in [0.0, 1.5] {
                let joints = pose(bend, Mat4::IDENTITY);
                for v in &m.vertices {
                    let p = joints[usize::from(v.info[1])].transform_point3(v.position());
                    let far = p.distance(middle);
                    assert!(far <= radius, "{kind:?} reaches {far} m");
                }
            }
        }
    }
}
