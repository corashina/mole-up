//! What makes a room feel like home: shelves, lamps, pictures, plants and curiosities.

use glam::Vec3;
use wars_art::house::kit::noise;
use wars_art::palette::{self as p, Rgb};

use super::small::{alarm, books, candle, flowers, jar, knob, photo, round_legs};
use super::{Item, ceiling, wall};
use crate::shape::{Shape, cloth, glow, grit, leaves, paint, pole, shiny, v, wood};

/// Shelves with books, or jars for a cellar.
pub fn shelf(w: f32, jars: bool) -> Item {
    let c = if jars {
        p::WOOD_LIGHT.shade(0.85)
    } else {
        p::WOOD_DARK
    };
    let dark = wood(c);
    let mut s = Shape::new()
        .slab(v(0.0, 1.0, -0.155), v(w, 1.8, 0.012), wood(c.shade(0.62)))
        .on(v(0.0, 0.0, 0.0), v(w + 0.04, 0.1, 0.34), wood(c.shade(0.8)))
        .tub(
            v(0.0, 1.88, 0.0),
            v(w + 0.06, 0.08, 0.36),
            1.05,
            wood(c.shade(1.1)),
        );
    for x in [-w * 0.5, w * 0.5] {
        s = s.slab(v(x, 0.95, 0.0), v(0.055, 1.9, 0.32), pole(c));
    }
    for row in 0..4 {
        let y = 0.1 + row as f32 * 0.45;
        let up = y + 0.035;
        s = s.slab(v(0.0, y + 0.012, 0.0), v(w, 0.04, 0.3), dark);
        let (x0, x1) = (-w * 0.5 + 0.05, w * 0.5 - 0.05);
        if jars {
            let n = ((x1 - x0) / 0.19) as i32;
            for i in 0..n {
                let pick = (noise(4, i, row) * 6.99) as usize;
                let x = x0 + (i as f32 + 0.5) * (x1 - x0) / n as f32;
                s = match pick {
                    0 => s.turned(
                        v(x, up, 0.0),
                        &[(0.075, 0.0), (0.085, 0.1), (0.08, 0.12), (0.0, 0.11)],
                        8,
                        grit(p::PIPE_COPPER),
                    ),
                    1 => super::small::bottle(s, v(x, up, 0.0), 0.32, p::HEDGE),
                    _ => jar(
                        s,
                        v(x, up, 0.02),
                        0.2 + 0.05 * noise(6, i, row),
                        super::small::BOOKS[pick],
                    ),
                };
            }
        } else {
            // Each shelf keeps a gap for something else than books.
            let gap = if w > 0.9 { 0.3 } else { 0.0 };
            let split = x0 + (x1 - x0 - gap) * (0.25 + 0.5 * noise(3, row, 1));
            s = books(s, (x0, split), up, 0.0, row + 1);
            s = books(s, (split + gap, x1), up, 0.0, row + 11);
            let at = v(split + gap * 0.5, up, 0.03);
            if gap > 0.0 {
                s = match row {
                    0 => s.soft(at - Vec3::Z * 0.03, v(0.24, 0.2, 0.24), 0.02, grit(p::ROOT)),
                    1 => globe(s, at),
                    2 => photo(s, at, p::WALL_SKY),
                    _ => flowers(s, at, p::WALL_TEAL, p::WALL_BUTTER),
                };
            }
        }
    }
    wall(("shelf", 50.0), s)
}

fn globe(s: Shape, at: Vec3) -> Shape {
    let ball = at + Vec3::Y * 0.18;
    s.turned(
        at,
        &[(0.07, 0.0), (0.02, 0.03), (0.012, 0.08)],
        8,
        wood(p::WOOD_LIGHT),
    )
    .turned(
        ball,
        &[
            (0.0, -0.1),
            (0.07, -0.07),
            (0.1, 0.0),
            (0.07, 0.07),
            (0.0, 0.1),
        ],
        10,
        shiny(p::PIPE_WATER),
    )
    .blob(
        ball + v(0.03, 0.03, 0.055),
        v(0.05, 0.045, 0.045),
        paint(p::GRASS),
    )
    .blob(
        ball + v(-0.055, -0.03, 0.05),
        v(0.03, 0.035, 0.035),
        paint(p::HAY),
    )
}

/// A chunky television with aerials on a cabinet.
pub fn television() -> Item {
    let case = p::WOOD_LIGHT;
    let mut s = round_legs(Shape::new(), (0.46, 0.16), 0.14, 0.035, p::WOOD_DARK)
        .on(
            v(0.0, 0.12, 0.0),
            v(1.12, 0.32, 0.44),
            wood(p::WOOD_DARK.shade(1.12)),
        )
        .soft(
            v(0.0, 0.44, 0.0),
            v(1.18, 0.035, 0.48),
            0.014,
            wood(p::WOOD_DARK),
        );
    for x in [-0.28, 0.28] {
        s = s
            .raised(
                v(x, 0.28, 0.22),
                0.5,
                0.24,
                0.016,
                wood(p::WOOD_DARK.shade(1.4)),
            )
            .then(|s| knob(s, v(x, 0.28, 0.245), 0.02));
    }
    s = s
        .soft(v(0.0, 0.475, 0.0), v(0.96, 0.66, 0.4), 0.06, wood(case))
        .raised(v(-0.12, 0.8, 0.2), 0.66, 0.54, 0.03, paint(p::INK));
    // The bulging screen shows a sunny hill with a house.
    let (w, h) = (0.56, 0.42);
    let sky = [p::WINDOW_GLASS, p::SKY_TOP.mix(p::WINDOW_GLASS, 0.5)];
    s = s.drape(
        (6, 5),
        move |a, b| {
            let (x, y) = (a * 2.0 - 1.0, b * 2.0 - 1.0);
            v(
                -0.12 + x * w * 0.5 * (1.0 - 0.05 * y * y),
                0.8 + y * h * 0.5 * (1.0 - 0.05 * x * x),
                0.232 + 0.035 * (1.0 - x * x) * (1.0 - y * y),
            )
        },
        move |i, j| {
            glow(match (i, j) {
                (_, 0) => p::GRASS,
                (0..=2, 1) => p::GRASS_TIP,
                (3, 1 | 2) => p::DOOR_RED,
                (1, 3) => p::MONEY,
                _ => sky[usize::from(j > 3)],
            })
        },
    );
    for (i, y) in [0.96, 0.84].into_iter().enumerate() {
        let one = Shape::new()
            .turned(
                Vec3::ZERO,
                &[(0.045, 0.0), (0.04, 0.035), (0.0, 0.037)],
                10,
                shiny(p::METAL),
            )
            .slab(v(0.0, 0.04, 0.0), v(0.012, 0.012, 0.06), paint(p::INK))
            .tilt(std::f32::consts::FRAC_PI_2, 0.6 * i as f32, 0.0);
        s = s.with(&one.0, v(0.34, y, 0.2), 0.0);
    }
    for i in 0..4 {
        s = s.slab(
            v(0.34, 0.6 + 0.035 * i as f32, 0.203),
            v(0.14, 0.014, 0.01),
            paint(p::INK),
        );
    }
    for x in [-0.28, 0.28] {
        s = s
            .rod(
                v(0.0, 1.13, -0.05),
                v(x, 1.56, -0.08),
                (0.008, 0.005),
                4,
                shiny(p::METAL),
            )
            .ball(v(x, 1.565, -0.08), 0.018, shiny(p::DOOR_RED));
    }
    s = s.turned(
        v(0.0, 1.13, -0.05),
        &[(0.07, 0.0), (0.04, 0.04), (0.0, 0.05)],
        8,
        paint(p::INK),
    );
    wall(("television", 30.0), s)
}

pub fn lamp(shade: Rgb) -> Item {
    let brass = shiny(p::MONEY.shade(0.9));
    let lit = shade.mix(p::WINDOW_GLOW, 0.55);
    let mut s = Shape::new()
        .turned(
            Vec3::ZERO,
            &[
                (0.17, 0.0),
                (0.17, 0.025),
                (0.06, 0.05),
                (0.022, 0.09),
                (0.018, 0.7),
                (0.03, 0.74),
                (0.016, 0.78),
                (0.014, 1.34),
            ],
            10,
            brass,
        )
        .turned(
            v(0.0, 1.24, 0.0),
            &[(0.25, 0.0), (0.15, 0.3)],
            14,
            glow(lit),
        )
        .turned(
            v(0.0, 1.24, 0.0),
            &[(0.15, 0.3), (0.0, 0.305)],
            14,
            glow(lit.shade(1.15)),
        )
        .turned(
            v(0.0, 1.24, 0.0),
            &[(0.254, -0.012), (0.252, 0.022)],
            14,
            cloth(shade),
        )
        .turned(
            v(0.0, 1.24, 0.0),
            &[(0.156, 0.28), (0.15, 0.31)],
            14,
            cloth(shade),
        )
        .rod(
            v(0.07, 1.26, 0.07),
            v(0.07, 1.08, 0.07),
            (0.004, 0.004),
            3,
            brass,
        )
        .ball(v(0.07, 1.07, 0.07), 0.016, brass);
    // Tassels under the shade.
    for i in 0..10 {
        let (z, x) = (i as f32 * std::f32::consts::TAU / 10.0).sin_cos();
        s = s.stick(
            v(x * 0.25, 1.235, z * 0.25),
            v(x * 0.25, 1.19, z * 0.25),
            0.014,
            0.6,
            cloth(shade),
        );
    }
    wall(("lamp", 7.0), s)
}

/// Pot plant with bent leaves.
pub fn plant(h: f32) -> Item {
    let mut s = Shape::new()
        .turned(
            Vec3::ZERO,
            &[
                (0.13, 0.0),
                (0.2, 0.26),
                (0.225, 0.27),
                (0.225, 0.34),
                (0.19, 0.34),
                (0.18, 0.3),
            ],
            12,
            grit(p::PIPE_COPPER),
        )
        .turned(
            v(0.0, 0.0, 0.0),
            &[(0.183, 0.17), (0.2, 0.235)],
            12,
            paint(p::TRIM_CREAM),
        )
        .disc(v(0.0, 0.3, 0.0), 0.185, 10, grit(p::SOIL_MUD))
        .turned(
            Vec3::ZERO,
            &[(0.19, 0.0), (0.21, 0.03), (0.0, 0.02)],
            12,
            grit(p::PIPE_COPPER.shade(0.85)),
        );
    let greens = [
        p::HEDGE.mix(p::GRASS, 0.3),
        p::GRASS,
        p::HEDGE.mix(p::GRASS, 0.65),
    ];
    for i in 0..11 {
        let turn = i as f32 * 2.4;
        let out = v(turn.cos(), 0.0, turn.sin());
        let side = v(-turn.sin(), 0.0, turn.cos());
        let n = noise(3, i, 1);
        let up = h * (0.5 + 0.5 * n);
        let far = 0.24 + 0.26 * (1.0 - n);
        let wide = 0.07 + 0.03 * noise(5, i, 2);
        let tone = leaves(greens[i as usize % 3]);
        let leaf = move |flip: f32| {
            move |a: f32, b: f32| {
                // From the soil up and over, widest in the middle, with a crease.
                let reach = far * b * b.sqrt();
                let rise = 0.3 + up * (b * 1.85).sin() / 1.0;
                let w = wide * (b * std::f32::consts::PI * 0.93 + 0.12).sin();
                let a = (a - 0.5) * 2.0 * flip;
                out * (0.03 + reach) + Vec3::Y * (rise + 0.35 * w * a.abs()) + side * w * a
            }
        };
        s = s
            .drape((2, 4), leaf(1.0), |_, _| tone)
            .drape((2, 4), leaf(-1.0), |_, _| tone);
    }
    wall(("potted plant", 10.0), s)
}

pub fn piano() -> Item {
    let black = shiny(p::CABLE_BLACK);
    let mut s = Shape::new()
        .on(v(0.0, 0.0, -0.05), v(1.48, 0.62, 0.42), black)
        .on(v(0.0, 0.6, -0.08), v(1.5, 0.6, 0.36), black)
        .soft(v(0.0, 1.2, -0.08), v(1.56, 0.045, 0.42), 0.018, black)
        .soft(v(0.0, 0.62, 0.24), v(1.5, 0.08, 0.42), 0.02, black)
        .raised(v(-0.44, 0.97, 0.1), 0.42, 0.34, 0.014, shiny(p::BOOT))
        .raised(v(0.44, 0.97, 0.1), 0.42, 0.34, 0.014, shiny(p::BOOT))
        .raised(v(0.0, 0.32, 0.16), 1.2, 0.44, 0.014, shiny(p::BOOT));
    for x in [-0.7, 0.7] {
        s = s
            .turned(
                v(x, 0.0, 0.38),
                &[
                    (0.05, 0.0),
                    (0.03, 0.08),
                    (0.05, 0.3),
                    (0.035, 0.5),
                    (0.055, 0.62),
                ],
                8,
                black,
            )
            .soft(v(x, 0.7, 0.24), v(0.1, 0.09, 0.4), 0.02, black);
    }
    // Keys: seven white ones to each octave, black ones in groups of two and three.
    let one = 1.28 / 28.0;
    for i in 0..28 {
        let x = -0.64 + (i as f32 + 0.5) * one;
        s = s.brick(
            v(x, 0.7, 0.32),
            v(one * 0.88, 0.028, 0.2),
            shiny(p::EYE_WHITE),
        );
        if !matches!(i % 7, 2 | 6) {
            s = s.brick(
                v(x + one * 0.5, 0.725, 0.285),
                v(one * 0.5, 0.025, 0.12),
                black,
            );
        }
    }
    // Notes on the stand.
    let page = Shape::new()
        .slab(v(-0.11, 0.0, 0.0), v(0.21, 0.28, 0.004), paint(p::PAPER))
        .slab(v(0.11, 0.0, 0.0), v(0.21, 0.28, 0.004), paint(p::PAPER))
        .then(|mut s| {
            for i in 0..5 {
                for x in [-0.11, 0.11] {
                    s = s.face(
                        v(x, 0.09 - 0.045 * i as f32, 0.004),
                        0.16,
                        0.007,
                        paint(p::INK),
                    );
                }
            }
            s
        })
        .tilt(-0.2, 0.0, 0.0);
    s = s.with(&page.0, v(0.0, 0.95, 0.16), 0.0).slab(
        v(0.0, 0.805, 0.15),
        v(0.5, 0.02, 0.06),
        black,
    );
    for x in [-0.09, 0.0, 0.09] {
        s = s.soft(
            v(x, 0.05, 0.22),
            v(0.035, 0.016, 0.12),
            0.007,
            shiny(p::MONEY),
        );
    }
    s = candle(s, v(-0.58, 1.245, -0.05), 0.16);
    s = photo(s, v(0.5, 1.245, -0.05), p::WALL_CORAL);
    s = super::seats::stool(s, v(0.0, 0.0, 0.86), p::DOOR_RED);
    wall(("piano", 220.0), s)
}

/// Grandfather clock.
pub fn clock() -> Item {
    let c = p::WOOD_DARK;
    let dark = wood(c);
    let light = wood(c.shade(1.25));
    let gold = shiny(p::MONEY);
    let dial = Shape::new()
        .turned(
            Vec3::ZERO,
            &[
                (0.18, 0.0),
                (0.175, 0.02),
                (0.16, 0.02),
                (0.155, 0.008),
                (0.0, 0.008),
            ],
            18,
            gold,
        )
        .turned(
            Vec3::ZERO,
            &[(0.156, 0.01), (0.0, 0.011)],
            18,
            paint(p::PAPER),
        )
        .then(|mut s| {
            for i in 0..12 {
                let (y, x) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                let long = if i % 3 == 0 { 0.03 } else { 0.014 };
                let r = 0.137;
                s = s.stick(
                    v(x * r, 0.014, y * r),
                    v(x * (r - long), 0.014, y * (r - long)),
                    0.011,
                    1.0,
                    paint(p::INK),
                );
            }
            s
        })
        .stick(
            v(0.0, 0.018, 0.0),
            v(0.055, 0.018, -0.05),
            0.014,
            0.6,
            paint(p::INK),
        )
        .stick(
            v(0.0, 0.021, 0.0),
            v(-0.045, 0.021, -0.1),
            0.01,
            0.6,
            paint(p::INK),
        )
        .tilt(std::f32::consts::FRAC_PI_2, 0.0, 0.0);
    let s = Shape::new()
        .on(Vec3::ZERO, v(0.56, 0.09, 0.4), wood(c.shade(0.8)))
        .on(v(0.0, 0.08, 0.0), v(0.5, 0.36, 0.36), dark)
        .raised(v(0.0, 0.26, 0.18), 0.4, 0.27, 0.018, light)
        .tub(
            v(0.0, 0.43, 0.0),
            v(0.52, 0.07, 0.38),
            0.8,
            wood(c.shade(1.1)),
        )
        .on(v(0.0, 0.48, 0.0), v(0.38, 0.92, 0.29), dark)
        .tub(
            v(0.0, 1.38, 0.0),
            v(0.4, 0.08, 0.3),
            1.3,
            wood(c.shade(1.1)),
        )
        .on(v(0.0, 1.45, 0.0), v(0.5, 0.48, 0.36), dark)
        .tub(
            v(0.0, 1.92, 0.0),
            v(0.52, 0.1, 0.38),
            1.1,
            wood(c.shade(1.1)),
        )
        .with(&dial.0, v(0.0, 1.69, 0.18), 0.0)
        // A window with the pendulum behind it.
        .border(v(0.0, 0.92, 0.145), (0.2, 0.66), 0.035, light)
        .face(v(0.0, 0.92, 0.148), 0.2, 0.66, paint(p::INK))
        .slab(v(0.02, 1.0, 0.153), v(0.012, 0.44, 0.006), gold)
        .blob(v(0.03, 0.76, 0.155), v(0.06, 0.06, 0.02), gold)
        .ball(v(-0.21, 2.06, 0.0), 0.04, gold)
        .ball(v(0.21, 2.06, 0.0), 0.04, gold)
        .turned(
            v(0.0, 2.02, 0.0),
            &[(0.05, 0.0), (0.02, 0.05), (0.045, 0.1), (0.0, 0.19)],
            8,
            gold,
        );
    wall(("grandfather clock", 45.0), s)
}

/// Suit of armour that nobody is in.
pub fn armour() -> Item {
    let steel = shiny(p::METAL);
    let dark = shiny(p::METAL_DARK);
    let mut s = Shape::new()
        .on(Vec3::ZERO, v(0.64, 0.06, 0.54), wood(p::WOOD_DARK))
        .on(
            v(0.0, 0.06, 0.0),
            v(0.56, 0.06, 0.46),
            wood(p::WOOD_DARK.shade(1.2)),
        );
    for x in [-1.0f32, 1.0] {
        s = s
            .blob(v(x * 0.13, 0.15, 0.07), v(0.07, 0.05, 0.13), steel)
            .pipe(
                &[
                    (v(x * 0.13, 0.14, 0.0), 0.06),
                    (v(x * 0.13, 0.36, -0.01), 0.085),
                    (v(x * 0.125, 0.47, 0.02), 0.07),
                    (v(x * 0.12, 0.6, 0.0), 0.095),
                    (v(x * 0.11, 0.86, 0.0), 0.11),
                ],
                9,
                steel,
            )
            .blob(v(x * 0.127, 0.48, 0.06), v(0.06, 0.07, 0.045), dark)
            .blob(v(x * 0.31, 1.27, 0.0), v(0.13, 0.1, 0.13), steel)
            .pipe(
                &[
                    (v(x * 0.33, 1.24, 0.0), 0.07),
                    (v(x * 0.4, 1.02, 0.02), 0.06),
                    (v(x * 0.39, 0.98, 0.04), 0.07),
                    (v(x * 0.38, 0.8, 0.16), 0.05),
                ],
                8,
                steel,
            )
            .ball(v(x * 0.38, 0.78, 0.19), 0.062, dark);
    }
    s = s
        .turned(
            v(0.0, 0.8, 0.0),
            &[
                (0.25, 0.0),
                (0.17, 0.12),
                (0.18, 0.16),
                (0.26, 0.36),
                (0.22, 0.5),
                (0.1, 0.56),
                (0.0, 0.57),
            ],
            12,
            steel,
        )
        .turned(
            v(0.0, 0.92, 0.0),
            &[(0.185, 0.0), (0.185, 0.05)],
            12,
            shiny(p::MONEY),
        )
        .turned(
            v(0.0, 1.36, 0.0),
            &[
                (0.11, 0.0),
                (0.135, 0.06),
                (0.14, 0.18),
                (0.1, 0.29),
                (0.0, 0.33),
            ],
            12,
            steel,
        )
        // A pointed visor with slits.
        .turned(
            v(0.0, 1.5, 0.05),
            &[(0.12, -0.07), (0.135, 0.0), (0.11, 0.06)],
            10,
            dark,
        )
        .slab(v(0.0, 1.535, 0.175), v(0.15, 0.022, 0.03), paint(p::INK))
        .slab(v(0.0, 1.47, 0.172), v(0.08, 0.012, 0.03), paint(p::INK));
    // Feathers on the helmet.
    for (i, k) in [0.0, 0.5, 1.0].into_iter().enumerate() {
        s = s.pipe(
            &[
                (v(0.0, 1.66, -0.04), 0.02),
                (v(0.0, 1.84 - 0.06 * k, -0.08 - 0.06 * k), 0.05),
                (v(0.0, 1.86 - 0.16 * k, -0.2 - 0.06 * k), 0.045),
                (v(0.0, 1.74 - 0.2 * k, -0.3 - 0.02 * k), 0.005),
            ],
            6,
            cloth(p::DOOR_RED.shade(1.0 - 0.1 * i as f32)),
        );
    }
    s = s
        .rod(
            v(0.4, 0.1, 0.2),
            v(0.4, 1.8, 0.2),
            (0.018, 0.018),
            6,
            pole(p::WOOD_LIGHT),
        )
        .turned(
            v(0.4, 1.78, 0.2),
            &[(0.025, 0.0), (0.05, 0.06), (0.0, 0.28)],
            6,
            steel,
        )
        .sheet(
            [
                v(0.42, 1.36, 0.2),
                v(0.42, 1.68, 0.2),
                v(0.66, 1.62, 0.22),
                v(0.66, 1.44, 0.22),
            ],
            cloth(p::WALL_NAVY),
        );
    wall(("suit of armour", 30.0), s)
}

pub fn chandelier() -> Item {
    let gold = shiny(p::MONEY);
    let mut s = Shape::new()
        .turned(
            v(0.0, -0.06, 0.0),
            &[(0.0, 0.0), (0.06, 0.02), (0.09, 0.06)],
            10,
            gold,
        )
        .rod(
            v(0.0, -0.5, 0.0),
            v(0.0, -0.04, 0.0),
            (0.012, 0.012),
            5,
            gold,
        )
        .turned(
            v(0.0, -0.95, 0.0),
            &[
                (0.0, 0.0),
                (0.03, 0.03),
                (0.02, 0.07),
                (0.09, 0.14),
                (0.04, 0.22),
                (0.06, 0.3),
                (0.02, 0.46),
            ],
            10,
            gold,
        );
    let glass = shiny(p::WINDOW_GLASS.mix(p::EYE_WHITE, 0.6));
    for i in 0..8 {
        let (z, x) = (i as f32 * std::f32::consts::TAU / 8.0).sin_cos();
        let out = v(x, 0.0, z);
        let tip = out * 0.52 - Vec3::Y * 0.7;
        s = s
            .pipe(
                &[
                    (out * 0.06 - Vec3::Y * 0.78, 0.016),
                    (out * 0.28 - Vec3::Y * 0.88, 0.014),
                    (out * 0.47 - Vec3::Y * 0.84, 0.014),
                    (tip, 0.016),
                ],
                5,
                gold,
            )
            .turned(tip, &[(0.015, 0.0), (0.055, 0.02), (0.0, 0.022)], 8, gold)
            .then(|s| candle(s, tip + Vec3::Y * 0.02, 0.11))
            // Glass drops.
            .turned(
                tip - Vec3::Y * 0.11,
                &[(0.0, 0.0), (0.02, 0.03), (0.0, 0.1)],
                5,
                glass,
            );
    }
    ceiling(("chandelier", 25.0), s)
}

/// A lamp that hangs on a wire.
pub fn pendant(c: Rgb) -> Item {
    ceiling(
        ("ceiling lamp", 4.0),
        Shape::new()
            .turned(
                v(0.0, -0.05, 0.0),
                &[(0.0, 0.0), (0.05, 0.01), (0.06, 0.05)],
                9,
                paint(p::TRIM_CREAM),
            )
            .rod(
                v(0.0, -0.5, 0.0),
                Vec3::ZERO,
                (0.008, 0.008),
                4,
                paint(p::CABLE_BLACK),
            )
            .turned(
                v(0.0, -0.76, 0.0),
                &[
                    (0.27, 0.0),
                    (0.25, 0.06),
                    (0.12, 0.17),
                    (0.04, 0.21),
                    (0.03, 0.28),
                    (0.0, 0.28),
                ],
                14,
                shiny(c),
            )
            .turned(
                v(0.0, -0.76, 0.0),
                &[(0.0, 0.12), (0.12, 0.13), (0.265, 0.0)],
                14,
                glow(p::WINDOW_GLOW.shade(0.9)),
            )
            .ball(v(0.0, -0.7, 0.0), 0.06, glow(p::EYE_WHITE)),
    )
}

/// A framed picture, hung on the wall. The colour picks the subject.
pub fn picture(c: Rgb) -> Item {
    let gold = shiny(p::MONEY);
    let (w, h, y) = (0.78, 0.54, 1.55);
    let kind = (u32::from(c.0) * 7 + u32::from(c.1) * 3 + u32::from(c.2)) % 3;
    let mut s = Shape::new()
        .border(v(0.0, y, -0.01), (w, h), 0.075, gold)
        .face(v(0.0, y, -0.008), w, h, paint(c))
        .slab(
            v(0.0, y, -0.02),
            v(w + 0.14, h + 0.14, 0.018),
            wood(p::ROOT),
        );
    let hill = |s: Shape, x: f32, r: f32, up: f32, z: f32, c: Rgb| {
        s.drape(
            (8, 1),
            move |a, b| {
                let x = (x + (a - 0.5) * 2.0 * r).clamp(-w * 0.5, w * 0.5);
                let top = up * (a * std::f32::consts::PI).sin();
                v(x, y - h * 0.5 + b * top, z)
            },
            move |_, _| paint(c),
        )
    };
    s = match kind {
        0 => {
            // Hills, a sun and a tree.
            let s = hill(s, -0.18, 0.4, 0.26, 0.0, p::GRASS_TIP);
            hill(s, 0.2, 0.42, 0.2, 0.003, p::GRASS)
                .blob(
                    v(0.22, y + 0.14, 0.0),
                    v(0.055, 0.055, 0.004),
                    paint(p::MONEY),
                )
                .face(v(-0.2, y - 0.02, 0.006), 0.02, 0.12, paint(p::WOOD_DARK))
                .blob(
                    v(-0.2, y + 0.07, 0.006),
                    v(0.07, 0.075, 0.004),
                    paint(p::HEDGE),
                )
        }
        1 => s
            // A boat on the sea.
            .face(v(0.0, y - 0.17, 0.0), w, 0.2, paint(p::PIPE_WATER))
            .panel(
                [
                    v(-0.13, y - 0.11, 0.004),
                    v(0.11, y - 0.11, 0.004),
                    v(0.15, y - 0.05, 0.004),
                    v(-0.17, y - 0.05, 0.004),
                ],
                paint(p::DOOR_RED),
            )
            .panel(
                [
                    v(0.0, y - 0.04, 0.004),
                    v(0.13, y - 0.04, 0.004),
                    v(0.0, y + 0.19, 0.004),
                    v(0.0, y + 0.19, 0.004),
                ],
                paint(p::EYE_WHITE),
            )
            .panel(
                [
                    v(-0.11, y - 0.04, 0.004),
                    v(-0.015, y - 0.04, 0.004),
                    v(-0.015, y + 0.14, 0.004),
                    v(-0.015, y + 0.14, 0.004),
                ],
                paint(p::WALL_BUTTER),
            ),
        _ => s
            // Somebody's grandfather.
            .blob(
                v(0.0, y - 0.24, 0.0),
                v(0.19, 0.15, 0.004),
                paint(p::WALL_NAVY.shade(0.7)),
            )
            .blob(
                v(0.0, y - 0.0, 0.003),
                v(0.095, 0.115, 0.004),
                paint(p::SKIN_PEACH),
            )
            .blob(
                v(0.0, y + 0.1, 0.006),
                v(0.1, 0.045, 0.004),
                paint(p::HAIR_GREY),
            )
            .blob(
                v(-0.035, y - 0.045, 0.008),
                v(0.045, 0.02, 0.003),
                paint(p::HAIR_GREY),
            )
            .blob(
                v(0.035, y - 0.045, 0.008),
                v(0.045, 0.02, 0.003),
                paint(p::HAIR_GREY),
            )
            .ball(v(0.0, y - 0.02, 0.006), 0.018, paint(p::BLUSH))
            .blob(
                v(-0.035, y + 0.02, 0.008),
                v(0.012, 0.015, 0.003),
                paint(p::INK),
            )
            .blob(
                v(0.035, y + 0.02, 0.008),
                v(0.012, 0.015, 0.003),
                paint(p::INK),
            ),
    };
    wall(("picture", 4.0), s)
}

/// Fireplace with logs, a mantel and things on it.
pub fn fireplace() -> Item {
    let stone = |i: i32| grit(p::PATH_STONE.shade(0.78 + 0.3 * noise(8, i, 3)));
    let mut s = Shape::new()
        .on(
            v(0.0, 0.0, 0.1),
            v(1.5, 0.07, 0.62),
            grit(p::PATH_STONE.shade(0.8)),
        )
        .slab(v(0.0, 0.5, -0.12), v(0.86, 0.9, 0.04), paint(p::INK));
    let mut k = 0;
    for x in [-1.0, 1.0] {
        for i in 0..4 {
            let w = 0.28 + 0.04 * noise(2, i, k);
            s = s.soft(
                v(x * 0.55, 0.07 + i as f32 * 0.21, 0.02),
                v(w, 0.205, 0.38),
                0.035,
                stone(k),
            );
            k += 1;
        }
    }
    for i in 0..5 {
        s = s.soft(
            v((i as f32 - 2.0) * 0.285, 0.91, 0.02),
            v(0.28, 0.22, 0.4),
            0.035,
            stone(k + i),
        );
    }
    s = s
        .soft(
            v(0.0, 1.13, 0.04),
            v(1.62, 0.07, 0.5),
            0.025,
            wood(p::WOOD_DARK),
        )
        .on(v(0.0, 1.2, -0.06), v(1.1, 0.75, 0.24), paint(p::PLASTER));
    for (x, z, turn) in [(0.0, 0.05, 0.1), (0.02, -0.05, -0.16)] {
        let log = Shape::new().rod(
            v(-0.26, 0.0, 0.0),
            v(0.26, 0.0, 0.0),
            (0.05, 0.055),
            7,
            wood(p::SOIL_MUD),
        );
        s = s.with(
            &log.0,
            v(x, 0.13 + 0.06 * (z < 0.0) as u32 as f32, z + 0.04),
            turn,
        );
    }
    for (x, h) in [(-0.13, 0.26), (0.0, 0.4), (0.12, 0.3), (0.05, 0.22)] {
        let c = if h > 0.35 {
            p::WINDOW_GLOW
        } else {
            p::PIPE_COPPER
        };
        s = s.turned(
            v(x, 0.16, 0.02 + 0.2 * (0.3 - h)),
            &[(0.05, 0.0), (0.07, h * 0.3), (0.03, h * 0.7), (0.0, h)],
            6,
            glow(c),
        );
    }
    s = alarm(s, v(0.0, 1.2, 0.17));
    s = candle(s, v(-0.62, 1.2, 0.1), 0.2);
    s = candle(s, v(-0.52, 1.2, 0.14), 0.13);
    s = flowers(s, v(0.6, 1.2, 0.08), p::WALL_TEAL, p::BLOSSOM);
    wall(("fireplace", 200.0), s)
}
