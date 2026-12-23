//! Who comes when somebody phones: the water truck, the crane with its wrecking ball, and the pizza
//! courier. Vehicles stand on their origin and drive to -Z.

use super::{cloth, shiny, spool, v};
use crate::characters::shape::{HALF, Sculpt, toward};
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

/// A wheel that turns about X, for 120 triangles. Its inner side, away from `side`, is open.
pub(super) fn tyre(m: &mut Mesh, at: Vec3, r: f32, side: f32) {
    let w = r * 0.4;
    // Profiles run from left to right, so the ones for the right side go backwards.
    let mut turned = |profile: &[(f32, f32)], segs, s| {
        let mut profile: Vec<_> = profile.iter().map(|(r, x)| (*r, x * side)).collect();
        if side > 0.0 {
            profile.reverse();
        }
        spool(m, at, &profile, segs, s);
    };
    let rubber = [
        (r * 0.62, w * 0.80),
        (r * 0.92, w),
        (r, w * 0.55),
        (r * 0.98, -w * 0.9),
    ];
    turned(&rubber, 12, Surface::paint(palette::CABLE_BLACK));
    let hub = [
        (0.0, w * 1.05),
        (r * 0.22, w * 0.95),
        (r * 0.30, w * 0.50),
        (r * 0.64, w * 0.85),
    ];
    turned(&hub, 8, shiny(palette::METAL));
}

/// A flat round disc that looks along `out`, for `segs` triangles.
pub(super) fn round(m: &mut Mesh, at: Vec3, out: Vec3, r: f32, segs: usize, s: Surface) {
    m.dome(at, v(r, r * 0.25, r), toward(out), HALF, (1, segs), s);
}

/// The frame, six wheels and the cab, which both vehicles share. The cab has a face, as cars do.
#[inline(never)]
fn chassis(m: &mut Mesh, color: Rgb) {
    let dark = Surface::paint(palette::METAL_DARK);
    let black = Surface::paint(palette::CABLE_BLACK);
    let chrome = shiny(palette::METAL.mix(palette::EYE_WHITE, 0.35));
    let paint = shiny(color);
    let deep = shiny(color.shade(0.72));
    let cream = shiny(palette::TRIM_CREAM);
    m.block(v(0.0, 0.62, 0.1), v(1.5, 0.22, 5.2), 0.04, dark);
    for side in [-1.0f32, 1.0] {
        for z in [-1.85, 0.95, 2.0] {
            tyre(m, v(side * 0.98, 0.46, z), 0.46, side);
        }
        // Mudguards.
        for (z, long) in [(-1.85f32, 0.56f32), (1.475, 1.12)] {
            let y = 0.99;
            let ends = [v(side * 0.98, y, z - long), v(side * 0.98, y, z + long)];
            m.beam(ends[0], ends[1], (0.42, 0.06), 1.0, 0.02, deep);
            for (end, way) in [(ends[0], -1.0), (ends[1], 1.0)] {
                let wide = Vec3::X * 0.21;
                let low = end + v(0.0, -0.26, 0.10 * way);
                m.panel([low - wide, low + wide, end + wide, end - wide], deep);
                m.panel([end - wide, end + wide, low + wide, low - wide], deep);
            }
        }
    }
    m.block(v(0.0, 1.14, -2.05), v(2.1, 0.86, 1.3), 0.12, paint);
    // The roof is smaller than the seats, and the front leans back.
    m.beam(
        v(0.0, 1.5, -1.95),
        v(0.0, 2.35, -1.8),
        (2.0, 1.2),
        0.86,
        0.1,
        paint,
    );
    m.block(v(0.0, 1.545, -2.06), v(2.14, 0.07, 1.34), 0.02, cream);
    // The windscreen with a frame and the sky in it.
    let screen = |x: f32, y: f32, out: f32| {
        v(
            x * (0.80 - 0.10 * y),
            1.66 + 0.52 * y,
            -2.545 + 0.075 * y - out,
        )
    };
    let glass = shiny(palette::WINDOW_GLASS.shade(0.72));
    let pane = |m: &mut Mesh, x: [f32; 4], y: [f32; 2], out: f32, s| {
        m.panel(
            [
                screen(x[1], y[0], out),
                screen(x[0], y[0], out),
                screen(x[2], y[1], out),
                screen(x[3], y[1], out),
            ],
            s,
        );
    };
    pane(m, [-1.06, 1.06, -1.06, 1.06], [-0.07, 1.08], 0.004, black);
    pane(m, [-1.0, 1.0, -1.0, 1.0], [0.0, 1.0], 0.010, glass);
    for (x, wide) in [(0.25, 0.28), (0.62, 0.10)] {
        let light = shiny(palette::WINDOW_GLASS.mix(palette::EYE_WHITE, 0.45));
        pane(
            m,
            [x - 0.45, x - 0.45 + wide, x, x + wide],
            [0.0, 1.0],
            0.014,
            light,
        );
    }
    m.beam(
        v(0.0, 2.30, -2.42),
        v(0.0, 2.25, -2.72),
        (1.72, 0.05),
        1.0,
        0.015,
        deep,
    );
    for side in [-1.0f32, 1.0] {
        rod(
            m,
            v(side * 0.45, 1.64, -2.565),
            v(side * 0.10, 1.90, -2.535),
            0.022,
            black,
        );
        // Doors, with a window, a handle and a step.
        let door = |y: f32| side * (1.012 - 0.165 * (y - 1.5).max(0.0));
        let wall = |z0: f32, z1: f32, y0: f32, y1: f32, out: f32| {
            let mut p = [
                v(door(y0) + side * out, y0, z0),
                v(door(y0) + side * out, y0, z1),
                v(door(y1) + side * out, y1, z1),
                v(door(y1) + side * out, y1, z0),
            ];
            if side > 0.0 {
                p.reverse();
            }
            p
        };
        m.panel(wall(-2.36, -1.50, 1.60, 2.20, 0.004), black);
        m.panel(wall(-2.31, -1.55, 1.64, 2.16, 0.008), glass);
        slab(m, v(side * 1.055, 1.30, -1.62), v(0.05, 0.05, 0.20), chrome);
        slab(m, v(side * 1.0, 0.60, -1.12), v(0.34, 0.05, 0.36), chrome);
        // Round eyes below, mirrors for ears.
        let lamp = v(side * 0.70, 1.10, -2.70);
        round(m, lamp, Vec3::NEG_Z, 0.215, 10, chrome);
        round(
            m,
            lamp - Vec3::Z * 0.035,
            Vec3::NEG_Z,
            0.155,
            10,
            Surface::new(palette::WINDOW_GLOW, Material::Glow),
        );
        round(
            m,
            v(side * 0.89, 0.82, -2.70),
            Vec3::NEG_Z,
            0.06,
            6,
            Surface::new(palette::HAZARD, Material::Glow),
        );
        let ear = v(side * 1.24, 1.92, -2.42);
        rod(m, v(side * 0.94, 1.76, -2.36), ear, 0.03, black);
        slab(m, ear, v(0.15, 0.40, 0.08), deep);
        // Beacons on the roof.
        m.dome(
            v(side * 0.55, 2.36, -1.85),
            v(0.11, 0.15, 0.11),
            Quat::IDENTITY,
            HALF,
            (2, 7),
            Surface::new(palette::HAZARD, Material::Glow),
        );
    }
    // A grille that grins.
    let grin = |k: f32, y: f32| {
        let x = -0.40 + 0.80 * k;
        v(x, y + 0.10 * (2.0 * k - 1.0).powi(2), -2.712)
    };
    for i in 0..6 {
        let (a, b) = (i as f32 / 6.0, (i + 1) as f32 / 6.0);
        let tall = |k: f32| 0.13 - 0.07 * (2.0 * k - 1.0).powi(2);
        m.panel(
            [
                grin(b, 0.95 - tall(b)),
                grin(a, 0.95 - tall(a)),
                grin(a, 0.95 + tall(a)),
                grin(b, 0.95 + tall(b)),
            ],
            black,
        );
        if i > 0 {
            let up = Vec3::Y * tall(a);
            rod(m, grin(a, 0.95) - up, grin(a, 0.95) + up, 0.045, chrome);
        }
    }
    m.block(v(0.0, 0.60, -2.76), v(2.2, 0.22, 0.16), 0.05, chrome);
    let plate = shiny(palette::PAPER);
    slab(m, v(0.0, 0.60, -2.85), v(0.46, 0.13, 0.02), plate);
    // The exhaust.
    m.lathe(
        v(-0.72, 0.0, -1.18),
        &[
            (0.055, 0.75),
            (0.055, 1.10),
            (0.085, 1.12),
            (0.085, 1.95),
            (0.05, 1.98),
            (0.05, 2.62),
        ],
        7,
        chrome,
    );
}

#[inline(never)]
pub fn water_truck() -> Mesh {
    let mut m = Mesh::new();
    chassis(&mut m, palette::PIPE_WATER);
    // The tank lies on its side, wider than high.
    let start = m.vertices.len();
    let tank = [
        (0.0, 0.0),
        (0.70, 0.05),
        (0.93, 0.22),
        (0.95, 0.60),
        (0.95, 2.80),
        (0.93, 3.20),
        (0.70, 3.36),
        (0.0, 3.40),
    ];
    let white = shiny(palette::WALL_WHITE);
    m.lathe(Vec3::ZERO, &tank, 14, white);
    // Hoops around it, and a wave along its side.
    for y in [0.62, 1.66, 2.70] {
        let hoop = [(0.95, 0.0), (0.985, 0.02), (0.985, 0.12), (0.95, 0.14)];
        m.lathe(Vec3::Y * y, &hoop, 14, shiny(palette::METAL));
    }
    m.bend_from(start, |p| v(p.x * 1.08, 1.62 - p.z * 0.88, p.y - 0.95));
    let blue = shiny(palette::PIPE_WATER);
    for side in [-1.0f32, 1.0] {
        let at = |z: f32, y: f32| {
            let k = (y - 1.62) / 0.88;
            v(
                side * (1.045 * (1.0 - k * k / 0.92).max(0.0).sqrt() + 0.012),
                y,
                z,
            )
        };
        for i in 0..8 {
            let z = |i: usize| -0.62 + 2.9 * i as f32 / 8.0;
            let top = |i: usize| 1.44 + 0.09 * if i.is_multiple_of(2) { 1.0 } else { -1.0 };
            let (a, b) = (z(i), z(i + 1));
            let mut p = [at(a, 1.14), at(b, 1.14), at(b, top(i + 1)), at(a, top(i))];
            if side > 0.0 {
                p.reverse();
            }
            m.panel(p, blue);
        }
        // A painted drop that smiles.
        let x = side * 1.035;
        m.ball(
            v(x, 1.72, 0.85),
            v(0.04, 0.24, 0.24),
            Quat::IDENTITY,
            5,
            blue,
        );
        m.beam(
            v(x, 1.80, 0.85),
            v(x, 2.14, 0.85),
            (0.07, 0.34),
            0.08,
            0.01,
            blue,
        );
        for z in [0.77, 0.93] {
            round(
                &mut m,
                v(x + side * 0.034, 1.76, z),
                Vec3::X * side,
                0.038,
                6,
                white,
            );
        }
        // Rails to hold on to, on top.
        rod(
            &mut m,
            v(side * 0.42, 2.52, -0.55),
            v(side * 0.42, 2.52, 2.05),
            0.04,
            shiny(palette::DOOR_RED),
        );
        for z in [-0.5, 0.75, 2.0] {
            rod(
                &mut m,
                v(side * 0.42, 2.36, z),
                v(side * 0.42, 2.52, z),
                0.035,
                shiny(palette::DOOR_RED),
            );
        }
    }
    // The nozzle on the roof of the tank.
    let metal = shiny(palette::METAL);
    m.lathe(
        v(0.0, 2.4, 0.0),
        &[
            (0.30, 0.0),
            (0.30, 0.08),
            (0.20, 0.12),
            (0.14, 0.45),
            (0.0, 0.5),
        ],
        9,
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

/// The jet of the water truck, one metre along +Y, to be stretched.
pub fn water() -> Mesh {
    super::garden::stream(0.24)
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
    // The seat of the crane driver, with windows all around.
    m.block(v(-0.80, 2.05, 0.35), v(0.72, 1.15, 0.95), 0.08, yellow);
    let glass = shiny(palette::WINDOW_GLASS.shade(0.8));
    slab(&mut m, v(-0.80, 2.22, 0.35), v(0.735, 0.55, 0.74), glass);
    slab(&mut m, v(-0.80, 2.22, 0.35), v(0.54, 0.55, 0.965), glass);
    m.dome(
        v(-0.80, 2.62, 0.35),
        v(0.10, 0.14, 0.10),
        Quat::IDENTITY,
        HALF,
        (2, 7),
        Surface::new(palette::HAZARD, Material::Glow),
    );
    // Louvres of the engine.
    for i in 0..4 {
        for side in [-1.0f32, 1.0] {
            slab(
                &mut m,
                v(side * 0.752, 1.66 + 0.12 * i as f32, 1.35),
                v(0.02, 0.05, 0.7),
                dark,
            );
        }
    }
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
    let deep = shiny(palette::ROOF_BRICK.shade(0.85));
    let cream = shiny(palette::TRIM_CREAM);
    let dark = Surface::paint(palette::METAL_DARK);
    let chrome = shiny(palette::METAL);
    for z in [-0.68, 0.62] {
        for side in [-1.0, 1.0] {
            tyre(&mut m, v(0.0, 0.24, z), 0.24, side);
        }
    }
    // Shapes along the scooter: `(z, half width, bottom, top)`.
    let hull = |m: &mut Mesh, slices: &[(f32, f32, f32, f32)], s| {
        let rows: Vec<Vec<Vec3>> = slices
            .iter()
            .rev()
            .map(|(z, wide, low, high)| {
                (0..8)
                    .map(|q| {
                        let (sin, cos) = (TAU * q as f32 / 8.0).sin_cos();
                        let (middle, tall) = ((low + high) / 2.0, (high - low) / 2.0);
                        v(wide * cos, middle + tall * sin, *z)
                    })
                    .collect()
            })
            .collect();
        m.grid(&rows, true, s, |_, _| s.color);
    };
    // The rump over the back wheel, the seat, and the mudguard in front.
    hull(
        &mut m,
        &[
            (0.08, 0.0, 0.50, 0.50),
            (0.10, 0.15, 0.34, 0.74),
            (0.38, 0.21, 0.32, 0.80),
            (0.66, 0.19, 0.38, 0.78),
            (0.92, 0.08, 0.52, 0.66),
            (0.95, 0.0, 0.58, 0.58),
        ],
        red,
    );
    hull(
        &mut m,
        &[
            (0.06, 0.0, 0.80, 0.80),
            (0.10, 0.13, 0.75, 0.85),
            (0.50, 0.16, 0.75, 0.87),
            (0.66, 0.0, 0.82, 0.82),
        ],
        dark,
    );
    hull(
        &mut m,
        &[
            (-0.95, 0.0, 0.34, 0.34),
            (-0.88, 0.07, 0.34, 0.46),
            (-0.68, 0.09, 0.42, 0.56),
            (-0.48, 0.05, 0.36, 0.50),
            (-0.44, 0.0, 0.40, 0.40),
        ],
        red,
    );
    m.block(v(0.0, 0.30, -0.12), v(0.36, 0.07, 0.60), 0.025, deep);
    // The shield with a stripe and a number plate, and the handlebar.
    let shield = (v(0.0, 0.30, -0.42), v(0.0, 1.00, -0.56));
    m.beam(shield.0, shield.1, (0.44, 0.08), 0.8, 0.03, red);
    let along = (shield.1 - shield.0).normalize();
    let ahead = v(0.0, along.z, -along.y).normalize() * 0.043;
    let ahead = if ahead.z > 0.0 { -ahead } else { ahead };
    let on = |x: f32, k: f32| shield.0.lerp(shield.1, k) + ahead + Vec3::X * x;
    m.panel(
        [
            on(0.05, 0.06),
            on(-0.05, 0.06),
            on(-0.05, 0.62),
            on(0.05, 0.62),
        ],
        cream,
    );
    m.limb(
        &[
            (v(-0.36, 1.07, -0.44), 0.028),
            (v(-0.18, 1.05, -0.50), 0.018),
            (v(0.0, 1.03, -0.53), 0.022),
            (v(0.18, 1.05, -0.50), 0.018),
            (v(0.36, 1.07, -0.44), 0.028),
        ],
        6,
        dark,
    );
    m.ball(
        v(0.0, 0.98, -0.57),
        v(0.11, 0.11, 0.09),
        Quat::IDENTITY,
        4,
        red,
    );
    round(&mut m, v(0.0, 0.98, -0.645), Vec3::NEG_Z, 0.092, 9, chrome);
    round(
        &mut m,
        v(0.0, 0.98, -0.66),
        Vec3::NEG_Z,
        0.070,
        9,
        Surface::new(palette::WINDOW_GLOW, Material::Glow),
    );
    for side in [-1.0f32, 1.0] {
        let mirror = v(side * 0.30, 1.30, -0.50);
        rod(&mut m, v(side * 0.24, 1.06, -0.49), mirror, 0.016, chrome);
        m.ball(mirror, v(0.055, 0.045, 0.018), Quat::IDENTITY, 3, red);
    }

    // The courier: legs with big shoes, a belly, arms, and a helmet with goggles.
    let trousers = cloth(palette::WALL_NAVY);
    let jacket = cloth(palette::WALL_BUTTER);
    let skin = Surface::paint(palette::SKIN_TAN);
    for side in [-1.0f32, 1.0] {
        m.limb(
            &[
                (v(side * 0.11, 0.92, 0.32), 0.12),
                (v(side * 0.21, 0.88, -0.08), 0.10),
                (v(side * 0.15, 0.42, -0.14), 0.075),
            ],
            7,
            trousers,
        );
        m.ball(
            v(side * 0.15, 0.375, -0.19),
            v(0.07, 0.055, 0.14),
            Quat::IDENTITY,
            4,
            Surface::paint(palette::EYE_WHITE),
        );
        m.limb(
            &[
                (v(side * 0.20, 1.40, 0.20), 0.095),
                (v(side * 0.36, 1.18, -0.08), 0.085),
                (v(side * 0.31, 1.09, -0.36), 0.065),
            ],
            7,
            jacket,
        );
        m.ball(
            v(side * 0.31, 1.085, -0.43),
            v(0.07, 0.06, 0.07),
            Quat::IDENTITY,
            4,
            Surface::paint(palette::BOOT),
        );
    }
    let belly = [
        [0.84, 0.18, 0.17, 0.0, 0.30],
        [0.98, 0.26, 0.24, 0.0, 0.26],
        [1.20, 0.27, 0.24, 0.0, 0.25],
        [1.40, 0.21, 0.17, 0.0, 0.23],
        [1.50, 0.08, 0.08, 0.0, 0.21],
        [1.52, 0.0, 0.0, 0.0, 0.21],
    ];
    let (yellow, stripe) = (jacket.color, palette::DOOR_RED);
    m.loft(
        &belly,
        10,
        jacket,
        |row, _| if row == 2 { stripe } else { yellow },
    );
    // A scarf that has been fast once.
    let scarf = cloth(palette::DOOR_RED);
    let ring: Vec<Vec3> = (0..8)
        .map(|q| {
            let (s, c) = (q as f32 * TAU / 8.0).sin_cos();
            v(c * 0.105, 1.485 + 0.015 * s, 0.20 + s * 0.105)
        })
        .collect();
    m.hoop(&ring, 0.036, 5, scarf);
    m.limb(
        &[
            (v(0.05, 1.49, 0.29), 0.035),
            (v(0.10, 1.55, 0.46), 0.045),
            (v(0.14, 1.50, 0.62), 0.040),
            (v(0.15, 1.56, 0.76), 0.012),
        ],
        5,
        scarf,
    );
    m.ball(
        v(0.0, 1.62, 0.18),
        v(0.155, 0.165, 0.160),
        Quat::IDENTITY,
        6,
        skin,
    );
    m.ball(
        v(0.0, 1.61, -0.005),
        v(0.050, 0.046, 0.056),
        Quat::IDENTITY,
        5,
        skin.color(palette::SKIN_TAN.mix(palette::BLUSH, 0.45)),
    );
    // A smile that means "sign here".
    m.limb(
        &[
            (v(-0.065, 1.555, 0.035), 0.010),
            (v(0.0, 1.530, 0.018), 0.013),
            (v(0.065, 1.555, 0.035), 0.010),
        ],
        5,
        Surface::paint(palette::ROOF_PLUM),
    );
    for side in [-1.0f32, 1.0] {
        let out = v(side * 0.35, 0.10, -1.0).normalize();
        let eye = v(side * 0.068, 1.675, 0.040);
        round(&mut m, eye + out * 0.008, out, 0.062, 9, dark);
        round(
            &mut m,
            eye + out * 0.018,
            out,
            0.050,
            9,
            shiny(palette::EYE_WHITE),
        );
        round(
            &mut m,
            eye + out * 0.030 + v(-0.010 * side, 0.0, 0.0),
            out,
            0.020,
            6,
            shiny(palette::EYE_DARK),
        );
    }
    m.dome(
        v(0.0, 1.70, 0.20),
        v(0.200, 0.190, 0.215),
        Quat::from_rotation_x(0.12),
        HALF,
        (4, 12),
        red,
    );
    m.dome(
        v(0.0, 1.705, 0.10),
        v(0.170, 0.030, 0.200),
        Quat::from_rotation_x(-0.10),
        HALF,
        (1, 10),
        deep,
    );
    // A slice of pizza on the helmet, so that everybody knows.
    let slice = |x: f32, y: f32, z: f32| v(x, 1.885 + y, 0.20 + z);
    let cheese = Surface::paint(palette::PIPE_GAS);
    let crust = Surface::paint(palette::WOOD_LIGHT);
    for x in [-0.018f32, 0.018] {
        let mut p = [
            slice(x, 0.0, -0.02),
            slice(x, 0.17, 0.10),
            slice(x, 0.17, -0.14),
        ];
        if x < 0.0 {
            p.swap(1, 2);
        }
        m.panel([p[0], p[1], p[2], p[0]], cheese);
        for (y, z) in [(0.12, 0.03), (0.13, -0.07), (0.06, -0.02)] {
            let at = slice(x, y, z);
            round(&mut m, at, Vec3::X * x.signum(), 0.022, 6, red);
        }
    }
    m.beam(
        slice(0.0, 0.18, -0.16),
        slice(0.0, 0.18, 0.12),
        (0.05, 0.05),
        1.0,
        0.015,
        crust,
    );

    // A crooked pile of boxes on the back, held by a strap.
    slab(&mut m, v(0.0, 0.84, 0.80), v(0.44, 0.03, 0.42), chrome);
    for i in 0..7 {
        let a = i as f32 * TAU * 0.31;
        let at = v(
            0.03 * a.sin(),
            0.90 + 0.085 * i as f32,
            0.80 + 0.03 * a.cos(),
        );
        let tone = palette::WOOD_LIGHT.mix(palette::PAPER, if i % 2 == 0 { 0.65 } else { 0.45 });
        let turn = Quat::from_rotation_y(0.10 * a.cos());
        let start = m.vertices.len();
        slab(&mut m, Vec3::ZERO, v(0.46, 0.075, 0.46), cloth(tone));
        slab(
            &mut m,
            v(0.0, 0.0, 0.232),
            v(0.24, 0.035, 0.004),
            Surface::paint(palette::DOOR_RED),
        );
        m.transform_from(start, glam::Affine3A::from_rotation_translation(turn, at));
    }
    for x in [-0.242, 0.242] {
        slab(&mut m, v(x, 1.16, 0.80), v(0.02, 0.64, 0.05), dark);
    }
    slab(&mut m, v(0.0, 1.475, 0.80), v(0.50, 0.02, 0.05), dark);
    m
}
