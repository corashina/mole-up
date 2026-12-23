//! Who comes when somebody phones: the water truck, the crane with its wrecking ball, and the pizza
//! courier. Vehicles stand on their origin and drive to -Z.

use super::{cloth, shiny, spool, v};
use crate::mesh::{Material, Mesh, Surface, frame};
use crate::palette::{self, Rgb};
use glam::{Quat, Vec3};
use std::f32::consts::TAU;

/// Metres from one end of the crane's arm to the other. The cable is 1 m long.
pub const ARM: f32 = 10.0;

/// A bar with four sides and open ends, for 8 triangles.
pub(super) fn rod(m: &mut Mesh, a: Vec3, b: Vec3, wide: f32, s: Surface) {
    let (x, _, z) = frame(b - a);
    let ring = |at: Vec3| {
        [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
            .map(|(i, k)| at + (x * i + z * k) * wide * 0.5)
    };
    let (low, high) = (ring(a), ring(b));
    for i in 0..4 {
        let k = (i + 1) % 4;
        m.panel([low[i], low[k], high[k], high[i]], s);
    }
}

/// A box with sharp edges, for 12 triangles.
pub(super) fn slab(m: &mut Mesh, c: Vec3, size: Vec3, s: Surface) {
    let half = size * 0.5;
    for (axis, u, w) in [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::Z, Vec3::X, Vec3::Y),
    ] {
        for side in [-1.0f32, 1.0] {
            let (out, u, w) = (axis * side * half, u * side * half, w * half);
            m.panel(
                [
                    c + out - u - w,
                    c + out + u - w,
                    c + out + u + w,
                    c + out - u + w,
                ],
                s,
            );
        }
    }
}

/// A plain wheel that turns about X, for 160 triangles.
pub(super) fn tyre(m: &mut Mesh, at: Vec3, r: f32) {
    let w = r * 0.4;
    let ring = [(r * 0.6, -w), (r, -w * 0.8), (r, w * 0.8), (r * 0.6, w)];
    spool(m, at, &ring, 10, Surface::paint(palette::CABLE_BLACK));
    let hub = [
        (0.0, -w * 0.8),
        (r * 0.6, -w * 0.6),
        (r * 0.6, w * 0.6),
        (0.0, w * 0.8),
    ];
    spool(m, at, &hub, 10, shiny(palette::METAL));
}

/// The frame, six wheels and the cab, which both vehicles share.
#[inline(never)]
fn chassis(m: &mut Mesh, paint: Rgb) {
    let dark = Surface::paint(palette::METAL_DARK);
    m.block(v(0.0, 0.62, 0.1), v(1.5, 0.22, 5.2), 0.04, dark);
    for z in [-1.85, 0.95, 2.0] {
        for x in [-0.98, 0.98] {
            tyre(m, v(x, 0.46, z), 0.46);
        }
    }
    let paint = shiny(paint);
    m.block(v(0.0, 1.12, -2.05), v(2.1, 0.9, 1.3), 0.12, paint);
    // The roof is smaller than the seats, and the front leans back.
    m.beam(
        v(0.0, 1.5, -1.95),
        v(0.0, 2.35, -1.8),
        (2.0, 1.2),
        0.86,
        0.1,
        paint,
    );
    let glass = shiny(palette::WINDOW_GLASS);
    m.block(v(0.0, 1.92, -2.44), v(1.5, 0.5, 0.1), 0.03, glass);
    for x in [-0.93f32, 0.93] {
        slab(m, v(x, 1.92, -1.9), v(0.08, 0.46, 0.7), glass);
        slab(
            m,
            v(x * 0.78, 0.98, -2.7),
            v(0.3, 0.24, 0.08),
            Surface::new(palette::WINDOW_GLOW, Material::Glow),
        );
        slab(m, v(x * 1.25, 1.95, -2.4), v(0.1, 0.36, 0.06), dark);
    }
    let bumper = shiny(palette::METAL);
    m.block(v(0.0, 0.62, -2.74), v(2.1, 0.22, 0.14), 0.04, bumper);
}

#[inline(never)]
pub fn water_truck() -> Mesh {
    let mut m = Mesh::new();
    chassis(&mut m, palette::PIPE_WATER);
    // The tank lies on its side, wider than high.
    let start = m.vertices.len();
    let tank = [
        (0.0, 0.0),
        (0.75, 0.04),
        (0.95, 0.2),
        (0.95, 1.55),
        (1.0, 1.6),
        (1.0, 1.75),
        (0.95, 1.8),
        (0.95, 3.2),
        (0.75, 3.36),
        (0.0, 3.4),
    ];
    m.lathe(Vec3::ZERO, &tank, 14, shiny(palette::WALL_WHITE));
    m.bend_from(start, |p| v(p.x * 1.08, 1.62 - p.z * 0.88, p.y - 0.95));
    // A painted drop on each side.
    for x in [-1.03f32, 1.03] {
        let drop = shiny(palette::PIPE_WATER);
        m.ball(v(x, 1.5, 0.75), v(0.05, 0.3, 0.3), Quat::IDENTITY, 6, drop);
        m.beam(
            v(x, 1.6, 0.75),
            v(x, 2.08, 0.75),
            (0.08, 0.42),
            0.1,
            0.01,
            drop,
        );
    }
    // The nozzle on the roof of the tank.
    let metal = shiny(palette::METAL);
    m.lathe(
        v(0.0, 2.4, 0.0),
        &[
            (0.0, 0.0),
            (0.3, 0.0),
            (0.24, 0.2),
            (0.14, 0.45),
            (0.0, 0.5),
        ],
        8,
        metal,
    );
    m.ball(
        v(0.0, 2.95, 0.0),
        Vec3::splat(0.2),
        Quat::IDENTITY,
        6,
        shiny(palette::DOOR_RED),
    );
    m
}

/// A splash of water, longer than wide. The origin is its lower end.
#[inline(never)]
pub fn water() -> Mesh {
    let mut m = Mesh::new();
    let blue = shiny(palette::PIPE_WATER.mix(palette::WALL_WHITE, 0.35));
    for (at, r) in [
        (v(0.0, 0.5, 0.0), 0.3),
        (v(0.12, 0.1, 0.1), 0.2),
        (v(-0.1, 0.9, -0.08), 0.22),
    ] {
        m.ball(at, v(r, r * 1.8, r), Quat::IDENTITY, 4, blue);
    }
    m
}

/// The crane without its arm, which turns on top of it.
#[inline(never)]
pub fn crane() -> Mesh {
    let mut m = Mesh::new();
    chassis(&mut m, palette::PIPE_GAS);
    let yellow = shiny(palette::PIPE_GAS);
    let dark = shiny(palette::METAL_DARK);
    m.block(v(0.0, 0.95, 0.8), v(2.0, 0.44, 3.4), 0.08, dark);
    m.lathe(
        v(0.0, 1.15, 0.6),
        &[(0.0, 0.0), (0.8, 0.0), (0.8, 0.25), (0.0, 0.25)],
        12,
        dark,
    );
    m.block(v(0.0, 1.85, 1.0), v(1.5, 0.95, 1.9), 0.12, yellow);
    // Ballast with warning stripes, and the joint of the arm.
    m.block(v(0.0, 1.75, 2.25), v(1.9, 0.9, 0.6), 0.08, dark);
    for i in 0..4 {
        let x = -0.7 + 0.45 * i as f32;
        rod(
            &mut m,
            v(x, 1.4, 2.56),
            v(x + 0.25, 2.1, 2.56),
            0.16,
            yellow,
        );
    }
    for x in [-0.34, 0.34] {
        m.block(v(x, 2.4, 0.0), v(0.12, 0.7, 0.7), 0.05, dark);
    }
    // Feet to stand on.
    for (x, z) in [(-1.2, -0.7), (1.2, -0.7), (-1.2, 2.6), (1.2, 2.6)] {
        slab(&mut m, v(x, 0.5, z), v(0.16, 0.9, 0.16), yellow);
        slab(&mut m, v(x, 0.05, z), v(0.5, 0.1, 0.5), dark);
    }
    m
}

/// A lattice, [`ARM`] metres long upwards from its origin.
#[inline(never)]
pub fn crane_arm() -> Mesh {
    const PARTS: i32 = 6;
    let mut m = Mesh::new();
    let yellow = shiny(palette::PIPE_GAS);
    let half = |y: f32| 0.34 - 0.18 * y / ARM;
    let corner = |i: usize, y: f32| {
        let (x, z) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i % 4];
        v(x * half(y), y, z * half(y))
    };
    for i in 0..4 {
        rod(&mut m, corner(i, 0.0), corner(i, ARM), 0.1, yellow);
        for k in 0..PARTS {
            let at = |k: i32| ARM * k as f32 / PARTS as f32;
            let (low, high) = (at(k), at(k + 1));
            let (a, b) = if (k + i as i32) % 2 == 0 {
                (i, i + 1)
            } else {
                (i + 1, i)
            };
            rod(&mut m, corner(a, low), corner(b, high), 0.05, yellow);
        }
    }
    m.block(
        v(0.0, ARM - 0.1, 0.0),
        v(0.4, 0.3, 0.5),
        0.05,
        shiny(palette::DOOR_RED),
    );
    m
}

/// A cable, 1 m long upwards from its origin.
#[inline(never)]
pub fn cable() -> Mesh {
    let mut m = Mesh::new();
    let black = Surface::paint(palette::CABLE_BLACK);
    rod(&mut m, Vec3::ZERO, Vec3::Y, 0.09, black);
    m
}

/// An iron ball that has seen many walls.
#[inline(never)]
pub fn wrecking_ball() -> Mesh {
    let mut m = Mesh::new();
    let iron = shiny(palette::METAL_DARK);
    m.ball(Vec3::ZERO, Vec3::splat(0.6), Quat::IDENTITY, 9, iron);
    let collar = [(0.0, 0.0), (0.24, 0.0), (0.2, 0.2), (0.0, 0.22)];
    m.lathe(v(0.0, 0.52, 0.0), &collar, 8, shiny(palette::METAL));
    // A sad face, because it knows what comes.
    for x in [-0.2, 0.2] {
        let white = shiny(palette::EYE_WHITE);
        let dark = shiny(palette::EYE_DARK);
        m.ball(
            v(x, 0.14, -0.54),
            v(0.12, 0.14, 0.06),
            Quat::IDENTITY,
            5,
            white,
        );
        m.ball(
            v(x, 0.1, -0.6),
            v(0.05, 0.06, 0.03),
            Quat::IDENTITY,
            4,
            dark,
        );
    }
    m
}

/// Somebody on a scooter, with more pizzas than they can see over.
#[inline(never)]
pub fn courier() -> Mesh {
    let mut m = Mesh::new();
    let red = shiny(palette::DOOR_RED);
    let dark = Surface::paint(palette::METAL_DARK);
    for z in [-0.68, 0.62] {
        tyre(&mut m, v(0.0, 0.24, z), 0.24);
    }
    m.block(v(0.0, 0.3, 0.0), v(0.36, 0.1, 0.9), 0.03, red);
    m.block(v(0.0, 0.56, 0.45), v(0.4, 0.42, 0.7), 0.1, red);
    m.block(v(0.0, 0.8, 0.4), v(0.34, 0.09, 0.62), 0.03, dark);
    let shield = (v(0.0, 0.3, -0.42), v(0.0, 1.0, -0.56));
    m.beam(shield.0, shield.1, (0.44, 0.08), 0.8, 0.03, red);
    m.beam(
        v(-0.34, 1.05, -0.5),
        v(0.34, 1.05, -0.5),
        (0.06, 0.06),
        1.0,
        0.01,
        dark,
    );
    m.ball(
        v(0.0, 0.9, -0.62),
        Vec3::splat(0.09),
        Quat::IDENTITY,
        5,
        Surface::new(palette::WINDOW_GLOW, Material::Glow),
    );
    // The courier: legs, belly, arms and a helmet.
    let trousers = cloth(palette::WALL_NAVY);
    let jacket = cloth(palette::WALL_BARN);
    let skin = Surface::paint(palette::SKIN_TAN);
    for x in [-0.15f32, 0.15] {
        let (hip, knee) = (v(x, 0.9, 0.3), v(x * 1.3, 0.86, -0.1));
        m.tube(
            &[(hip, 0.11), (knee, 0.1), (v(x, 0.4, -0.16), 0.07)],
            7,
            trousers,
        );
        let (shoulder, elbow) = (v(x * 1.5, 1.38, 0.2), v(x * 2.3, 1.16, -0.1));
        m.tube(
            &[
                (shoulder, 0.09),
                (elbow, 0.08),
                (v(x * 2.0, 1.1, -0.44), 0.06),
            ],
            7,
            jacket,
        );
    }
    m.ball(
        v(0.0, 1.16, 0.26),
        v(0.25, 0.34, 0.22),
        Quat::IDENTITY,
        6,
        jacket,
    );
    m.ball(
        v(0.0, 1.62, 0.2),
        v(0.16, 0.18, 0.17),
        Quat::IDENTITY,
        6,
        skin,
    );
    m.ball(v(0.0, 1.7, 0.23), v(0.2, 0.17, 0.2), Quat::IDENTITY, 8, red);
    m.ball(
        v(0.0, 1.6, 0.03),
        Vec3::splat(0.05),
        Quat::IDENTITY,
        4,
        skin,
    );
    // A crooked pile of boxes on the back.
    for i in 0..6 {
        let a = i as f32 * TAU * 0.31;
        let at = v(0.03 * a.sin(), 0.9 + 0.09 * i as f32, 0.78 + 0.03 * a.cos());
        let tone = palette::WOOD_LIGHT.shade(if i % 2 == 0 { 1.1 } else { 0.95 });
        slab(
            &mut m,
            at,
            v(0.46, 0.08, 0.46),
            Surface::new(tone, Material::Cloth),
        );
    }
    slab(
        &mut m,
        v(0.0, 1.41, 0.78),
        v(0.2, 0.012, 0.2),
        Surface::paint(palette::DOOR_RED),
    );
    m
}
