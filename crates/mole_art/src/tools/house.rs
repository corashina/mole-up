//! Things from the house that became weapons. The front is -Z. What stands on the lawn has its
//! origin there.

use super::{
    calls::{rod, slab, tyre},
    cloth, shiny, spool, v,
};
use crate::mesh::{Material, Mesh, Surface};
use crate::palette;
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// A ball with its white line.
#[inline(never)]
pub fn tennis_ball() -> Mesh {
    let mut m = Mesh::new();
    // Larger than a real one, so that people see it come.
    m.ball(
        Vec3::ZERO,
        Vec3::splat(0.085),
        Quat::IDENTITY,
        5,
        cloth(palette::GRASS_TIP),
    );
    m.lathe(
        Vec3::ZERO,
        &[(0.086, -0.012), (0.09, 0.0), (0.086, 0.012)],
        10,
        cloth(palette::EYE_WHITE),
    );
    m
}

/// A box of balls on wheels with a hopper. The barrel is [`tennis_barrel`].
#[inline(never)]
pub fn tennis_machine() -> Mesh {
    let mut m = Mesh::new();
    let green = shiny(palette::ROOF_MOSS);
    let dark = Surface::paint(palette::METAL_DARK);
    m.block(v(0.0, 0.55, 0.1), v(0.7, 0.62, 0.8), 0.06, green);
    slab(&mut m, v(0.0, 0.55, -0.31), v(0.5, 0.3, 0.02), dark);
    for x in [-0.4, 0.4] {
        tyre(&mut m, v(x, 0.22, 0.35), 0.22);
        rod(&mut m, v(x, 1.15, 0.0), v(x * 0.9, 0.8, 0.0), 0.07, dark);
        rod(
            &mut m,
            v(x * 0.7, 0.8, 0.5),
            v(x * 0.7, 1.2, 0.85),
            0.05,
            dark,
        );
        rod(
            &mut m,
            v(x * 0.7, 0.3, -0.25),
            v(x * 0.7, 0.0, -0.25),
            0.07,
            dark,
        );
    }
    rod(
        &mut m,
        v(-0.3, 1.18, 0.83),
        v(0.3, 1.18, 0.83),
        0.05,
        shiny(palette::DOOR_RED),
    );
    // The hopper is open, and full.
    let basket = [
        (0.16, 0.0),
        (0.38, 0.38),
        (0.38, 0.44),
        (0.32, 0.44),
        (0.12, 0.06),
    ];
    m.lathe(v(0.0, 1.22, 0.22), &basket, 10, shiny(palette::PIPE_GAS));
    let ball = cloth(palette::GRASS_TIP);
    for i in 0..6 {
        let a = i as f32 * TAU / 5.0;
        let out = if i == 5 { 0.0 } else { 0.17 };
        let at = v(out * a.cos(), 1.56 + 0.03 * a.sin(), 0.22 + out * a.sin());
        m.ball(at, Vec3::splat(0.09), Quat::IDENTITY, 4, ball);
    }
    m
}

/// Two wheels that spin the balls out of a pipe. It turns about its origin.
#[inline(never)]
pub fn tennis_barrel() -> Mesh {
    let mut m = Mesh::new();
    let dark = shiny(palette::METAL_DARK);
    let pipe = [
        (0.0, 0.3),
        (0.13, 0.3),
        (0.13, -0.5),
        (0.17, -0.52),
        (0.17, -0.62),
        (0.11, -0.62),
        (0.1, -0.4),
        (0.0, -0.4),
    ];
    let mut part = Mesh::new();
    let turned: Vec<(f32, f32)> = pipe.iter().map(|(r, z): &(f32, f32)| (*r, -z)).collect();
    part.lathe(Vec3::ZERO, &turned, 10, dark);
    let turn = Quat::from_rotation_x(-PI / 2.0);
    m.append_at(
        &part,
        glam::Affine3A::from_rotation_translation(turn, Vec3::ZERO),
    );
    let red = Surface::paint(palette::DOOR_RED);
    for y in [-0.17, 0.17] {
        let disc = [(0.0, -0.05), (0.16, -0.05), (0.16, 0.05), (0.0, 0.05)];
        spool(&mut m, v(0.0, y, -0.12), &disc, 10, red);
    }
    m
}

/// A vacuum cleaner in both hands, seen from the eye that holds it.
#[inline(never)]
pub fn vacuum() -> Mesh {
    let mut m = Mesh::new();
    let red = shiny(palette::DOOR_RED);
    let dark = Surface::paint(palette::METAL_DARK);
    let metal = shiny(palette::METAL);
    // The body hangs at the hip, and a hose goes to the pipe.
    m.block(v(0.42, -0.62, -0.35), v(0.3, 0.3, 0.48), 0.09, red);
    slab(&mut m, v(0.42, -0.46, -0.35), v(0.12, 0.03, 0.3), dark);
    m.tube(
        &[
            (v(0.42, -0.56, -0.58), 0.05),
            (v(0.46, -0.42, -0.72), 0.05),
            (v(0.4, -0.36, -0.62), 0.05),
            (v(0.36, -0.34, -0.5), 0.05),
        ],
        7,
        dark,
    );
    let (near, far) = (v(0.36, -0.34, -0.48), v(0.42, -0.27, -1.12));
    m.tube(&[(near, 0.04), (far, 0.045)], 8, metal);
    m.tube(&[(far, 0.06), (far + v(0.012, 0.01, -0.16), 0.15)], 10, red);
    // Two hands hold it.
    let skin = Surface::paint(palette::SKIN_PEACH);
    for share in [0.12, 0.55] {
        let at = near.lerp(far, share);
        m.ball(
            at + v(0.0, -0.02, 0.0),
            v(0.07, 0.065, 0.08),
            Quat::IDENTITY,
            5,
            skin,
        );
    }
    m
}

/// A washing machine with something red in the drum and the plug still on its cable.
#[inline(never)]
pub fn washer() -> Mesh {
    let mut m = Mesh::new();
    let white = shiny(palette::EYE_WHITE);
    let dark = Surface::paint(palette::METAL_DARK);
    m.block(v(0.0, 0.53, 0.0), v(0.78, 0.94, 0.72), 0.06, white);
    m.block(v(0.0, 1.0, 0.02), v(0.82, 0.06, 0.78), 0.02, white);
    slab(
        &mut m,
        v(0.0, 0.88, -0.365),
        v(0.7, 0.13, 0.02),
        shiny(palette::PIPE_WATER),
    );
    // The round window, looking along -Z.
    let mut door = Mesh::new();
    let rim = [(0.2, 0.0), (0.28, 0.0), (0.27, 0.05), (0.2, 0.05)];
    door.lathe(Vec3::ZERO, &rim, 14, shiny(palette::METAL));
    let glass = [(0.21, 0.02), (0.13, 0.07), (0.0, 0.09)];
    door.lathe(Vec3::ZERO, &glass, 14, shiny(palette::WINDOW_GLASS));
    let turn = Quat::from_rotation_x(-PI / 2.0);
    m.append_at(
        &door,
        glam::Affine3A::from_rotation_translation(turn, v(0.0, 0.47, -0.36)),
    );
    m.ball(
        v(0.05, 0.4, -0.38),
        v(0.13, 0.09, 0.06),
        Quat::IDENTITY,
        5,
        cloth(palette::DOOR_RED),
    );
    let knob = [(0.0, 0.0), (0.045, 0.0), (0.04, 0.04), (0.0, 0.04)];
    let mut knobs = Mesh::new();
    for x in [-0.26, -0.13, 0.24] {
        knobs.lathe(v(x, 0.0, 0.0), &knob, 8, dark);
    }
    m.append_at(
        &knobs,
        glam::Affine3A::from_rotation_translation(turn, v(0.0, 0.88, -0.375)),
    );
    for (x, z) in [(-0.3, -0.26), (0.3, -0.26), (-0.3, 0.26), (0.3, 0.26)] {
        rod(&mut m, v(x, 0.08, z), v(x, 0.0, z), 0.09, dark);
    }
    // Whoever aims it looks at the back.
    slab(
        &mut m,
        v(0.0, 0.52, 0.365),
        v(0.6, 0.62, 0.02),
        shiny(palette::METAL),
    );
    for y in [0.6, 0.67, 0.74] {
        slab(&mut m, v(0.0, y, 0.378), v(0.36, 0.03, 0.01), dark);
    }
    let hose = [
        v(-0.22, 0.3, 0.36),
        v(-0.24, 0.32, 0.46),
        v(-0.24, 0.6, 0.47),
        v(-0.2, 0.86, 0.36),
    ];
    m.tube(&hose.map(|at| (at, 0.035)), 6, shiny(palette::PIPE_WATER));
    let cable = [
        v(0.25, 0.3, 0.36),
        v(0.32, 0.1, 0.5),
        v(0.2, 0.04, 0.75),
        v(0.3, 0.05, 0.95),
    ];
    m.tube(&cable.map(|at| (at, 0.018)), 5, dark);
    slab(&mut m, v(0.31, 0.06, 1.0), v(0.08, 0.06, 0.1), dark);
    m
}

/// A horseshoe as high as a person, on a cart made of a kitchen table.
#[inline(never)]
pub fn magnet() -> Mesh {
    const STEPS: usize = 7;
    let mut m = Mesh::new();
    let wood = Surface::wood(palette::WOOD_LIGHT, crate::mesh::Grain::X);
    let red = shiny(palette::DOOR_RED);
    let metal = shiny(palette::METAL);
    m.block(v(0.0, 0.5, 0.15), v(1.1, 0.09, 1.0), 0.02, wood);
    for x in [-0.45, 0.45] {
        rod(&mut m, v(x, 0.46, 0.55), v(x, 0.0, 0.55), 0.08, wood);
        tyre(&mut m, v(x * 1.25, 0.24, -0.15), 0.24);
    }
    // It lies on its back: the bow is behind, and both ends point ahead.
    let mut bow = Vec::new();
    for i in 0..=STEPS {
        let a = PI * i as f32 / STEPS as f32;
        bow.push((v(0.42 * a.cos(), 0.95, 0.25 + 0.42 * a.sin()), 0.17));
    }
    bow.insert(0, (v(0.42, 0.95, -0.3), 0.17));
    bow.push((v(-0.42, 0.95, -0.3), 0.17));
    m.tube(&bow, 8, red);
    for x in [-0.42, 0.42] {
        let end = v(x, 0.95, -0.3);
        m.tube(&[(end, 0.175), (end - Vec3::Z * 0.28, 0.175)], 8, metal);
        // Copper wire around both arms.
        for z in [-0.12, 0.02, 0.16] {
            let at = v(x, 0.95, z);
            m.tube(
                &[(at, 0.195), (at + Vec3::Z * 0.07, 0.195)],
                8,
                shiny(palette::PIPE_COPPER),
            );
        }
        rod(&mut m, v(x, 0.8, 0.1), v(x, 0.5, 0.1), 0.12, wood);
    }
    // A car battery with a lamp.
    let battery = v(0.0, 0.66, 0.42);
    m.block(
        battery,
        v(0.36, 0.24, 0.24),
        0.02,
        shiny(palette::WALL_NAVY),
    );
    let lamp = Surface::new(palette::WINDOW_GLOW, Material::Glow);
    m.ball(
        battery + Vec3::Y * 0.16,
        Vec3::splat(0.05),
        Quat::IDENTITY,
        4,
        lamp,
    );
    m
}
