//! What the plane lets go: a piano or a bathtub. The origin is the middle.

use super::{cloth, shiny, v, wood};
use crate::house::kit::rail;
use crate::mesh::{Grain, Material, Mesh, Surface};
use crate::palette;
use glam::{EulerRot, Quat, Vec3};
use std::f32::consts::TAU;

/// Width, height and depth of the piano in metres.
pub const PIANO: Vec3 = v(1.5, 1.24, 0.70);
/// Width, height and depth of the bathtub.
pub const BATHTUB: Vec3 = v(1.72, 0.72, 0.80);

/// An upright piano that has seen better days. The keys look along +Z.
#[inline(never)]
pub fn piano() -> Mesh {
    let mut m = Mesh::new();
    let half = PIANO * 0.5;
    let dark = palette::ROOF_PLUM.mix(palette::WOOD_DARK, 0.55);
    let case = |g| wood(dark, g);
    let y = |up: f32| up - half.y;
    // Back with the strings, two bulging sides and a lid that does not quite close.
    m.block(
        v(0.0, y(0.62), -0.14),
        v(1.36, 1.06, 0.34),
        0.03,
        case(Grain::Y),
    );
    for side in [-1.0f32, 1.0] {
        let x = side * 0.70;
        m.beam(
            v(x, y(0.07), -0.10),
            v(x * 1.01, y(1.16), -0.13),
            (0.09, 0.42),
            1.04,
            0.025,
            case(Grain::Y),
        );
        // Curled brackets hold the keys.
        let curl: Vec<Vec3> = [(0.16, 0.30), (0.26, 0.24), (0.46, 0.19), (0.58, 0.25)]
            .into_iter()
            .map(|(up, z)| v(x, y(up), z))
            .collect();
        rail(
            &mut m,
            &curl,
            Vec3::X,
            (0.10, 0.09),
            0.02,
            false,
            case(Grain::Y),
        );
        m.block(
            v(x, y(0.68), 0.20),
            v(0.09, 0.15, 0.30),
            0.03,
            case(Grain::Z),
        );
        m.block(
            v(x, y(0.11), 0.10),
            v(0.11, 0.10, 0.52),
            0.025,
            case(Grain::Z),
        );
        for z in [-0.18, 0.28] {
            m.ball(
                v(x, y(0.035), z),
                Vec3::splat(0.035),
                Quat::IDENTITY,
                4,
                shiny(palette::PIPE_COPPER),
            );
        }
        // Candle holders.
        let arm = |t: f32| {
            v(
                side * (0.42 + 0.03 * t),
                y(0.92 - 0.05 * (t * 3.1).sin()),
                0.03 + 0.13 * t,
            )
        };
        let brass = shiny(palette::PIPE_GAS.mix(palette::PIPE_COPPER, 0.3));
        m.tube(
            &[(arm(0.0), 0.012), (arm(0.5), 0.012), (arm(1.0), 0.012)],
            5,
            brass,
        );
        m.lathe(
            arm(1.0),
            &[(0.0, 0.0), (0.045, 0.012), (0.04, 0.025), (0.018, 0.03)],
            8,
            brass,
        );
        m.tube(
            &[
                (arm(1.0) + Vec3::Y * 0.03, 0.014),
                (arm(1.0) + v(0.012, 0.13, 0.0), 0.012),
            ],
            6,
            Surface::paint(palette::CLAW),
        );
    }
    let lid = Quat::from_euler(EulerRot::XYZ, -0.06, 0.02, 0.012);
    let mut top = Mesh::new();
    top.block(Vec3::ZERO, v(1.52, 0.055, 0.50), 0.02, case(Grain::X));
    m.append_at(
        &top,
        glam::Affine3A::from_rotation_translation(lid, v(0.0, y(1.205), -0.10)),
    );
    // Two raised panels with a painted flower, and a music stand.
    for x in [-0.33, 0.33] {
        m.block(
            v(x, y(0.36), 0.035),
            v(0.54, 0.38, 0.04),
            0.015,
            wood(dark.shade(1.25), Grain::Y),
        );
        m.block(
            v(x, y(0.96), 0.035),
            v(0.54, 0.26, 0.04),
            0.015,
            wood(dark.shade(1.25), Grain::Y),
        );
    }
    m.beam(
        v(0.0, y(0.80), 0.15),
        v(0.0, y(1.02), 0.075),
        (0.40, 0.02),
        1.05,
        0.006,
        wood(dark.shade(0.9), Grain::X),
    );
    let sheet = Surface::paint(palette::PAPER);
    m.beam(
        v(0.05, y(0.82), 0.165),
        v(0.06, y(1.05), 0.092),
        (0.26, 0.008),
        1.0,
        0.002,
        sheet,
    );
    // Key bed, keys and pedals.
    m.block(
        v(0.0, y(0.62), 0.21),
        v(1.33, 0.06, 0.30),
        0.02,
        case(Grain::X),
    );
    const KEYS: i32 = 21;
    let wide = 1.24 / KEYS as f32;
    for i in 0..KEYS {
        let x = (i as f32 + 0.5) * wide - 0.62;
        // One is missing and one is stuck.
        if i == 13 {
            continue;
        }
        let drop = if i == 5 { 0.018 } else { 0.0 };
        let ivory = Surface::new(
            palette::CLAW.shade(if i % 4 == 0 { 0.94 } else { 1.0 }),
            Material::Shiny,
        );
        key(
            &mut m,
            v(x, y(0.665) - drop, 0.255),
            v(wide * 0.88, 0.035, 0.18),
            ivory,
        );
        if ![2, 6].contains(&(i % 7)) && i + 1 < KEYS {
            let black = shiny(palette::INK);
            key(
                &mut m,
                v(x + wide * 0.5, y(0.695), 0.215),
                v(wide * 0.5, 0.035, 0.10),
                black,
            );
        }
    }
    for x in [-0.09, 0.0, 0.09] {
        m.beam(
            v(x, y(0.09), 0.05),
            v(x, y(0.06), 0.24),
            (0.05, 0.02),
            1.25,
            0.006,
            shiny(palette::PIPE_GAS),
        );
    }
    m
}

/// A box without a back and a bottom, for the many keys (six triangles).
fn key(m: &mut Mesh, c: Vec3, size: Vec3, s: Surface) {
    let h = size * 0.5;
    let p = |x: f32, y: f32, z: f32| c + v(x * h.x, y * h.y, z * h.z);
    m.panel(
        [
            p(-1.0, 1.0, 1.0),
            p(1.0, 1.0, 1.0),
            p(1.0, 1.0, -1.0),
            p(-1.0, 1.0, -1.0),
        ],
        s,
    );
    m.panel(
        [
            p(-1.0, -1.0, 1.0),
            p(1.0, -1.0, 1.0),
            p(1.0, 1.0, 1.0),
            p(-1.0, 1.0, 1.0),
        ],
        s,
    );
    for side in [-1.0f32, 1.0] {
        m.panel(
            [
                p(side, -1.0, side),
                p(side, -1.0, -side),
                p(side, 1.0, -side),
                p(side, 1.0, side),
            ],
            s,
        );
    }
}

/// A bathtub on lion's paws, with a duck that did not want to come along.
#[inline(never)]
pub fn bathtub() -> Mesh {
    let mut m = Mesh::new();
    let enamel = shiny(palette::EYE_WHITE);
    let half = BATHTUB * 0.5;
    let y = |up: f32| up - half.y;
    let start = m.vertices.len();
    let wall = [
        (0.0, 0.14),
        (0.55, 0.15),
        (0.76, 0.24),
        (0.90, 0.50),
        (0.94, 0.60),
        (1.0, 0.61),
        (1.0, 0.66),
        (0.90, 0.67),
        (0.84, 0.60),
        (0.70, 0.30),
        (0.0, 0.24),
    ];
    m.lathe(Vec3::ZERO, &wall, 20, enamel);
    m.tint_from(start, |p, c| {
        // Mint outside, white inside and on the rim.
        let r = p.x.hypot(p.z);
        let outside = p.y < 0.605 && r > 0.50 + 0.5 * (p.y - 0.15) && p.y < 0.6;
        if outside { palette::WALL_MINT } else { c }
    });
    m.bend_from(start, |p| {
        // Longer than wide, with a high back for the head.
        let back = (p.x * 1.2).max(0.0).powi(2) * 0.10 * (p.y - 0.14);
        v(p.x * half.x, y(p.y) + back, p.z * half.z)
    });
    let brass = shiny(palette::PIPE_GAS.mix(palette::PIPE_COPPER, 0.35));
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let hip = v(x * 0.52, y(0.24), z * 0.22);
        let knee = v(x * 0.62, y(0.15), z * 0.30);
        let foot = v(x * 0.62, y(0.045), z * 0.32);
        m.tube(&[(hip, 0.06), (knee, 0.05), (foot, 0.035)], 6, brass);
        m.ball(
            foot + v(x * 0.02, 0.0, z * 0.02),
            v(0.07, 0.045, 0.06),
            Quat::IDENTITY,
            5,
            brass,
        );
    }
    // Taps and a broken pipe at the foot end.
    let metal = shiny(palette::METAL);
    let tap = |t: f32| {
        v(
            -half.x * 0.93 + 0.20 * t,
            y(0.68) + 0.15 * (t * 3.0).sin(),
            0.0,
        )
    };
    m.tube(
        &[
            (tap(0.0), 0.026),
            (tap(0.35), 0.026),
            (tap(0.7), 0.026),
            (tap(1.0), 0.03),
        ],
        7,
        metal,
    );
    for (z, c) in [(-0.13, palette::PIPE_WATER), (0.13, palette::DOOR_RED)] {
        let at = v(-half.x * 0.92, y(0.67), z);
        m.tube(&[(at, 0.02), (at + Vec3::Y * 0.07, 0.02)], 6, metal);
        m.ball(
            at + Vec3::Y * 0.09,
            v(0.045, 0.02, 0.045),
            Quat::IDENTITY,
            5,
            shiny(c),
        );
    }
    m.tube(
        &[
            (v(-half.x * 0.80, y(0.18), 0.0), 0.03),
            (v(-half.x * 0.86, y(0.05), 0.0), 0.03),
            (v(-half.x * 0.99, y(0.02), 0.03), 0.03),
        ],
        7,
        shiny(palette::PIPE_COPPER),
    );
    // Foam, a sponge and the duck.
    for i in 0..9 {
        let a = i as f32 * TAU / 9.0;
        let r = 0.09 + 0.045 * (i as f32 * 2.3).sin().abs();
        let at = v(0.42 * a.cos() + 0.1, y(0.545), 0.17 * a.sin());
        m.ball(
            at,
            v(r * 1.3, r, r * 1.2),
            Quat::IDENTITY,
            4,
            Surface::paint(palette::CLOUD),
        );
    }
    m.block(
        v(0.30, y(0.70), 0.33),
        v(0.16, 0.07, 0.10),
        0.02,
        cloth(palette::PIPE_GAS),
    );
    let duck = Surface::paint(palette::MONEY);
    let at = v(-0.10, y(0.66), 0.02);
    m.ball(at, v(0.12, 0.075, 0.085), Quat::IDENTITY, 6, duck);
    m.ball(
        at + v(-0.075, 0.10, 0.0),
        Vec3::splat(0.062),
        Quat::IDENTITY,
        6,
        duck,
    );
    m.ball(
        at + v(-0.145, 0.09, 0.0),
        v(0.04, 0.014, 0.03),
        Quat::IDENTITY,
        4,
        Surface::paint(palette::HAZARD),
    );
    for z in [-0.035, 0.035] {
        m.ball(
            at + v(-0.115, 0.12, z),
            Vec3::splat(0.013),
            Quat::IDENTITY,
            3,
            shiny(palette::EYE_DARK),
        );
    }
    m
}
