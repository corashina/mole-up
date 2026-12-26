//! Toys that have to fight: a garden trampoline on far too long springs, and a balloon full of paint.

use super::{nail, shiny, v, wood};
use crate::characters::shape::{HALF, Ring, Sculpt, toward};
use crate::mesh::{Grain, Mesh, Surface};
use crate::palette;
use glam::{Affine3A, Quat, Vec3};
use std::f32::consts::TAU;

/// From the middle of the trampoline to its outer edge.
pub const TRAMPOLINE: f32 = 0.55;
/// Radius of the balloon.
pub const BALLOON: f32 = 0.12;

/// A place on a circle around the Y axis.
fn around(a: f32, r: f32, y: f32) -> Vec3 {
    let (s, c) = a.sin_cos();
    v(c * r, y, s * r)
}

/// A round one for small children. It lies flat, and the origin is the middle of its mat. Below it is
/// the shelf board on which the long [`spring`] pushes, because one mostly sees it from there.
#[inline(never)]
pub fn trampoline() -> Mesh {
    let mut m = Mesh::new();
    // The mat hangs a little, and a yellow ring shows where to jump.
    let mat: [Ring; 7] = [
        [-0.040, 0.0, 0.0, 0.0, 0.0],
        [-0.012, 0.365, 0.365, 0.0, 0.0],
        [0.0, 0.385, 0.385, 0.0, 0.0],
        [0.012, 0.365, 0.365, 0.0, 0.0],
        [0.001, 0.255, 0.255, 0.0, 0.0],
        [-0.003, 0.215, 0.215, 0.0, 0.0],
        [-0.025, 0.0, 0.0, 0.0, 0.0],
    ];
    let dark = palette::CABLE_BLACK;
    m.loft(&mat, 18, super::cloth(dark), &|r, _| {
        if r == 4 { palette::WALL_BUTTER } else { dark }
    });
    // Somebody has jumped through it before.
    let patch = [(-0.17, 0.16), (-0.03, 0.18), (-0.02, 0.05), (-0.15, 0.04)];
    m.panel(
        patch.map(|(x, z)| v(x, 0.003, z)),
        super::cloth(palette::WALL_CORAL),
    );
    // Short springs, light and dark in turns like the coils of a wire.
    let steel = palette::METAL.mix(palette::EYE_WHITE, 0.35);
    for i in 0..12 {
        let a = i as f32 * TAU / 12.0;
        let (out, side) = (around(a, 1.0, 0.0), around(a + TAU * 0.25, 1.0, 0.0));
        let rows: Vec<Vec<Vec3>> = [
            (0.372, 0.010),
            (0.405, 0.017),
            (0.437, 0.017),
            (0.475, 0.010),
        ]
        .map(|(far, r)| {
            [(1.0, -0.5), (-1.0, -0.5), (0.0, 1.0)]
                .map(|(x, y)| out * far + (side * x + Vec3::Y * y) * r)
                .into()
        })
        .into();
        m.grid(&rows, true, shiny(steel), &|r, _| {
            if r == 1 { palette::METAL_DARK } else { steel }
        });
    }
    // The fat pad on the rim. White tape holds it together in one place.
    let pads = 18;
    let rows: Vec<Vec<Vec3>> = (0..=pads)
        .map(|i| {
            let a = (i % pads) as f32 * TAU / pads as f32;
            (0..6)
                .map(|q| {
                    let (s, c) = (q as f32 * TAU / 6.0).sin_cos();
                    around(a, TRAMPOLINE - 0.052 + 0.052 * c, 0.018 - 0.036 * s)
                })
                .collect()
        })
        .collect();
    let yellow = palette::MONEY;
    m.grid(&rows, true, Surface::paint(yellow), &|i, _| match i {
        7 => palette::EYE_WHITE,
        i if i % 6 == 0 => palette::DOOR_RED,
        _ => yellow,
    });
    // The frame shows from below, with four short feet in rubber boots.
    let frame: Vec<Vec3> = (0..16)
        .map(|i| around(i as f32 * TAU / 16.0, 0.485, -0.035))
        .collect();
    m.hoop(&frame, 0.020, 4, shiny(palette::METAL));
    for i in 0..4 {
        let foot = around((i as f32 + 0.5) * TAU / 4.0, 0.485, 0.0);
        let boot = [
            (0.0, -0.135),
            (0.034, -0.130),
            (0.030, -0.075),
            (0.018, -0.070),
            (0.018, -0.035),
        ];
        m.lathe(foot, &boot, 6, Surface::paint(palette::WALL_TEAL));
    }
    m.block(
        v(0.01, -0.075, 0.0),
        v(0.40, 0.035, 0.30),
        0.010,
        wood(palette::WOOD_LIGHT, Grain::X),
    );
    for x in [-0.16, 0.17] {
        nail(&mut m, v(x, -0.092, 0.02), Vec3::NEG_Y);
    }
    // It has stood in the rain for years.
    m.bend_from(0, |p| {
        let far = p.with_y(0.0).length() / TRAMPOLINE;
        let a = p.z.atan2(p.x);
        p + Vec3::Y * 0.012 * far * (2.0 * a + 0.6).sin()
    });
    m
}

/// The long spring below the trampoline: one metre along +Y, to be stretched to several. So its wire is
/// flat here, and becomes round only then.
#[inline(never)]
pub fn spring() -> Mesh {
    let mut m = Mesh::new();
    const TURNS: usize = 14;
    const EACH: usize = 7;
    let rows: Vec<Vec<Vec3>> = (0..=TURNS * EACH)
        .map(|i| {
            let t = i as f32 / (TURNS * EACH) as f32;
            let a = i as f32 * TAU / EACH as f32;
            // Wider at both ends, where it has to stand on something.
            let r = 0.165 + 0.030 * (2.0 * t - 1.0).powi(2);
            [(0.022, -0.005), (-0.022, 0.0), (0.022, 0.005)]
                .map(|(out, up)| around(a, r + out, t + up))
                .into()
        })
        .collect();
    let steel = palette::METAL.mix(palette::EYE_WHITE, 0.45);
    m.grid(&rows, true, shiny(steel), &|_, _| steel);
    m
}

/// Paint on a wall or a roof. It lies flat with +Y out of the wall, and runs down towards -Z. Its edge
/// goes into the wall, because walls are crooked.
#[inline(never)]
pub fn paint() -> Mesh {
    let mut m = Mesh::new();
    let pink = palette::MOLE_PINK;
    let wet = Surface::paint(pink);
    const EDGE: usize = 26;
    let edge = |a: f32| 0.36 + 0.040 * (3.0 * a + 0.7).sin() + 0.036 * (5.0 * a + 2.0).sin();
    let ring = |share: f32, y: f32| -> Vec<Vec3> {
        (0..EDGE)
            .map(|q| {
                let a = q as f32 * TAU / EDGE as f32;
                around(a, edge(a) * share, y)
            })
            .collect()
    };
    let rows = [
        ring(1.0, -0.09),
        ring(1.0, 0.020),
        ring(0.88, 0.040),
        ring(0.0, 0.045),
    ];
    let light = pink.mix(palette::EYE_WHITE, 0.22);
    let deep = pink.mix(palette::BLOSSOM, 0.45);
    m.grid(&rows, true, wet, &|r, _| match r {
        2 => pink,
        _ => deep,
    });
    // Drips and what the hit has thrown to the sides: from, to, and the radius at both ends. Each ends
    // in a drop.
    let runs = [
        ((-0.17, -0.20), (-0.19, -0.58), 0.060, 0.050),
        ((0.03, -0.25), (0.02, -0.70), 0.065, 0.058),
        ((0.21, -0.18), (0.22, -0.46), 0.056, 0.044),
        ((-0.25, 0.10), (-0.52, 0.21), 0.085, 0.046),
        ((-0.10, 0.25), (-0.19, 0.51), 0.075, 0.040),
        ((0.15, 0.25), (0.29, 0.49), 0.085, 0.050),
        ((0.28, 0.02), (0.53, 0.04), 0.075, 0.042),
    ];
    let start = m.vertices.len();
    for (i, ((x, z), (to_x, to_z), from, to)) in runs.into_iter().enumerate() {
        let (root, tip) = (v(x, 0.0, z), v(to_x, 0.0, to_z));
        let neck = 0.5 * to;
        m.limb(
            &[(root, from), (root.lerp(tip, 0.7), neck), (tip, to)],
            if i < 3 { 5 } else { 4 },
            wet.color(deep),
        );
    }
    m.transform_from(start, Affine3A::from_scale(v(1.0, 0.6, 1.0)));
    for (x, z, r) in [
        (-0.46, -0.16, 0.050),
        (0.47, -0.26, 0.038),
        (0.50, 0.32, 0.045),
        (-0.42, 0.45, 0.036),
    ] {
        m.dome(
            v(x, -0.045, z),
            v(r, 0.075, r),
            Quat::IDENTITY,
            HALF,
            (2, 6),
            wet.color(deep),
        );
    }
    // Where the light catches the thickest part.
    m.dome(
        v(-0.10, 0.036, 0.13),
        v(0.13, 0.018, 0.055),
        Quat::from_rotation_y(0.5),
        HALF,
        (1, 7),
        wet.color(light),
    );
    m
}

/// A balloon three quarters full of pink paint, with its knot on top. The origin is its middle.
#[inline(never)]
pub fn balloon() -> Mesh {
    let mut m = Mesh::new();
    let full = palette::MOLE_PINK.mix(palette::BLOSSOM, 0.55);
    // Only rubber with air in it, so the light gets through.
    let empty = palette::MOLE_PINK.mix(palette::EYE_WHITE, 0.45);
    let skin: [Ring; 8] = [
        [-BALLOON, 0.0, 0.0, 0.0, 0.0],
        [-0.106, 0.058, 0.058, 0.0, 0.0],
        [-0.060, 0.106, 0.106, 0.0, 0.0],
        [0.0, BALLOON, BALLOON, 0.0, 0.0],
        [0.045, 0.106, 0.106, 0.0, 0.0],
        [0.082, 0.068, 0.068, 0.002, 0.0],
        [0.106, 0.026, 0.026, 0.004, 0.0],
        [0.118, 0.012, 0.012, 0.006, 0.0],
    ];
    m.loft(&skin, 12, shiny(full), &|r, _| {
        if r < 4 { full } else { empty }
    });
    // The knot, and the lip that is left over above it.
    let knot = shiny(palette::BLOSSOM);
    m.ball(
        v(0.006, 0.122, 0.0),
        v(0.021, 0.013, 0.019),
        Quat::from_rotation_z(0.3),
        3,
        knot,
    );
    let lip = [(0.010, 0.0), (0.030, 0.032), (0.024, 0.034), (0.0, 0.020)];
    let start = m.vertices.len();
    m.lathe(Vec3::ZERO, &lip, 7, knot);
    m.transform_from(
        start,
        Affine3A::from_rotation_translation(Quat::from_rotation_z(-0.35), v(0.006, 0.128, 0.0)),
    );
    // A shine on both sides, because it turns.
    for side in [-1.0f32, 1.0] {
        let out = v(-0.55 * side, 0.52, 0.80 * side).normalize();
        m.dome(
            out * (BALLOON - 0.006),
            v(0.016, 0.009, 0.030),
            toward(out),
            HALF,
            (1, 7),
            shiny(palette::EYE_WHITE),
        );
    }
    m
}
