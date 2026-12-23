//! Planks, props and a hammer to hold a house together.

use super::{nail, shiny, v, wood};
use crate::house::kit::noise;
use crate::mesh::{Grain, Mesh, Surface};
use crate::palette::{self, Rgb};
use glam::{Affine3A, Quat, Vec3};

/// Length, width and thickness of a plank in metres.
pub const PLANK: Vec3 = v(1.5, 0.17, 0.035);

fn tone(i: i32) -> Rgb {
    let paint = [
        palette::WOOD_LIGHT,
        palette::WALL_HONEY,
        palette::WOOD_LIGHT,
        palette::ROOT,
    ];
    paint[i as usize % 4].shade(0.92 + 0.14 * noise(71, i, 0))
}

/// A plank between two points, with its flat side along `out`.
fn board(m: &mut Mesh, a: Vec3, b: Vec3, out: Vec3, wide: f32, c: Rgb) {
    let along = (b - a).normalize_or(Vec3::X);
    let turn = glam::Mat3::from_cols(along, out.cross(along), out);
    let mut part = Mesh::new();
    let size = v(a.distance(b), wide, PLANK.z);
    part.block(Vec3::ZERO, size, 0.008, wood(c, Grain::X));
    m.append_at(&part, Affine3A::from_mat3_translation(turn, (a + b) * 0.5));
}

/// One plank along X with its middle at the origin.
pub fn plank() -> Mesh {
    let mut m = Mesh::new();
    let end = Vec3::X * PLANK.x * 0.5;
    board(&mut m, -end, end, Vec3::Z, PLANK.y, tone(0));
    for x in [-0.66, 0.66] {
        nail(&mut m, v(x, 0.03, PLANK.z * 0.5), Vec3::Z);
        nail(&mut m, v(x, -0.04, PLANK.z * 0.5), Vec3::Z);
    }
    m
}

/// A small wheel on a broken board along X, as somebody finds it in the mouth of a dog.
pub fn machine_part() -> Mesh {
    let mut m = Mesh::new();
    let x = Vec3::X;
    board(
        &mut m,
        x * -0.42,
        x * 0.34,
        Vec3::Z,
        0.13,
        palette::WALL_TEAL,
    );
    board(
        &mut m,
        v(0.33, 0.025, 0.0),
        v(0.47, 0.05, 0.0),
        Vec3::Z,
        0.05,
        tone(1),
    );
    let mut wheel = Mesh::new();
    super::arms::disc(&mut wheel, Vec3::ZERO, 0.17, palette::DOOR_RED);
    let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    m.append_at(
        &wheel,
        Affine3A::from_rotation_translation(turn, v(-0.26, 0.0, 0.07)),
    );
    m
}

/// Crooked planks over a hole of `w` by `h` metres. The hole's middle is the origin, and the
/// planks are on its +Z side. The last ones go across the others.
pub fn patch(w: f32, h: f32, seed: u32) -> Mesh {
    let mut m = Mesh::new();
    let n = |i, k| noise(seed, i, k) - 0.5;
    let rows = (h / 0.27).ceil().clamp(2.0, 8.0) as i32;
    for i in 0..rows + 1 {
        let last = i == rows;
        let y = h * ((i as f32 + 0.5) / rows as f32 - 0.5) + 0.04 * n(i, 0);
        let half = w * 0.5 + 0.16 + 0.1 * n(i, 1);
        let tilt = 0.09 * n(i, 2) * w;
        let (a, b, z) = if last {
            // Across all of them.
            (
                v(-half * 0.8, -h * 0.42, 0.0),
                v(half * 0.8, h * 0.42, 0.0),
                PLANK.z * 1.6,
            )
        } else {
            (
                v(-half, y - tilt, 0.0),
                v(half, y + tilt, 0.0),
                PLANK.z * 0.5,
            )
        };
        let up = Vec3::Z * z;
        board(
            &mut m,
            a + up,
            b + up,
            Vec3::Z,
            0.17 + 0.05 * n(i, 3),
            tone(i + seed as i32),
        );
        let front = Vec3::Z * (z + PLANK.z * 0.5);
        for end in [a.lerp(b, 0.07), a.lerp(b, 0.93)] {
            nail(&mut m, end + front + v(0.02, 0.035, 0.0), Vec3::Z);
            nail(&mut m, end + front - v(0.01, 0.035, 0.0), Vec3::Z);
        }
    }
    m
}

/// Height of [`support`] in metres. Scale it along Y to fit a room.
pub const SUPPORT: f32 = 2.4;

/// A thick prop with a jack below and a board above. It stands at the origin.
#[inline(never)]
pub fn support() -> Mesh {
    let mut m = Mesh::new();
    let old = wood(palette::WOOD_DARK.shade(1.15), Grain::Y);
    board(
        &mut m,
        v(-0.42, 0.02, 0.0),
        v(0.42, 0.02, 0.0),
        Vec3::Y,
        0.34,
        tone(1),
    );
    let red = shiny(palette::DOOR_RED);
    m.lathe(
        v(0.0, 0.035, 0.0),
        &[
            (0.17, 0.0),
            (0.17, 0.03),
            (0.11, 0.07),
            (0.085, 0.26),
            (0.10, 0.28),
            (0.10, 0.31),
            (0.0, 0.31),
        ],
        12,
        red,
    );
    m.lathe(
        v(0.0, 0.3, 0.0),
        &[
            (0.045, 0.0),
            (0.045, 0.16),
            (0.12, 0.17),
            (0.12, 0.2),
            (0.0, 0.2),
        ],
        10,
        shiny(palette::METAL),
    );
    m.tube(
        &[(v(-0.26, 0.24, 0.10), 0.014), (v(0.22, 0.27, 0.10), 0.014)],
        5,
        shiny(palette::METAL_DARK),
    );
    m.beam(
        v(0.0, 0.49, 0.0),
        v(0.03, SUPPORT - 0.10, 0.0),
        (0.16, 0.16),
        0.94,
        0.03,
        old,
    );
    board(
        &mut m,
        v(-0.5, SUPPORT - 0.07, 0.0),
        v(0.52, SUPPORT - 0.05, 0.0),
        Vec3::Y,
        0.24,
        tone(3),
    );
    for side in [-1.0f32, 1.0] {
        let brace = wood(palette::WOOD_LIGHT, Grain::Y);
        m.beam(
            v(0.03, SUPPORT - 0.52, 0.0),
            v(side * 0.36, SUPPORT - 0.10, 0.0),
            (0.09, 0.09),
            1.0,
            0.02,
            brace,
        );
    }
    nail(&mut m, v(0.0, SUPPORT - 0.4, 0.085), Vec3::Z);
    m
}

/// Planks that lie ready in the garden, about 1.6 m long.
pub fn pile() -> Mesh {
    let mut m = Mesh::new();
    for z in [-0.0f32, 0.0] {
        // Two logs keep them off the wet grass.
        let x = if z.is_sign_negative() { -0.5 } else { 0.5 };
        m.beam(
            v(x, 0.05, -0.36),
            v(x, 0.05, 0.36),
            (0.10, 0.10),
            1.0,
            0.025,
            wood(palette::WOOD_DARK, Grain::Z),
        );
    }
    let mut i = 0;
    for (row, count) in [3, 3, 2, 1].into_iter().enumerate() {
        for q in 0..count {
            let n = |k| noise(72, i, k) - 0.5;
            let z = (q as f32 - (count - 1) as f32 * 0.5) * 0.205 + 0.03 * n(1);
            let y = 0.12 + row as f32 * 0.037;
            let end = v(0.76, 0.0, 0.07 * n(2) * (1 + row) as f32);
            let at = v(0.08 * n(3), y, z);
            board(&mut m, at - end, at + end, Vec3::Y, 0.18, tone(i));
            i += 1;
        }
    }
    m
}

/// A hammer. The hand holds it at the origin, the handle runs along Y, and it hits along -Z.
pub fn hammer() -> Mesh {
    let mut m = Mesh::new();
    m.beam(
        v(0.0, -0.10, 0.0),
        v(0.0, 0.24, 0.0),
        (0.028, 0.036),
        0.85,
        0.008,
        wood(palette::WALL_BUTTER, Grain::Y),
    );
    let head = shiny(palette::METAL_DARK);
    m.beam(
        v(0.0, 0.225, 0.05),
        v(0.0, 0.225, -0.055),
        (0.042, 0.042),
        1.0,
        0.008,
        head,
    );
    m.beam(
        v(0.0, 0.225, -0.05),
        v(0.0, 0.225, -0.085),
        (0.056, 0.056),
        0.95,
        0.01,
        head,
    );
    for x in [-0.013, 0.013] {
        m.beam(
            v(x * 0.7, 0.225, 0.045),
            v(x * 1.5, 0.200, 0.125),
            (0.018, 0.026),
            0.6,
            0.005,
            head,
        );
    }
    m.ball(
        v(0.0, 0.25, -0.003),
        v(0.012, 0.012, 0.012),
        Quat::IDENTITY,
        3,
        Surface::paint(palette::DOOR_RED),
    );
    m
}
