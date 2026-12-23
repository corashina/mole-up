//! Things from the house that became weapons. The front is -Z. What stands on the lawn has its
//! origin there, and whoever aims it looks at its back.

use super::arms::bore;
use super::calls::{rod, round, slab, tyre};
use super::{cloth, shiny, v};
use crate::characters::shape::{HALF, Sculpt};
use crate::mesh::{Grain, Material, Mesh, Surface};
use crate::palette::{self, Rgb};
use glam::{Affine3A, Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// Tennis balls. Brighter than real ones, because the basket shades them.
const FELT: Rgb = Rgb::hex(0xDDEB4A);

fn paint(c: Rgb) -> Surface {
    Surface::paint(c)
}

fn glow(c: Rgb) -> Surface {
    Surface::new(c, Material::Glow)
}

/// A wide eye that looks along `out`, for 25 triangles.
fn eye(m: &mut Mesh, at: Vec3, out: Vec3, r: f32, look: Vec3) {
    round(m, at, out, r, 10, shiny(palette::EYE_WHITE));
    let pupil = at + out * (r * 0.27) + look * r;
    round(m, pupil, out, r * 0.46, 8, shiny(palette::EYE_DARK));
    let glint = pupil + out * (r * 0.12) + v(r * 0.14, r * 0.16, 0.0);
    round(m, glint, out, r * 0.14, 5, glow(palette::EYE_WHITE));
}

/// A dial with a needle that looks along +Z, for whoever stands behind a machine.
fn dial(m: &mut Mesh, at: Vec3, r: f32, needle: f32) {
    round(m, at, Vec3::Z, r, 10, shiny(palette::METAL));
    let face = at + Vec3::Z * (r * 0.26);
    round(m, face, Vec3::Z, r * 0.82, 10, paint(palette::PAPER));
    let (s, c) = needle.sin_cos();
    let (tip, side) = (v(-s, c, 0.0) * r * 0.66, v(c, s, 0.0) * r * 0.10);
    let from = face + Vec3::Z * (r * 0.26);
    m.panel(
        [from - side, from + side, from + tip, from + tip],
        paint(palette::DOOR_RED),
    );
}

/// The line on a tennis ball, for `t` from 0 to 1.
fn seam(t: f32) -> Vec3 {
    let a = t * TAU;
    v(
        0.74 * a.cos() + 0.26 * (3.0 * a).cos(),
        0.74 * a.sin() - 0.26 * (3.0 * a).sin(),
        0.877 * (2.0 * a).sin(),
    )
    .normalize()
}

/// A ball with its white line. It is larger than a real one, so that people see it come.
#[inline(never)]
pub fn tennis_ball() -> Mesh {
    const R: f32 = 0.085;
    const STEPS: usize = 18;
    let mut m = Mesh::new();
    let felt = cloth(FELT);
    m.ball(Vec3::ZERO, Vec3::splat(R), Quat::IDENTITY, 5, felt);
    let row = |side: f32| -> Vec<Vec3> {
        (0..STEPS)
            .map(|i| {
                let t = i as f32 / STEPS as f32;
                let at = seam(t);
                let along = (seam(t + 0.01) - at).normalize();
                (at * 1.015 + at.cross(along) * side * 0.10) * R
            })
            .collect()
    };
    let line = cloth(palette::EYE_WHITE);
    m.grid(&[row(1.0), row(-1.0)], true, line, &|_, _| line.color);
    m
}

/// A box of balls on wheels with a basket. The barrel is [`tennis_barrel`].
#[inline(never)]
pub fn tennis_machine() -> Mesh {
    let mut m = Mesh::new();
    let green = shiny(palette::HEDGE.mix(palette::WALL_TEAL, 0.35));
    let cream = shiny(palette::TRIM_CREAM);
    let dark = paint(palette::METAL_DARK);
    let chrome = shiny(palette::METAL);
    m.block(v(0.0, 0.54, 0.12), v(0.70, 0.60, 0.80), 0.09, green);
    slab(&mut m, v(0.0, 0.60, 0.12), v(0.715, 0.09, 0.62), cream);
    slab(&mut m, v(0.0, 0.60, 0.12), v(0.52, 0.09, 0.815), cream);
    // A net hangs at the front, and a ball waits in front of it.
    for i in 0..5 {
        let x = -0.2 + 0.1 * i as f32;
        slab(&mut m, v(x, 0.42, -0.286), v(0.012, 0.20, 0.012), cream);
    }
    for y in [0.33, 0.42, 0.51] {
        slab(&mut m, v(0.0, y, -0.288), v(0.44, 0.012, 0.012), cream);
    }
    for side in [-1.0f32, 1.0] {
        tyre(&mut m, v(side * 0.42, 0.24, 0.35), 0.24, side);
        // The arms that carry the barrel, and the front legs.
        rod(
            &mut m,
            v(side * 0.24, 0.78, 0.0),
            v(side * 0.24, 1.18, 0.0),
            0.07,
            chrome,
        );
        rod(
            &mut m,
            v(side * 0.25, 0.30, -0.20),
            v(side * 0.27, 0.04, -0.24),
            0.06,
            chrome,
        );
        slab(
            &mut m,
            v(side * 0.27, 0.02, -0.24),
            v(0.13, 0.04, 0.13),
            dark,
        );
        // The bar to push it.
        rod(
            &mut m,
            v(side * 0.28, 0.72, 0.50),
            v(side * 0.28, 1.04, 0.84),
            0.045,
            chrome,
        );
    }
    let bar = [
        (v(-0.33, 1.05, 0.85), 0.034),
        (v(0.0, 1.05, 0.86), 0.028),
        (v(0.33, 1.05, 0.85), 0.034),
    ];
    m.limb(&bar, 7, shiny(palette::DOOR_RED));
    // The side of the player: two dials, a switch, a lamp and the slots of the motor.
    slab(
        &mut m,
        v(0.0, 0.66, 0.52),
        v(0.46, 0.24, 0.03),
        shiny(palette::METAL_DARK),
    );
    dial(&mut m, v(-0.13, 0.67, 0.537), 0.075, 0.7);
    dial(&mut m, v(0.05, 0.67, 0.537), 0.075, -0.9);
    slab(&mut m, v(0.17, 0.64, 0.54), v(0.03, 0.09, 0.02), chrome);
    m.ball(
        v(0.17, 0.68, 0.575),
        Vec3::splat(0.026),
        Quat::IDENTITY,
        4,
        shiny(palette::DOOR_RED),
    );
    round(
        &mut m,
        v(0.17, 0.745, 0.537),
        Vec3::Z,
        0.022,
        7,
        glow(palette::WINDOW_GLOW),
    );
    for i in 0..3 {
        slab(
            &mut m,
            v(0.0, 0.34 + 0.06 * i as f32, 0.522),
            v(0.36, 0.025, 0.02),
            dark,
        );
    }
    // The basket of wire is full.
    let (low, high) = (v(0.0, 0.86, 0.30), v(0.0, 1.42, 0.30));
    let on = |c: Vec3, r: f32, q: usize| {
        let (s, co) = (q as f32 * TAU / 10.0).sin_cos();
        c + v(co, 0.0, s) * r
    };
    for q in 0..10 {
        rod(&mut m, on(low, 0.20, q), on(high, 0.35, q), 0.016, chrome);
    }
    for (k, r) in [(0.45, 0.012), (1.0, 0.022)] {
        let c = low.lerp(high, k);
        let ring: Vec<Vec3> = (0..10).map(|q| on(c, 0.20 + 0.15 * k, q)).collect();
        m.hoop(&ring, r, 4, chrome);
    }
    let felt = cloth(FELT);
    // The lower ones are one heap, which has only its outside.
    m.loft(
        &[
            [0.87, 0.18, 0.18, 0.0, 0.30],
            [1.08, 0.23, 0.23, 0.0, 0.30],
            [1.30, 0.29, 0.29, 0.0, 0.30],
            [1.36, 0.0, 0.0, 0.0, 0.30],
        ],
        10,
        felt,
        &|row, q| {
            felt.color
                .shade(if (row + q) % 2 == 0 { 0.80 } else { 1.0 })
        },
    );
    for i in 0..8 {
        let a = i as f32 * TAU / 6.0;
        let (out, up) = if i < 6 { (0.21, 1.36) } else { (0.07, 1.45) };
        let at = v(
            out * a.cos(),
            up + 0.02 * (a * 2.0).sin(),
            0.30 + out * a.sin(),
        );
        m.ball(at, Vec3::splat(0.092), Quat::from_rotation_y(a), 4, felt);
    }
    m
}

/// Two wheels that spin the balls out of a snout. It turns about its origin.
#[inline(never)]
pub fn tennis_barrel() -> Mesh {
    let mut m = Mesh::new();
    let red = shiny(palette::DOOR_RED);
    let cream = shiny(palette::TRIM_CREAM);
    let dark = shiny(palette::METAL_DARK);
    let mouth = [(0.0, -0.34), (0.105, -0.36), (0.125, -0.60)];
    bore(&mut m, Vec3::ZERO, &mouth, 12, paint(palette::INK));
    let lip = [
        (0.125, -0.60),
        (0.165, -0.61),
        (0.170, -0.54),
        (0.130, -0.52),
    ];
    bore(&mut m, Vec3::ZERO, &lip, 12, cream);
    let pipe = [
        (0.130, -0.52),
        (0.125, -0.24),
        (0.165, -0.16),
        (0.170, 0.14),
    ];
    bore(&mut m, Vec3::ZERO, &pipe, 12, red);
    let back = [(0.170, 0.14), (0.12, 0.22), (0.0, 0.24)];
    bore(&mut m, Vec3::ZERO, &back, 12, dark);
    // One wheel above and one below, half inside the pipe.
    for y in [-0.17, 0.17] {
        for side in [-1.0f32, 1.0] {
            let at = v(0.0, y, -0.12);
            let mut disc = vec![(0.155, 0.0), (0.155, 0.045), (0.05, 0.062), (0.0, 0.062)];
            if side < 0.0 {
                disc = disc.iter().rev().map(|(r, x)| (*r, -x)).collect();
            }
            super::spool(&mut m, at, &disc, 10, dark);
        }
    }
    // The eyes sit on the pipe and look where it shoots.
    for side in [-1.0f32, 1.0] {
        let at = v(side * 0.092, 0.185, -0.47);
        m.ball(at, v(0.086, 0.096, 0.066), Quat::IDENTITY, 5, red);
        let out = v(side * 0.12, 0.10, -1.0).normalize();
        eye(
            &mut m,
            at + out * 0.056,
            out,
            0.080,
            v(-side * 0.22, -0.08, 0.0),
        );
    }
    // Something to hold on to.
    m.limb(
        &[
            (v(0.0, 0.10, 0.17), 0.022),
            (v(0.0, 0.24, 0.24), 0.022),
            (v(0.0, 0.10, 0.33), 0.022),
            (v(0.0, -0.06, 0.22), 0.022),
        ],
        6,
        cream,
    );
    m
}

/// A vacuum cleaner for two hands, held like a blunderbuss. The origin is the eye of whoever
/// carries it. The hands of the player are [`super::hands`].
#[inline(never)]
pub fn vacuum() -> Mesh {
    let mut m = Mesh::new();
    let red = shiny(palette::DOOR_RED);
    let deep = shiny(palette::DOOR_RED.shade(0.70));
    let cream = shiny(palette::TRIM_CREAM);
    let dark = shiny(palette::METAL_DARK.shade(0.7));
    let chrome = shiny(palette::METAL.mix(palette::EYE_WHITE, 0.3));
    // Built around the grip, which stands at the origin. The motor lies above it.
    let c = v(0.0, 0.105, 0.0);
    let hood = [
        (0.040, -0.350),
        (0.085, -0.315),
        (0.098, -0.270),
        (0.100, -0.235),
    ];
    bore(&mut m, c, &hood, 12, red);
    let glass = [(0.093, -0.235), (0.096, -0.170), (0.093, -0.105)];
    bore(&mut m, c, &glass, 12, shiny(palette::WINDOW_GLASS));
    let tail = [(0.100, -0.105), (0.102, 0.0), (0.080, 0.032), (0.0, 0.040)];
    bore(&mut m, c, &tail, 12, red);
    // Slots for the air, right in front of whoever aims.
    for i in 0..3 {
        let y = -0.030 + 0.030 * i as f32;
        slab(&mut m, c + v(0.0, y, 0.040), v(0.080, 0.012, 0.012), dark);
    }
    for z in [-0.235, -0.105] {
        let ring = [
            (0.093, z - 0.008),
            (0.107, z - 0.006),
            (0.107, z + 0.006),
            (0.093, z + 0.008),
        ];
        bore(&mut m, c, &ring, 12, cream);
    }
    // Fluff, and a sock that somebody misses.
    for i in 0..4 {
        let a = i as f32 * 1.9;
        m.ball(
            c + v(
                0.072 * a.cos(),
                0.072 * a.sin().abs(),
                -0.205 + 0.022 * i as f32,
            ),
            v(0.030, 0.026, 0.024),
            Quat::from_rotation_z(a),
            3,
            cloth(if i == 1 {
                palette::WALL_BUTTER
            } else {
                palette::METAL
            }),
        );
    }
    // The bag hangs at the side, blown up, so that whoever aims sees past it.
    let bag = cloth(palette::WALL_TEAL);
    let slices: Vec<Vec<Vec3>> = [
        (-0.270f32, 0.0f32),
        (-0.262, 0.028),
        (-0.215, 0.062),
        (-0.140, 0.076),
        (-0.060, 0.066),
        (-0.010, 0.030),
        (0.0, 0.0),
    ]
    .iter()
    .rev()
    .map(|(z, r)| {
        (0..12)
            .map(|q| {
                let (s, co) = (q as f32 * TAU / 12.0).sin_cos();
                let r = r * if q % 2 == 0 { 1.05 } else { 0.95 };
                c + v(0.158 + co * r, -0.045 + s * r * 1.15, *z)
            })
            .collect()
    })
    .collect();
    rod(
        &mut m,
        c + v(0.06, -0.01, -0.05),
        c + v(0.13, -0.04, -0.05),
        0.045,
        dark,
    );
    let light = palette::WALL_TEAL.mix(palette::PAPER, 0.35);
    m.grid(&slices, true, bag, &|row, q| {
        if (row + q / 2) % 2 == 0 {
            light
        } else {
            bag.color
        }
    });
    // The pipe, a clip, and the wide foot with its brush.
    let pipe = [(0.030, -0.640), (0.030, -0.345)];
    bore(&mut m, c, &pipe, 10, chrome);
    let clip = [
        (0.030, -0.500),
        (0.040, -0.495),
        (0.040, -0.455),
        (0.030, -0.450),
    ];
    bore(&mut m, c, &clip, 10, dark);
    let start = m.vertices.len();
    let throat = [(0.0, -0.700), (0.040, -0.800)];
    bore(&mut m, c, &throat, 12, paint(palette::INK));
    let foot = [
        (0.040, -0.800),
        (0.050, -0.800),
        (0.052, -0.745),
        (0.036, -0.655),
        (0.036, -0.620),
        (0.030, -0.615),
    ];
    bore(&mut m, c, &foot, 12, red);
    m.bend_from(start, |p| {
        let k = ((-p.z - 0.64) / 0.10).clamp(0.0, 1.0);
        v(
            p.x * (1.0 + 2.4 * k),
            c.y + (p.y - c.y) * (1.0 - 0.15 * k),
            p.z,
        )
    });
    for i in 0..9 {
        let x = -0.128 + 0.032 * i as f32;
        let from = c + v(x, -0.040, -0.785);
        rod(
            &mut m,
            from,
            from + v(x * 0.10, -0.030, -0.012),
            0.012,
            cream,
        );
    }
    // A hose from the motor to the pipe, with ribs.
    let ribs: Vec<(Vec3, f32)> = (0..=12)
        .map(|i| {
            let k = i as f32 / 12.0;
            let (s, co) = (PI * k).sin_cos();
            let at = c + v(
                0.075 * s + 0.02,
                -0.075 * s - 0.05 * co - 0.01,
                -0.285 - 0.23 * k,
            );
            (at, if i % 2 == 0 { 0.021 } else { 0.015 })
        })
        .collect();
    m.limb(&ribs, 7, dark);
    // The grip with its trigger, and the cable, which is not plugged in anywhere.
    m.beam(
        v(0.0, 0.030, 0.005),
        v(0.0, -0.075, 0.024),
        (0.036, 0.046),
        0.95,
        0.010,
        dark,
    );
    slab(&mut m, v(0.0, 0.0, -0.027), v(0.014, 0.034, 0.016), cream);
    m.limb(
        &[
            (v(0.0, -0.07, 0.024), 0.009),
            (v(0.01, -0.17, 0.04), 0.008),
            (v(0.05, -0.30, 0.06), 0.008),
            (v(0.09, -0.45, 0.05), 0.008),
        ],
        5,
        deep,
    );
    m.transform_from(0, Affine3A::from_mat4(super::hands::vacuum_rest()));
    m
}

/// A washing machine on springs, with a sock for a tongue and the plug still on its cable.
#[inline(never)]
pub fn washer() -> Mesh {
    let mut m = Mesh::new();
    let white = shiny(palette::EYE_WHITE);
    let dark = paint(palette::METAL_DARK);
    let chrome = shiny(palette::METAL);
    let blue = shiny(palette::PIPE_WATER);
    m.block(v(0.0, 0.555, 0.0), v(0.78, 0.85, 0.72), 0.07, white);
    m.block(v(0.0, 0.99, 0.02), v(0.83, 0.07, 0.79), 0.03, white);
    // Bent springs instead of feet.
    for (x, z) in [(-0.29, -0.25), (0.29, -0.25), (-0.29, 0.25), (0.29, 0.25)] {
        for i in 0..3 {
            let way = if i % 2 == 0 { 0.05 } else { -0.05 };
            let y = 0.025 + 0.042 * i as f32;
            let (a, b) = (v(x - way, y, z), v(x + way, y + 0.042, z));
            rod(&mut m, a, b, 0.024, chrome);
        }
        slab(&mut m, v(x, 0.013, z), v(0.15, 0.026, 0.15), dark);
    }
    // The panel is a forehead, with eyes that mean it.
    slab(&mut m, v(0.0, 0.862, -0.366), v(0.70, 0.17, 0.03), blue);
    for side in [-1.0f32, 1.0] {
        eye(
            &mut m,
            v(side * 0.135, 0.855, -0.382),
            Vec3::NEG_Z,
            0.082,
            v(-side * 0.24, -0.14, 0.0),
        );
        m.beam(
            v(side * 0.235, 0.955, -0.395),
            v(side * 0.055, 0.905, -0.402),
            (0.045, 0.030),
            0.8,
            0.010,
            dark,
        );
    }
    round(
        &mut m,
        v(-0.30, 0.86, -0.382),
        Vec3::NEG_Z,
        0.026,
        8,
        glow(palette::WINDOW_GLOW),
    );
    slab(&mut m, v(0.295, 0.86, -0.385), v(0.09, 0.10, 0.03), white);
    // The door is the mouth: a rim, dark glass, foam and what hangs out of it.
    let hole = v(0.0, 0.47, -0.355);
    let rim = [
        (0.205, -0.045),
        (0.235, -0.065),
        (0.280, -0.050),
        (0.290, 0.0),
    ];
    bore(&mut m, hole, &rim, 16, chrome);
    let inner = [(0.0, -0.010), (0.205, -0.012), (0.205, -0.045)];
    bore(
        &mut m,
        hole,
        &inner,
        16,
        shiny(palette::WALL_NAVY.shade(0.55)),
    );
    let foam = shiny(palette::CLOUD);
    for i in 0..6 {
        let a = PI + 0.35 + i as f32 * 0.49;
        let r = 0.040 + 0.012 * (i % 2) as f32;
        m.ball(
            hole + v(0.155 * a.cos(), 0.150 * a.sin(), -0.030),
            Vec3::splat(r),
            Quat::IDENTITY,
            4,
            foam,
        );
    }
    let sock = cloth(palette::DOOR_RED);
    m.limb_painted(
        &[
            (hole + v(0.02, -0.08, -0.030), 0.050),
            (hole + v(0.03, -0.14, -0.085), 0.058),
            (hole + v(0.05, -0.22, -0.100), 0.056),
            (hole + v(0.06, -0.28, -0.090), 0.054),
            (hole + v(0.05, -0.33, -0.110), 0.060),
            (hole + v(0.00, -0.35, -0.140), 0.044),
        ],
        8,
        sock,
        &|row| {
            if row == 2 || row == 3 {
                palette::EYE_WHITE
            } else {
                sock.color
            }
        },
    );
    // Washing powder stands on top, and it has been open all the time.
    let start = m.vertices.len();
    slab(
        &mut m,
        v(0.0, 0.14, 0.0),
        v(0.20, 0.28, 0.11),
        paint(palette::HAZARD),
    );
    for z in [-1.0f32, 1.0] {
        let out = Vec3::Z * z;
        round(
            &mut m,
            out * 0.056 + v(0.0, 0.15, 0.0),
            out,
            0.075,
            9,
            paint(palette::PAPER),
        );
        round(&mut m, out * 0.076 + v(0.0, 0.15, 0.0), out, 0.040, 6, blue);
    }
    m.transform_from(
        start,
        Affine3A::from_rotation_translation(Quat::from_rotation_y(0.35), v(0.22, 1.02, 0.12)),
    );
    // Whoever aims it looks at the back.
    slab(&mut m, v(0.0, 0.53, 0.366), v(0.60, 0.60, 0.02), chrome);
    for (x, y) in [(-0.27, 0.26), (0.27, 0.26), (-0.27, 0.80), (0.27, 0.80)] {
        round(&mut m, v(x, y, 0.376), Vec3::Z, 0.018, 6, dark);
    }
    for y in [0.62, 0.68, 0.74] {
        slab(&mut m, v(0.05, y, 0.378), v(0.34, 0.03, 0.01), dark);
    }
    // A sign that says what everybody can see.
    let sign = v(0.10, 0.42, 0.379);
    let corner = |x: f32, y: f32| sign + v(x, y, 0.0);
    let yellow = paint(palette::HAZARD);
    let (a, b, top) = (corner(-0.11, -0.08), corner(0.11, -0.08), corner(0.0, 0.11));
    m.panel([a, b, top, top], yellow);
    slab(
        &mut m,
        sign + v(0.0, 0.015, 0.0),
        v(0.022, 0.075, 0.008),
        dark,
    );
    slab(
        &mut m,
        sign + v(0.0, -0.050, 0.0),
        v(0.022, 0.022, 0.008),
        dark,
    );
    for (x, s) in [(-0.23f32, blue), (-0.14, shiny(palette::DOOR_RED))] {
        let hose = [
            v(x, 0.88, 0.36),
            v(x - 0.02, 0.87, 0.44),
            v(x - 0.03, 0.55, 0.46),
            v(x, 0.26, 0.43),
            v(x + 0.02, 0.20, 0.36),
        ];
        m.limb(&hose.map(|at| (at, 0.024)), 6, s);
    }
    let cable = [
        v(0.25, 0.30, 0.36),
        v(0.31, 0.18, 0.47),
        v(0.24, 0.03, 0.62),
        v(0.32, 0.02, 0.80),
        v(0.27, 0.05, 0.93),
    ];
    m.limb(&cable.map(|at| (at, 0.016)), 5, dark);
    let plug = v(0.26, 0.055, 0.98);
    m.ball(plug, v(0.045, 0.045, 0.065), Quat::IDENTITY, 5, dark);
    for x in [-0.018, 0.018] {
        let from = plug + v(x, 0.0, 0.05);
        rod(&mut m, from, from + Vec3::Z * 0.06, 0.012, chrome);
    }
    m
}

/// A horseshoe as long as a person, on a kitchen table with wheels.
#[inline(never)]
pub fn magnet() -> Mesh {
    const STEPS: usize = 8;
    let mut m = Mesh::new();
    let oak = Surface::wood(palette::WOOD_LIGHT, Grain::X);
    let red = shiny(palette::DOOR_RED);
    let chrome = shiny(palette::METAL.mix(palette::EYE_WHITE, 0.25));
    let dark = paint(palette::METAL_DARK);
    let copper = shiny(palette::PIPE_COPPER);
    m.block(v(0.0, 0.56, 0.15), v(1.14, 0.08, 1.04), 0.025, oak);
    // The cloth with its checks is still on the table.
    let (paper, check) = (palette::PAPER, palette::DOOR_RED);
    let top = 0.606;
    let around = |k: usize, low: bool| {
        // Around the table, 24 places, with folds in the lower edge.
        let side = k / 6 % 4;
        let t = (k % 6) as f32 / 6.0 * 2.0 - 1.0;
        let (x, z) = [(1.0, -t), (-t, -1.0), (-1.0, t), (t, 1.0)][side];
        let wave = if k.is_multiple_of(2) { 1.02 } else { 1.07 };
        let (out, y) = if low {
            (wave, top - 0.20 - 0.03 * (k % 3) as f32)
        } else {
            (1.0, top)
        };
        v(x * 0.585 * out, y, 0.15 + z * 0.535 * out)
    };
    let row = |low: bool| -> Vec<Vec3> { (0..24).map(|k| around(k, low)).collect() };
    let middle: Vec<Vec3> = row(true)
        .iter()
        .zip(row(false))
        .map(|(a, b)| a.lerp(b, 0.5))
        .collect();
    let rows = [row(true), middle, row(false), vec![v(0.0, top, 0.15); 24]];
    let linen = cloth(paper);
    let rows = rows.map(|mut row| {
        row.reverse();
        row
    });
    m.grid(&rows, true, linen, &|row, q| {
        if row < 2 && (row + q) % 2 == 0 {
            check
        } else {
            paper
        }
    });
    for side in [-1.0f32, 1.0] {
        rod(
            &mut m,
            v(side * 0.46, 0.53, 0.56),
            v(side * 0.46, 0.0, 0.58),
            0.075,
            oak,
        );
        rod(
            &mut m,
            v(side * 0.46, 0.53, -0.18),
            v(side * 0.46, 0.22, -0.18),
            0.075,
            oak,
        );
        tyre(&mut m, v(side * 0.55, 0.26, -0.18), 0.26, side);
    }
    rod(
        &mut m,
        v(-0.52, 0.26, -0.18),
        v(0.52, 0.26, -0.18),
        0.04,
        chrome,
    );
    // It lies on its back: the bow is behind, and both ends point ahead.
    let mut bow = vec![(v(0.42, 0.97, -0.34), 0.165)];
    for i in 0..=STEPS {
        let a = PI * i as f32 / STEPS as f32;
        bow.push((v(0.42 * a.cos(), 0.97, 0.22 + 0.42 * a.sin()), 0.17));
    }
    bow.push((v(-0.42, 0.97, -0.34), 0.165));
    m.limb(&bow, 9, red);
    for side in [-1.0f32, 1.0] {
        let x = side * 0.42;
        let at = v(x, 0.97, 0.0);
        let end = [
            (0.0, -0.625),
            (0.135, -0.625),
            (0.172, -0.595),
            (0.172, -0.320),
            (0.150, -0.310),
        ];
        bore(&mut m, at, &end, 10, chrome);
        // Copper wire around both arms, turn by turn.
        let mut coil = Vec::new();
        for i in 0..4 {
            let z = -0.18 + 0.0775 * i as f32;
            coil.extend([(0.178, z), (0.202, z + 0.039)]);
        }
        coil.push((0.178, 0.13));
        bore(&mut m, at, &coil, 10, copper);
        for (z, s) in [(-0.20, 1.0f32), (0.15, 1.0)] {
            let ring = [
                (0.165, z - 0.018 * s),
                (0.212, z - 0.014),
                (0.212, z + 0.014),
                (0.165, z + 0.018 * s),
            ];
            bore(&mut m, at, &ring, 8, dark);
        }
        // Blocks that carry it.
        slab(&mut m, v(x, 0.70, -0.02), v(0.20, 0.20, 0.30), oak);
        // The wire to the battery.
        m.limb(
            &[
                (v(side * 0.30, 0.86, 0.12), 0.014),
                (v(side * 0.20, 0.72, 0.16), 0.014),
                (v(side * 0.10, 0.88, 0.28), 0.014),
                (v(side * 0.10, 0.80, 0.36), 0.014),
            ],
            5,
            if side > 0.0 { red } else { dark },
        );
    }
    // What was in the kitchen drawer sticks to it already.
    let fork = v(0.46, 1.02, -0.637);
    let turned = Quat::from_rotation_z(0.7);
    rod(
        &mut m,
        fork + turned * v(0.0, -0.17, 0.0),
        fork + turned * v(0.0, 0.05, 0.0),
        0.020,
        chrome,
    );
    slab(&mut m, fork, v(0.05, 0.05, 0.012), chrome);
    for x in [-0.022, 0.0, 0.022] {
        let from = fork + turned * v(x, 0.04, 0.0);
        rod(
            &mut m,
            from,
            from + turned * v(0.0, 0.085, 0.0),
            0.010,
            chrome,
        );
    }
    let spoon = v(-0.40, 0.98, -0.640);
    let turned = Quat::from_rotation_z(-0.5);
    rod(
        &mut m,
        spoon + turned * v(0.0, -0.20, 0.0),
        spoon,
        0.018,
        chrome,
    );
    m.ball(
        spoon + turned * v(0.0, 0.05, 0.0),
        v(0.040, 0.060, 0.016),
        turned,
        5,
        chrome,
    );
    let saw = v(-0.62, 1.00, -0.46);
    slab(&mut m, saw, v(0.03, 0.10, 0.10), oak);
    slab(
        &mut m,
        saw + v(0.02, 0.0, 0.17),
        v(0.008, 0.07, 0.26),
        chrome,
    );
    // The car battery, a dial and a big lever for whoever stands behind it.
    m.block(
        v(0.0, 0.705, 0.42),
        v(0.38, 0.19, 0.22),
        0.02,
        shiny(palette::WALL_NAVY),
    );
    for (x, s) in [(-0.10, dark), (0.10, red)] {
        slab(&mut m, v(x, 0.815, 0.40), v(0.05, 0.05, 0.05), s);
    }
    let desk = v(0.0, 0.50, 0.70);
    m.block(desk, v(0.44, 0.24, 0.06), 0.02, chrome);
    dial(&mut m, desk + v(-0.10, 0.0, 0.034), 0.085, -0.8);
    let lever = desk + v(0.11, -0.02, 0.04);
    slab(&mut m, lever, v(0.05, 0.13, 0.03), dark);
    rod(&mut m, lever, lever + v(0.0, 0.13, 0.10), 0.026, dark);
    m.ball(
        lever + v(0.0, 0.15, 0.115),
        Vec3::splat(0.040),
        Quat::IDENTITY,
        5,
        red,
    );
    m.dome(
        v(0.0, 0.80, 0.52),
        v(0.045, 0.060, 0.045),
        Quat::IDENTITY,
        HALF,
        (2, 8),
        glow(palette::WINDOW_GLOW),
    );
    m
}
