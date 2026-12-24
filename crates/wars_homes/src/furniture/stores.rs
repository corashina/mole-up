//! Cellar, workshop, barn and garage.

use glam::Vec3;
use wars_art::house::kit::noise;
use wars_art::palette::{self as p, Rgb};

use super::small::{BOOKS, bottle, jar};
use super::{Item, middle, wall};
use crate::shape::{Shape, cloth, grit, leaves, paint, pole, shiny, v, wood};

pub fn barrel() -> Item {
    let band = shiny(p::METAL_DARK);
    let tone = |i: u32| pole(p::WOOD_LIGHT.shade(0.86 + 0.24 * noise(1, i as i32, 4)));
    let r = |t: f32| 0.27 + 0.09 * (t * std::f32::consts::PI).sin();
    let mut s = Shape::new()
        // Each stave has its own tone.
        .drape(
            (14, 4),
            move |a, b| {
                let (z, x) = (-a * std::f32::consts::TAU).sin_cos();
                v(x * r(b), b * 0.86, z * r(b))
            },
            move |i, _| tone(i),
        )
        .turned(
            Vec3::ZERO,
            &[(0.27, 0.86), (0.24, 0.86), (0.235, 0.81), (0.0, 0.81)],
            14,
            wood(p::WOOD_DARK),
        );
    for y in [0.1, 0.28, 0.6, 0.78] {
        let t = y / 0.86;
        s = s.turned(
            v(0.0, y, 0.0),
            &[
                (r(t - 0.025) + 0.008, -0.022),
                (r(t + 0.025) + 0.008, 0.022),
            ],
            14,
            band,
        );
    }
    // A tap.
    wall(
        ("barrel", 60.0),
        s.rod(
            v(0.0, 0.2, 0.3),
            v(0.0, 0.2, 0.44),
            (0.022, 0.018),
            6,
            wood(p::ROOT),
        )
        .rod(
            v(0.0, 0.2, 0.4),
            v(0.0, 0.28, 0.4),
            (0.012, 0.02),
            6,
            wood(p::ROOT),
        ),
    )
}

/// One box of boards with corner strips.
fn crate_box(k: f32, c: Rgb) -> Shape {
    let mut s = Shape::new().on(
        v(0.0, 0.01, 0.0),
        v(k - 0.05, k - 0.02, k - 0.05),
        wood(p::SOIL_MUD),
    );
    let n = 4;
    let h = k / n as f32;
    for side in 0..4 {
        let mut one = Shape::new();
        for i in 0..n {
            let c = c.shade(0.88 + 0.22 * noise(side, i, 1));
            one = one.raised(
                v(0.0, (i as f32 + 0.5) * h, k * 0.5 - 0.025),
                k - 0.02,
                h - 0.018,
                0.018,
                wood(c),
            );
        }
        for x in [-1.0, 1.0] {
            one = one.raised(
                v(x * (k * 0.5 - 0.045), k * 0.5, k * 0.5 - 0.01),
                0.085,
                k,
                0.018,
                pole(c.shade(1.1)),
            );
        }
        s = s.with(
            &one.0,
            Vec3::ZERO,
            side as f32 * std::f32::consts::FRAC_PI_2,
        );
    }
    for i in 0..n {
        let z = (i as f32 + 0.5 - n as f32 * 0.5) * h;
        s = s.soft(
            v(0.0, k - 0.02, z),
            v(k, 0.025, h - 0.015),
            0.008,
            wood(c.shade(0.9 + 0.2 * noise(9, i, 2))),
        );
    }
    s
}

/// Boxes that were never unpacked.
pub fn crates() -> Item {
    let c = p::WOOD_LIGHT;
    let mut s = Shape::new()
        .with(&crate_box(0.6, c).0, v(-0.3, 0.0, 0.0), 0.04)
        .with(&crate_box(0.52, c.shade(1.1)).0, v(0.36, 0.0, 0.02), -0.1);
    // A cardboard box with an open lid and a teddy's ear, and a parcel.
    let card = p::ROOT;
    let mut open = Shape::new()
        .on(Vec3::ZERO, v(0.46, 0.3, 0.36), paint(card))
        .face(v(0.0, 0.15, 0.182), 0.07, 0.3, shiny(p::HAY))
        .panel(
            [
                v(-0.21, 0.303, 0.16),
                v(0.21, 0.303, 0.16),
                v(0.21, 0.303, -0.16),
                v(-0.21, 0.303, -0.16),
            ],
            paint(p::SOIL_MUD),
        );
    for (yaw, d, w) in [
        (0.0, 0.18, 0.46),
        (std::f32::consts::PI, 0.18, 0.46),
        (1.571, 0.23, 0.36),
        (-1.571, 0.23, 0.36),
    ] {
        let flap = Shape::new().sheet(
            [
                v(-w * 0.5, 0.3, d),
                v(w * 0.5, 0.3, d),
                v(w * 0.5, 0.27, d + 0.14),
                v(-w * 0.5, 0.27, d + 0.14),
            ],
            paint(card.shade(1.12)),
        );
        open = open.with(&flap.0, Vec3::ZERO, yaw);
    }
    let fur = cloth(p::WALL_HONEY);
    open = open
        .ball(v(0.05, 0.36, 0.0), 0.085, fur)
        .ball(v(-0.01, 0.43, 0.0), 0.032, fur)
        .ball(v(0.11, 0.43, 0.0), 0.032, fur)
        .ball(v(0.05, 0.34, 0.075), 0.034, cloth(p::ROOT))
        .ball(v(0.02, 0.375, 0.07), 0.012, paint(p::INK))
        .ball(v(0.08, 0.375, 0.07), 0.012, paint(p::INK));
    s = s.with(&open.0, v(-0.24, 0.605, 0.0), 0.18);
    let parcel = Shape::new()
        .on(Vec3::ZERO, v(0.32, 0.2, 0.26), paint(p::WALL_TEAL))
        .on(Vec3::ZERO, v(0.05, 0.205, 0.265), shiny(p::DOOR_RED))
        .on(Vec3::ZERO, v(0.325, 0.205, 0.05), shiny(p::DOOR_RED))
        .blob(
            v(-0.04, 0.225, 0.0),
            v(0.05, 0.025, 0.03),
            shiny(p::DOOR_RED),
        )
        .blob(
            v(0.04, 0.225, 0.0),
            v(0.05, 0.025, 0.03),
            shiny(p::DOOR_RED),
        );
    wall(
        ("crates", 45.0),
        s.with(&parcel.0, v(0.38, 0.525, 0.0), -0.3),
    )
}

pub fn sacks(c: Rgb) -> Item {
    let sack = |s: Shape, x: f32, z: f32, k: f32, turn: f32| {
        let one = Shape::new()
            .turned(
                Vec3::ZERO,
                &[
                    (0.2, 0.0),
                    (0.28, 0.06),
                    (0.3, 0.2),
                    (0.26, 0.42),
                    (0.12, 0.56),
                    (0.065, 0.6),
                ],
                12,
                cloth(c),
            )
            // Folds, and a belly that hangs to one side.
            .bend(|q| {
                let a = q.z.atan2(q.x);
                let k = 1.0 + 0.05 * (a * 5.0).sin() * (q.y * 3.0).min(1.0);
                v(q.x * k + 0.05 * q.y, q.y, q.z * k)
            })
            .turned(
                v(0.03, 0.58, 0.0),
                &[(0.078, 0.0), (0.078, 0.035)],
                9,
                cloth(p::DOOR_RED),
            )
            .turned(
                v(0.03, 0.6, 0.0),
                &[(0.06, 0.0), (0.14, 0.1), (0.11, 0.1), (0.03, 0.03)],
                9,
                cloth(c.shade(1.1)),
            )
            .face(v(0.02, 0.26, 0.312), 0.2, 0.16, paint(p::PAPER))
            .blob(v(0.02, 0.26, 0.314), v(0.05, 0.05, 0.004), paint(p::GRASS))
            .scale(k);
        s.with(&one.0, v(x, 0.0, z), turn)
    };
    let s = sack(Shape::new(), -0.3, -0.06, 1.0, 0.2);
    wall(
        ("sacks", 50.0),
        sack(sack(s, 0.32, -0.08, 1.12, -0.25), 0.04, 0.3, 0.8, 0.05),
    )
}

/// Workbench with a vice, tools on a board and paint pots.
pub fn workbench(w: f32) -> Item {
    let steel = shiny(p::METAL);
    let dark = wood(p::WOOD_DARK);
    let mut s = Shape::new()
        .legs(w * 0.45, 0.23, 0.82, 0.1, pole(p::WOOD_DARK))
        .on(v(0.0, 0.7, 0.0), v(w * 0.94, 0.11, 0.52), dark)
        .slab(v(0.0, 0.28, 0.0), v(w * 0.92, 0.04, 0.48), dark);
    for i in 0..3 {
        let c = p::WOOD_LIGHT.shade(0.94 + 0.08 * i as f32);
        s = s.soft(
            v(0.0, 0.81, (i as f32 - 1.0) * 0.215),
            v(w, 0.08, 0.21),
            0.012,
            wood(c),
        );
    }
    s = s
        .raised(
            v(-w * 0.25, 0.755, 0.26),
            0.34,
            0.09,
            0.012,
            wood(p::WOOD_LIGHT),
        )
        .ball(v(-w * 0.25, 0.755, 0.285), 0.02, steel)
        .slab(v(0.0, 1.45, -0.28), v(w * 0.96, 0.8, 0.025), wood(p::ROOT));
    for (x, y, bw, bh) in [
        (0.0, 1.84, 1.0, 0.045),
        (0.0, 1.06, 1.0, 0.045),
        (-0.48, 1.45, 0.0, 0.8),
        (0.48, 1.45, 0.0, 0.8),
    ] {
        s = s.slab(v(x * w, y, -0.265), v((bw * w).max(0.045), bh, 0.035), dark);
    }
    // The vice.
    let at = v(w * 0.34, 0.89, 0.16);
    let red = shiny(p::DOOR_RED);
    s = s
        .soft(at, v(0.16, 0.07, 0.16), 0.02, red)
        .soft(at + v(0.0, 0.06, -0.05), v(0.2, 0.11, 0.06), 0.015, red)
        .soft(at + v(0.0, 0.06, 0.09), v(0.2, 0.11, 0.05), 0.015, red)
        .rod(
            at + v(0.0, 0.08, 0.0),
            at + v(0.0, 0.08, 0.22),
            (0.018, 0.018),
            6,
            steel,
        )
        .rod(
            at + v(-0.09, 0.08, 0.2),
            at + v(0.09, 0.08, 0.2),
            (0.01, 0.01),
            5,
            steel,
        );
    // Saw, hammer, spanner and a screwdriver on the board.
    let y = 1.5;
    let z = -0.25;
    s = s
        .panel(
            [
                v(-0.44 * w, y + 0.05, z),
                v(-0.44 * w + 0.46, y + 0.1, z),
                v(-0.44 * w + 0.46, y + 0.17, z),
                v(-0.44 * w, y + 0.24, z),
            ],
            steel,
        )
        .border(
            v(-0.44 * w + 0.0, y + 0.14, z),
            (0.08, 0.1),
            0.035,
            wood(p::WOOD_LIGHT),
        )
        .rod(
            v(0.02 * w, y - 0.18, z + 0.02),
            v(0.02 * w, y + 0.16, z + 0.02),
            (0.02, 0.014),
            6,
            pole(p::WOOD_LIGHT),
        )
        .soft(
            v(0.02 * w, y + 0.14, z + 0.02),
            v(0.2, 0.07, 0.06),
            0.015,
            shiny(p::METAL_DARK),
        )
        .rod(
            v(0.17 * w, y - 0.14, z + 0.01),
            v(0.17 * w, y + 0.12, z + 0.01),
            (0.016, 0.016),
            5,
            steel,
        );
    for up in [-0.16, 0.14] {
        s = s.border(v(0.17 * w, y + up, z), (0.03, 0.03), 0.026, steel);
    }
    for (i, x) in [0.27, 0.33, 0.39].into_iter().enumerate() {
        let c = [p::DOOR_RED, p::WALL_BUTTER, p::WALL_TEAL][i];
        s = s
            .rod(
                v(x * w, y + 0.02, z + 0.02),
                v(x * w, y + 0.14, z + 0.02),
                (0.018, 0.022),
                6,
                shiny(c),
            )
            .rod(
                v(x * w, y - 0.12 - 0.03 * i as f32, z + 0.02),
                v(x * w, y + 0.02, z + 0.02),
                (0.006, 0.006),
                4,
                steel,
            );
    }
    for (i, x) in [-0.38, -0.2, 0.04].into_iter().enumerate() {
        // Paint pots with a drip.
        let at = v(x * w, 0.89, -0.1 + 0.08 * (i % 2) as f32);
        s = s
            .turned(
                at,
                &[
                    (0.075, 0.0),
                    (0.075, 0.15),
                    (0.08, 0.155),
                    (0.068, 0.155),
                    (0.066, 0.135),
                ],
                10,
                steel,
            )
            .disc(at + Vec3::Y * 0.138, 0.068, 10, shiny(BOOKS[i]))
            .soft(
                at + v(0.01, 0.05, 0.078),
                v(0.03, 0.1, 0.012),
                0.005,
                shiny(BOOKS[i]),
            );
    }
    s = s
        .rod(
            v(0.06 * w, 1.0, -0.02),
            v(0.09 * w + 0.1, 1.16, 0.0),
            (0.014, 0.01),
            5,
            wood(p::WOOD_LIGHT),
        )
        .soft(
            v(-0.02 * w, 0.89, 0.18),
            v(0.3, 0.02, 0.09),
            0.006,
            wood(p::HAY),
        );
    for (i, x) in [-0.34, -0.06, 0.26].into_iter().enumerate() {
        let at = v(x * w, 0.3, 0.0);
        s = match i {
            0 => s.soft(at, v(0.42, 0.2, 0.24), 0.02, red).rod(
                at + v(-0.12, 0.24, 0.0),
                at + v(0.12, 0.24, 0.0),
                (0.015, 0.015),
                5,
                steel,
            ),
            1 => s.turned(
                at,
                &[(0.1, 0.0), (0.14, 0.2), (0.12, 0.2), (0.08, 0.02)],
                10,
                grit(p::PIPE_COPPER),
            ),
            _ => bottle(
                jar(s, at + v(-0.1, 0.0, 0.0), 0.2, p::WALL_SKY),
                at + v(0.1, 0.0, 0.0),
                0.28,
                p::HEDGE,
            ),
        };
    }
    wall(("workbench", 90.0), s)
}

pub fn mower() -> Item {
    let red = shiny(p::DOOR_RED);
    let steel = shiny(p::METAL);
    let mut s = Shape::new()
        .soft(v(0.0, 0.12, 0.0), v(0.52, 0.17, 0.66), 0.07, red)
        .soft(
            v(0.0, 0.28, 0.04),
            v(0.32, 0.1, 0.36),
            0.04,
            shiny(p::METAL_DARK),
        )
        .turned(
            v(0.0, 0.37, 0.04),
            &[(0.13, 0.0), (0.13, 0.08), (0.09, 0.1), (0.0, 0.11)],
            12,
            red,
        )
        .rod(
            v(0.18, 0.3, 0.12),
            v(0.26, 0.3, 0.12),
            (0.035, 0.03),
            7,
            steel,
        )
        .soft(
            v(0.0, 0.16, -0.5),
            v(0.42, 0.3, 0.32),
            0.07,
            leaves(p::HEDGE),
        )
        .rod(
            v(0.05, 0.42, 0.08),
            v(0.12, 0.5, -0.1),
            (0.01, 0.01),
            4,
            paint(p::INK),
        );
    for x in [-0.21, 0.21] {
        s = s.pipe(
            &[
                (v(x, 0.24, -0.26), 0.017),
                (v(x, 0.7, -0.62), 0.017),
                (v(x, 0.98, -0.78), 0.017),
                (v(x * 0.8, 1.02, -0.84), 0.022),
            ],
            6,
            steel,
        );
    }
    s = s.rod(
        v(-0.19, 1.02, -0.84),
        v(0.19, 1.02, -0.84),
        (0.024, 0.024),
        7,
        paint(p::CABLE_BLACK),
    );
    for (x, z) in [(-0.3, 0.22), (0.3, 0.22), (-0.3, -0.22), (0.3, -0.22)] {
        s = s.with(
            &wheel(0.13, 0.08, p::METAL).0,
            v(x, 0.13, z),
            std::f32::consts::FRAC_PI_2,
        );
    }
    middle(("lawnmower", 30.0), s)
}

/// Upright wheel that rolls along X.
pub fn wheel(r: f32, w: f32, hub: Rgb) -> Shape {
    Shape::new()
        .turned(
            v(0.0, -w * 0.5, 0.0),
            &[
                (r * 0.55, 0.0),
                (r * 0.88, 0.0),
                (r, w * 0.22),
                (r, w * 0.78),
                (r * 0.88, w),
                (r * 0.55, w),
            ],
            14,
            paint(p::CABLE_BLACK),
        )
        .turned(
            v(0.0, -w * 0.5, 0.0),
            &[
                (0.0, -w * 0.05),
                (r * 0.2, -w * 0.05),
                (r * 0.24, w * 0.08),
                (r * 0.56, w * 0.04),
            ],
            10,
            shiny(hub),
        )
        .turned(
            v(0.0, -w * 0.5, 0.0),
            &[
                (r * 0.56, w * 0.96),
                (r * 0.24, w * 0.92),
                (r * 0.2, w * 1.05),
                (0.0, w * 1.05),
            ],
            10,
            shiny(hub),
        )
        .tilt(std::f32::consts::FRAC_PI_2, 0.0, 0.0)
}

/// Hay bales, stacked.
pub fn hay() -> Item {
    let fork = pole(p::WOOD_LIGHT);
    let mut s = Shape::new()
        .with(&bale().0, v(-0.62, 0.0, 0.0), 0.05)
        .with(&bale().0, v(0.62, 0.0, 0.02), -0.06)
        .with(&bale().0, v(0.05, 0.62, 0.0), 0.12)
        .rod(
            v(0.86, 0.12, 0.56),
            v(0.78, 1.5, 0.3),
            (0.018, 0.018),
            6,
            fork,
        );
    for x in [-0.07, 0.0, 0.07] {
        s = s.rod(
            v(0.86 + x, -0.0, 0.58),
            v(0.86 + x * 0.6, 0.16, 0.555),
            (0.004, 0.01),
            4,
            shiny(p::METAL),
        );
    }
    wall(("hay bales", 60.0), s)
}

pub fn bale() -> Shape {
    let twine = cloth(p::DOOR_RED);
    let mut s = Shape::new()
        .soft(Vec3::ZERO, v(1.15, 0.6, 0.66), 0.06, cloth(p::HAY))
        .soft(v(-0.28, 0.0, 0.0), v(0.035, 0.606, 0.672), 0.06, twine)
        .soft(v(0.28, 0.0, 0.0), v(0.035, 0.606, 0.672), 0.06, twine);
    // Stalks that stick out.
    for i in 0..18 {
        let n = |k: i32| noise(11, i, k) - 0.5;
        let (from, out) = match i % 3 {
            0 => (v(n(1) * 1.0, 0.59, n(2) * 0.5), v(n(3), 0.6, n(4))),
            1 => (
                v(n(1) * 1.0, 0.1 + 0.4 * (n(2) + 0.5), 0.32),
                v(n(3), n(4) * 0.5, 0.6),
            ),
            _ => (
                v(0.565 * n(1).signum(), 0.1 + 0.4 * (n(2) + 0.5), n(3) * 0.5),
                v(0.6 * n(1).signum(), n(4), n(3)),
            ),
        };
        s = s.stick(
            from,
            from + out * 0.13,
            0.012,
            0.4,
            cloth(p::HAY.shade(1.12)),
        );
    }
    s
}

/// A little car for the garage.
pub fn car(c: Rgb) -> Item {
    let body = shiny(c);
    let chrome = shiny(p::METAL);
    let glass = shiny(p::WINDOW_GLASS);
    // Sections from the back to the front: z, half width, height of the belt.
    let line = [
        (-1.42, 0.5, 0.56),
        (-1.3, 0.62, 0.68),
        (-0.9, 0.69, 0.76),
        (0.0, 0.71, 0.78),
        (0.55, 0.69, 0.76),
        (1.1, 0.64, 0.68),
        (1.36, 0.56, 0.58),
        (1.45, 0.46, 0.46),
    ];
    let hull = move |t: f32| {
        let t = t * (line.len() - 1) as f32;
        let i = (t as usize).min(line.len() - 2);
        let k = t - i as f32;
        let mix = |a: f32, b: f32| a + (b - a) * k;
        let (a, b) = (line[i], line[i + 1]);
        (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
    };
    let mut s = Shape::new()
        .drape(
            (12, 14),
            move |a, b| {
                let (z, w, h) = hull(1.0 - b);
                // Half a round-cornered box, from the left sill over the top to the right one.
                let (y, x) = ((1.0 - a) * std::f32::consts::PI).sin_cos();
                let round = |q: f32, k: f32| q.signum() * q.abs().powf(k);
                v(round(x, 0.45) * w, 0.26 + (h - 0.26) * round(y, 0.6), z)
            },
            move |_, _| body,
        )
        .on(v(0.0, 0.2, 0.0), v(1.3, 0.12, 2.7), paint(p::CABLE_BLACK));
    // The cabin.
    let cabin = [
        v(0.58, 0.72, 0.62),
        v(0.45, 1.24, 0.22),
        v(0.45, 1.24, -0.72),
        v(0.58, 0.72, -1.12),
    ];
    let flip = |q: Vec3| v(-q.x, q.y, q.z);
    let [f0, f1, b1, b0] = cabin;
    s = s
        .panel([flip(f0), f0, f1, flip(f1)], glass)
        .panel([b0, flip(b0), flip(b1), b1], glass)
        .panel([f0, b0, b1, f1], glass)
        .panel([flip(b0), flip(f0), flip(f1), flip(b1)], glass)
        .with(
            &Shape::new()
                .soft(Vec3::ZERO, v(0.98, 0.07, 1.04), 0.05, body)
                .0,
            v(0.0, 1.22, -0.25),
            0.0,
        );
    for x in [-1.0f32, 1.0] {
        let q = |p: Vec3| v(p.x * x * 1.01, p.y, p.z);
        let mid = |t: f32| q(v(0.58, 0.72, t)).lerp(q(v(0.45, 1.24, t)), 1.0);
        s = s
            .rod(q(f0), q(f1), (0.035, 0.03), 6, body)
            .rod(q(b0), q(b1), (0.045, 0.035), 6, body)
            .rod(q(v(0.58, 0.72, -0.22)), mid(-0.22), (0.03, 0.028), 6, body)
            .slab(v(x * 0.715, 0.64, 0.0), v(0.012, 0.03, 1.5), chrome)
            .soft(v(x * 0.72, 0.68, -0.12), v(0.02, 0.03, 0.12), 0.008, chrome)
            .rod(
                v(x * 0.62, 0.78, 0.42),
                v(x * 0.76, 0.86, 0.42),
                (0.012, 0.012),
                4,
                chrome,
            )
            .ball(v(x * 0.79, 0.87, 0.42), 0.055, chrome);
        // Lights, front and back.
        let lens = Shape::new()
            .turned(
                Vec3::ZERO,
                &[(0.14, -0.05), (0.13, 0.03), (0.105, 0.035)],
                12,
                chrome,
            )
            .turned(
                Vec3::ZERO,
                &[(0.108, 0.03), (0.0, 0.06)],
                12,
                shiny(p::EYE_WHITE),
            )
            .tilt(std::f32::consts::FRAC_PI_2, 0.0, 0.0);
        s = s.with(&lens.0, v(x * 0.43, 0.56, 1.36), 0.0).blob(
            v(x * 0.48, 0.5, -1.38),
            v(0.05, 0.07, 0.05),
            shiny(p::DOOR_RED),
        );
        for z in [-0.88, 0.88] {
            s = s
                .with(
                    &wheel(0.29, 0.2, p::METAL).0,
                    v(x * 0.64, 0.29, z),
                    std::f32::consts::FRAC_PI_2,
                )
                .drape(
                    (6, 1),
                    move |a, b| {
                        let (y, q) = (a * std::f32::consts::PI).sin_cos();
                        let b = if x > 0.0 { b } else { 1.0 - b };
                        v(0.56 * x + x * 0.24 * b, 0.29 + 0.36 * y, z + q * 0.38)
                    },
                    move |_, _| shiny(c.shade(0.9)),
                );
        }
    }
    s = s
        .rod(
            v(-0.6, 0.32, 1.4),
            v(0.62, 0.32, 1.4),
            (0.05, 0.05),
            7,
            chrome,
        )
        .rod(
            v(-0.62, 0.32, -1.38),
            v(0.62, 0.32, -1.38),
            (0.05, 0.05),
            7,
            chrome,
        )
        .raised(v(0.0, 0.46, 1.42), 0.42, 0.13, 0.03, chrome)
        .face(v(0.0, 0.33, 1.455), 0.34, 0.09, paint(p::PAPER));
    middle(("car", 250.0), s)
}
