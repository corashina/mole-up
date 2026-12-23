//! The delivery plane that a phone call brings: a fat old biplane with a piano under its belly.

use super::{about, cloth, shiny, v, wheel};
use crate::house::kit::rail;
use crate::mesh::{Grain, Material, Mesh, Surface};
use crate::palette;
use crate::shader::MAX_JOINTS;
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::TAU;

const PROPELLER: u8 = 1;
const PILOT: u8 = 2;
const SCARF: u8 = 3;
/// The rope and hook that carry the load.
const HOOK: u8 = 4;
const TAIL: u8 = 5;

const NOSE: Vec3 = v(0.0, 0.10, -2.75);
const SEAT: Vec3 = v(0.0, 0.92, 0.35);
const NECK: Vec3 = v(0.0, 0.98, 0.56);
const BELLY: Vec3 = v(0.0, -0.80, -0.35);
const RUDDER: Vec3 = v(0.0, 0.5, 2.75);
/// From the belly to the top of the load.
const ROPE: f32 = 0.9;

/// About 6 m long and 7.4 m wide. The origin is the middle, and it flies along -Z.
#[inline(never)]
pub fn build() -> Mesh {
    let mut m = Mesh::new();
    body(&mut m);
    wings(&mut m);
    tail(&mut m);
    pilot(&mut m);
    // Undercarriage with two fat wheels.
    for side in [-1.0f32, 1.0] {
        let foot = v(side * 0.85, -1.28, -1.15);
        let leg = shiny(palette::METAL_DARK);
        m.beam(
            v(side * 0.45, -0.55, -1.35),
            foot,
            (0.09, 0.07),
            0.9,
            0.015,
            leg,
        );
        m.beam(
            v(side * 0.45, -0.60, -0.75),
            foot,
            (0.07, 0.06),
            0.9,
            0.015,
            leg,
        );
        wheel(
            &mut m,
            foot + v(side * 0.06, 0.0, 0.0),
            0.33,
            palette::WALL_BUTTER,
            0,
        );
    }
    // Rope and hook.
    let hemp = cloth(palette::ROOT).joint(HOOK);
    m.tube(
        &[
            (BELLY + Vec3::Y * 0.1, 0.03),
            (BELLY - Vec3::Y * ROPE * 0.8, 0.03),
        ],
        5,
        hemp,
    );
    let hook = |a: f32| {
        let (s, c) = a.sin_cos();
        (BELLY + v(0.09 * s, -ROPE * 0.9 - 0.09 * c, 0.0), 0.028)
    };
    m.tube(
        &[hook(-2.8), hook(-1.6), hook(-0.6), hook(0.5), hook(1.5)],
        6,
        shiny(palette::METAL).joint(HOOK),
    );
    m
}

fn body(m: &mut Mesh) {
    // Profile along the length: radius, then the distance from the tail.
    let red = Surface::paint(palette::DOOR_RED);
    let first = m.vertices.len();
    m.lathe(
        Vec3::ZERO,
        &[
            (0.0, -3.05),
            (0.12, -3.0),
            (0.20, -2.6),
            (0.42, -1.6),
            (0.66, -0.5),
            (0.78, 0.6),
            (0.80, 1.5),
            (0.78, 2.0),
            (0.70, 2.02),
        ],
        18,
        red,
    );
    m.tint_from(first, |p, c| {
        // A cream band round the tail and a cream belly.
        let band = (p.y + 1.75).abs() < 0.2;
        if band {
            palette::TRIM_CREAM
        } else if p.z < -0.5 {
            c.mix(palette::TRIM_CREAM, 0.9)
        } else {
            c
        }
    });
    // The lathe stands upright; lay it down with the nose to -Z, and lift the tail.
    m.bend_from(first, |p| {
        let up = 0.045 * (-p.y).max(0.0).powi(2);
        v(p.x, p.z * 1.04 + up, -p.y)
    });
    // Engine: a ring with fat cylinders and a yellow spinner.
    let metal = shiny(palette::METAL_DARK);
    let ring = m.vertices.len();
    m.lathe(
        Vec3::ZERO,
        &[
            (0.58, 2.0),
            (0.86, 1.95),
            (0.90, 2.2),
            (0.84, 2.48),
            (0.70, 2.52),
            (0.62, 2.40),
            (0.0, 2.36),
        ],
        18,
        Surface::new(palette::WALL_BUTTER, Material::Shiny),
    );
    m.bend_from(ring, |p| v(p.x, p.z, -p.y));
    for i in 0..7 {
        let (s, c) = (i as f32 * TAU / 7.0).sin_cos();
        let out = v(s, c, 0.0);
        let z = Vec3::Z * -2.42;
        m.beam(
            out * 0.16 + z,
            out * 0.62 + z,
            (0.17, 0.15),
            1.1,
            0.03,
            metal,
        );
    }
    for (x, y) in [(-0.62, -0.42), (0.62, -0.42)] {
        // Exhaust pipes.
        m.tube(
            &[
                (v(x, y, -2.05), 0.06),
                (v(x * 1.3, y - 0.12, -1.7), 0.065),
                (v(x * 1.32, y - 0.14, -1.1), 0.075),
            ],
            7,
            shiny(palette::PIPE_COPPER),
        );
    }
    let spinner = m.vertices.len();
    m.lathe(
        Vec3::ZERO,
        &[(0.17, -0.02), (0.18, 0.08), (0.12, 0.22), (0.0, 0.30)],
        10,
        Surface::paint(palette::WALL_BUTTER).joint(PROPELLER),
    );
    m.bend_from(spinner, |p| NOSE + v(p.x, p.z, -p.y + 0.1));
    for side in [-1.0f32, 1.0] {
        let blade = Surface::wood(palette::WOOD_LIGHT, Grain::Y).joint(PROPELLER);
        let start = m.vertices.len();
        m.beam(
            NOSE,
            NOSE + Vec3::Y * side * 1.05,
            (0.20, 0.06),
            1.25,
            0.02,
            blade,
        );
        m.bend_from(start, |p| {
            // Twisted, with a red tip.
            let t = (p.y - NOSE.y) * 0.5;
            NOSE + Quat::from_rotation_y(0.5 - t.abs() * 0.4) * v((p - NOSE).x, 0.0, (p - NOSE).z)
                + Vec3::Y * (p.y - NOSE.y)
        });
        m.tint_from(start, |p, c| {
            if (p.y - NOSE.y).abs() > 1.0 {
                palette::DOOR_RED
            } else {
                c
            }
        });
    }
}

fn wings(m: &mut Mesh) {
    let cream = Surface::paint(palette::TRIM_CREAM);
    let red = Surface::paint(palette::DOOR_RED);
    for (y, z, half, tip) in [(1.55, -1.05, 3.7, 0.14), (-0.42, -0.80, 3.1, 0.22)] {
        for side in [-1.0f32, 1.0] {
            let start = m.vertices.len();
            let inner = if y > 0.0 { 0.0 } else { 0.5 };
            let long = half - inner;
            m.block(
                v(side * (inner + long * 0.42), y, z),
                v(long * 0.84, 0.13, 1.15),
                0.05,
                cream,
            );
            m.block(
                v(side * (inner + long * 0.92), y, z),
                v(long * 0.17, 0.12, 1.05),
                0.055,
                red,
            );
            // Tips point up, and the back edge is thin.
            m.bend_from(start, |p| {
                let out = p.x.abs() / half;
                let back = ((p.z - z) / 1.15 + 0.5).clamp(0.0, 1.0);
                v(
                    p.x,
                    y + (p.y - y) * (1.0 - 0.65 * back) + tip * out * out * half * 0.35
                        - 0.10 * back,
                    p.z,
                )
            });
        }
    }
    let strut = Surface::wood(palette::WOOD_DARK, Grain::Y);
    for side in [-1.0f32, 1.0] {
        for z in [-1.30, -0.62] {
            let (low, high) = (v(side * 2.35, -0.26, z), v(side * 2.5, 1.68, z - 0.08));
            m.beam(low, high, (0.05, 0.10), 1.0, 0.012, strut);
            m.beam(
                v(side * 0.5, 0.55, z - 0.1),
                v(side * 0.62, 1.52, z - 0.15),
                (0.045, 0.08),
                1.0,
                0.012,
                strut,
            );
        }
        // Crossed wires.
        let wire = shiny(palette::METAL_DARK);
        for (a, b) in [
            (v(side * 0.62, 1.5, -1.0), v(side * 2.35, -0.25, -1.0)),
            (v(side * 0.7, -0.35, -1.0), v(side * 2.5, 1.66, -1.0)),
        ] {
            m.beam(a, b, (0.014, 0.014), 1.0, 0.003, wire);
        }
    }
}

fn tail(m: &mut Mesh) {
    let cream = Surface::paint(palette::TRIM_CREAM);
    let red = Surface::paint(palette::DOOR_RED);
    for side in [-1.0f32, 1.0] {
        let y = 0.42;
        let c = [
            v(0.05, y - 0.04, 2.95),
            v(1.25, y - 0.02, 2.85),
            v(0.05, y + 0.05, 2.95),
            v(1.25, y + 0.03, 2.85),
            v(0.05, y - 0.05, 2.15),
            v(1.15, y - 0.03, 2.45),
            v(0.05, y + 0.06, 2.15),
            v(1.15, y + 0.04, 2.45),
        ];
        let start = m.vertices.len();
        m.hexa(c.map(|p| v(p.x, p.y, 5.1 - p.z)), 0.02, cream);
        // Built with +Z in front, as `hexa` wants; turn it round, and mirror one side.
        m.bend_from(start, |p| v(p.x, p.y, p.z));
        m.transform_from(
            start,
            glam::Affine3A::from_scale_rotation_translation(
                v(side, 1.0, -1.0),
                Quat::IDENTITY,
                v(0.0, 0.0, 5.1),
            ),
        );
    }
    // The fin is one crooked board; the rudder behind it moves.
    m.beam(
        v(0.0, 0.40, 2.45),
        v(0.0, 1.35, 2.75),
        (0.08, 0.62),
        0.7,
        0.025,
        red,
    );
    m.beam(
        RUDDER - Vec3::Y * 0.15 + Vec3::Z * 0.16,
        RUDDER + v(0.0, 0.92, 0.26),
        (0.07, 0.34),
        0.8,
        0.025,
        cream.joint(TAIL),
    );
}

/// A pilot with goggles who does not look where they fly.
fn pilot(m: &mut Mesh) {
    // Cockpit rim and windscreen.
    let rim: Vec<Vec3> = (0..10)
        .map(|i| {
            let (s, c) = (i as f32 * TAU / 10.0).sin_cos();
            v(0.42 * c, 0.80 - 0.05 * s, SEAT.z + 0.12 + 0.48 * s)
        })
        .collect();
    rail(
        m,
        &rim,
        Vec3::Y,
        (0.09, 0.09),
        0.03,
        true,
        cloth(palette::WOOD_DARK),
    );
    let glass = shiny(palette::WINDOW_GLASS);
    m.beam(
        v(0.0, 0.78, -0.38),
        v(0.0, 1.12, -0.25),
        (0.62, 0.03),
        0.8,
        0.01,
        glass,
    );
    let skin = Surface::paint(palette::SKIN_TAN).joint(PILOT);
    let cap = cloth(palette::WOOD_DARK).joint(PILOT);
    let head = SEAT + v(0.0, 0.42, 0.10);
    m.ball(
        SEAT + v(0.0, -0.05, 0.15),
        v(0.34, 0.32, 0.28),
        Quat::IDENTITY,
        6,
        cloth(palette::WALL_NAVY),
    );
    m.ball(head, v(0.23, 0.26, 0.24), Quat::IDENTITY, 8, skin);
    m.ball(
        head + v(0.0, 0.05, 0.03),
        v(0.245, 0.25, 0.245),
        Quat::IDENTITY,
        8,
        cap,
    );
    m.ball(
        head + v(0.0, -0.03, -0.27),
        v(0.075, 0.07, 0.10),
        Quat::IDENTITY,
        6,
        skin.color(palette::BLUSH),
    );
    for side in [-1.0f32, 1.0] {
        let eye = head + v(side * 0.105, 0.07, -0.205);
        m.ball(
            eye,
            v(0.095, 0.09, 0.055),
            Quat::IDENTITY,
            6,
            shiny(palette::PIPE_COPPER).joint(PILOT),
        );
        m.ball(
            eye + v(0.0, 0.0, -0.03),
            v(0.072, 0.068, 0.04),
            Quat::IDENTITY,
            6,
            shiny(palette::EYE_WHITE).joint(PILOT),
        );
        m.ball(
            eye + v(side * 0.015, -0.005, -0.062),
            Vec3::splat(0.026),
            Quat::IDENTITY,
            4,
            shiny(palette::EYE_DARK).joint(PILOT),
        );
        m.ball(
            head + v(side * 0.24, -0.02, 0.05),
            v(0.05, 0.10, 0.08),
            Quat::IDENTITY,
            5,
            cap,
        );
    }
    // A moustache would copy somebody else; a grin with one tooth will do.
    let grin = |x: f32| head + v(x, -0.115 + x * x * 2.2, -0.215 + x * x * 1.5);
    m.tube(
        &[(grin(-0.1), 0.012), (grin(0.0), 0.018), (grin(0.1), 0.012)],
        5,
        Surface::paint(palette::EYE_DARK).joint(PILOT),
    );
    m.block(
        grin(0.02) - Vec3::Z * 0.01,
        v(0.035, 0.032, 0.02),
        0.005,
        Surface::paint(palette::EYE_WHITE).joint(PILOT),
    );
    let wool = cloth(palette::WALL_BUTTER);
    let ring: Vec<Vec3> = (0..8)
        .map(|i| {
            let (s, c) = (i as f32 * TAU / 8.0).sin_cos();
            NECK + v(0.19 * c, 0.06 + 0.02 * s, -0.10 + 0.18 * s)
        })
        .collect();
    rail(m, &ring, Vec3::Y, (0.10, 0.11), 0.035, true, wool);
    let start = m.vertices.len();
    let path: Vec<Vec3> = (0..=6)
        .map(|i| NECK + v(0.0, 0.04, 0.06 + i as f32 * 0.17))
        .collect();
    rail(
        m,
        &path,
        Vec3::X,
        (0.17, 0.035),
        0.012,
        false,
        wool.joint(SCARF),
    );
    m.bend_from(start, |p| {
        let t = p.z - NECK.z;
        p + v(
            0.06 * (t * 7.0).sin(),
            0.07 * (t * 5.0).sin() - 0.05 * t,
            0.0,
        ) * t.min(1.0)
    });
}

/// Where the top of a load hangs.
pub fn hook(place: Mat4) -> Vec3 {
    place.transform_point3(BELLY - Vec3::Y * ROPE)
}

/// `t` is seconds on any clock, and `sway` the swing of the rope in radians to the side.
pub fn pose(t: f32, sway: f32, place: Mat4) -> [Mat4; MAX_JOINTS] {
    // The engine shakes it a little.
    let shake = v(0.0, 0.035 * (t * 5.1).sin(), 0.0);
    let body = place
        * Mat4::from_translation(shake)
        * Mat4::from_rotation_z(0.035 * (t * 1.7).sin())
        * Mat4::from_rotation_x(0.02 * (t * 2.3).cos());
    let mut joints = [body; MAX_JOINTS];
    joints[PROPELLER as usize] = body * about(NOSE, Quat::from_rotation_z(t * 23.0));
    let look = Quat::from_rotation_y(0.5 * (t * 1.1).sin()) * Quat::from_rotation_x(-0.15);
    joints[PILOT as usize] = body * about(SEAT + Vec3::Y * 0.2, look);
    let wave = Quat::from_rotation_y(0.25 * (t * 11.0).sin())
        * Quat::from_rotation_x(0.18 * (t * 9.0).cos());
    joints[SCARF as usize] = body * about(NECK, wave);
    joints[HOOK as usize] = body * about(BELLY, Quat::from_rotation_z(sway));
    joints[TAIL as usize] = body * about(RUDDER, Quat::from_rotation_y(0.2 * (t * 1.7).sin()));
    joints
}
