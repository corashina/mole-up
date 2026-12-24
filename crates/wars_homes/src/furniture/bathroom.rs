//! Bathroom.

use glam::Vec3;
use wars_art::palette as p;

use super::beds::mirror;
use super::small::bottle;
use super::{Item, wall};
use crate::shape::{Shape, cloth, paint, shiny, v, wood};

/// Tub on feet, full of foam, with a duck.
pub fn bath() -> Item {
    let white = shiny(p::EYE_WHITE);
    let gold = shiny(p::MONEY);
    let l = 0.44;
    // Rings of a long oval, from the bottom over the rim and back inside.
    let shell = [
        (0.62, 0.12),
        (0.88, 0.2),
        (1.0, 0.42),
        (1.06, 0.6),
        (1.12, 0.63),
        (1.07, 0.65),
        (0.97, 0.61),
    ];
    let oval = move |a: f32, k: f32, y: f32| {
        let (z, x) = (a * std::f32::consts::TAU).sin_cos();
        v(
            x * 0.34 * k + x.signum() * l * k.min(1.0) * x.abs().min(0.35) / 0.35,
            y,
            z * 0.35 * k,
        )
    };
    let mut s = Shape::new();
    for pair in shell.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        s = s.drape(
            (22, 1),
            move |t, up| oval(1.0 - t, a.0 + (b.0 - a.0) * up, a.1 + (b.1 - a.1) * up),
            |_, _| white,
        );
    }
    s = s.drape(
        (22, 1),
        move |t, k| oval(1.0 - t, k.mul_add(-1.0, 1.0), 0.57),
        |_, _| shiny(p::WINDOW_GLASS),
    );
    for (x, z) in [(-0.52, -0.2), (0.52, -0.2), (-0.52, 0.2), (0.52, 0.2)] {
        s = s
            .rod(
                v(x * 0.94, 0.2, z * 0.9),
                v(x, 0.05, z * 1.1),
                (0.05, 0.03),
                6,
                gold,
            )
            .ball(v(x * 1.02, 0.035, z * 1.15), 0.04, gold);
    }
    // Taps at one end.
    s = s.pipe(
        &[
            (v(0.88, 0.0, 0.0), 0.02),
            (v(0.88, 0.8, 0.0), 0.02),
            (v(0.8, 0.9, 0.0), 0.022),
            (v(0.68, 0.86, 0.0), 0.024),
            (v(0.66, 0.79, 0.0), 0.026),
        ],
        7,
        gold,
    );
    for z in [-0.09, 0.09] {
        s = s
            .rod(
                v(0.88, 0.76, 0.0),
                v(0.88, 0.76, z),
                (0.014, 0.014),
                5,
                gold,
            )
            .ball(v(0.88, 0.77, z), 0.034, white);
    }
    for (x, z, r) in [
        (-0.42, 0.1, 0.13),
        (-0.24, -0.08, 0.14),
        (-0.55, -0.06, 0.1),
        (-0.08, 0.1, 0.11),
        (0.06, -0.12, 0.08),
        (-0.36, 0.0, 0.16),
        (0.2, 0.14, 0.07),
    ] {
        s = s.ball(v(x, 0.6, z), r, cloth(p::EYE_WHITE));
    }
    // A rubber duck.
    let duck = v(0.36, 0.62, 0.0);
    let yellow = paint(p::MONEY);
    s = s
        .blob(duck, v(0.1, 0.06, 0.075), yellow)
        .ball(duck + v(0.05, 0.1, 0.0), 0.055, yellow)
        .rod(
            duck + v(-0.05, 0.02, 0.0),
            duck + v(-0.13, 0.08, 0.0),
            (0.04, 0.006),
            5,
            yellow,
        )
        .slab(
            duck + v(0.11, 0.09, 0.0),
            v(0.045, 0.016, 0.045),
            paint(p::PIPE_COPPER),
        );
    for z in [-1.0, 1.0] {
        s = s.ball(duck + v(0.085, 0.12, z * 0.028), 0.01, paint(p::INK));
    }
    // A towel over the rim.
    s = s.drape(
        (4, 6),
        |a, b| {
            let t = b * 2.0 - 1.0;
            let y = 0.665 - 0.32 * (t.abs() - 0.1).max(0.0);
            v(
                -0.3 + a * 0.3,
                y,
                0.36 - t * 0.05 + if t < 0.0 { 0.03 } else { -0.02 },
            )
        },
        |_, j| cloth(if j == 1 { p::EYE_WHITE } else { p::WALL_CORAL }),
    );
    wall(("bathtub", 90.0), s)
}

pub fn toilet() -> Item {
    let white = shiny(p::EYE_WHITE);
    let lid = Shape::new()
        .turned(
            Vec3::ZERO,
            &[(0.22, 0.0), (0.22, 0.02), (0.18, 0.035), (0.0, 0.035)],
            14,
            wood(p::WOOD_LIGHT),
        )
        .bend(|q| v(q.x, q.y, q.z * 1.15))
        .tilt(1.4, 0.0, 0.0);
    let mut s = Shape::new()
        .turned(
            v(0.0, 0.0, 0.0),
            &[
                (0.17, 0.0),
                (0.15, 0.03),
                (0.11, 0.14),
                (0.14, 0.24),
                (0.23, 0.38),
                (0.22, 0.4),
                (0.15, 0.39),
            ],
            14,
            white,
        )
        .bend(|q| v(q.x, q.y, q.z * 1.15 + 0.1))
        .disc(v(0.0, 0.33, 0.1), 0.17, 12, shiny(p::WINDOW_GLASS));
    let seat = Shape::new()
        .turned(
            Vec3::ZERO,
            &[
                (0.235, 0.0),
                (0.235, 0.025),
                (0.2, 0.035),
                (0.15, 0.025),
                (0.15, 0.0),
            ],
            14,
            wood(p::WOOD_LIGHT),
        )
        .bend(|q| v(q.x, q.y, q.z * 1.15));
    s = s
        .with(&seat.0, v(0.0, 0.4, 0.1), 0.0)
        .with(&lid.0, v(0.0, 0.66, -0.15), 0.0)
        // The water tank hangs high on the wall, with a chain.
        .soft(v(0.0, 1.56, -0.24), v(0.48, 0.3, 0.2), 0.03, white)
        .soft(
            v(0.0, 1.85, -0.24),
            v(0.52, 0.04, 0.23),
            0.015,
            wood(p::WOOD_LIGHT),
        )
        .rod(
            v(0.0, 0.36, -0.22),
            v(0.0, 1.58, -0.24),
            (0.028, 0.028),
            7,
            shiny(p::MONEY),
        )
        .rod(
            v(0.19, 1.64, -0.1),
            v(0.19, 1.0, -0.1),
            (0.005, 0.005),
            3,
            shiny(p::METAL),
        )
        .turned(
            v(0.19, 0.9, -0.1),
            &[(0.0, 0.0), (0.024, 0.03), (0.012, 0.1)],
            7,
            wood(p::WOOD_DARK),
        );
    // A roll of paper.
    let roll = Shape::new()
        .turned(
            Vec3::ZERO,
            &[(0.0, 0.0), (0.055, 0.0), (0.055, 0.1), (0.0, 0.1)],
            9,
            cloth(p::EYE_WHITE),
        )
        .tilt(0.0, 0.0, 1.57);
    s = s.with(&roll.0, v(0.4, 0.72, -0.2), 0.0).face(
        v(0.35, 0.62, -0.145),
        0.096,
        0.17,
        cloth(p::EYE_WHITE),
    );
    wall(("toilet", 35.0), s)
}

/// Wash-stand with a mirror, a toothbrush and a towel.
pub fn washstand() -> Item {
    let white = shiny(p::EYE_WHITE);
    let gold = shiny(p::MONEY);
    let mut s = Shape::new()
        .turned(
            Vec3::ZERO,
            &[
                (0.15, 0.0),
                (0.13, 0.04),
                (0.07, 0.12),
                (0.06, 0.55),
                (0.12, 0.7),
            ],
            12,
            white,
        )
        .turned(
            v(0.0, 0.7, 0.0),
            &[
                (0.12, 0.0),
                (0.27, 0.12),
                (0.29, 0.16),
                (0.24, 0.165),
                (0.1, 0.07),
                (0.0, 0.06),
            ],
            16,
            white,
        )
        .bend(|q| v(q.x * 1.1, q.y, q.z * 0.85))
        .pipe(
            &[
                (v(0.0, 0.85, -0.2), 0.022),
                (v(0.0, 0.98, -0.2), 0.018),
                (v(0.0, 1.0, -0.1), 0.018),
                (v(0.0, 0.95, -0.07), 0.018),
            ],
            6,
            gold,
        )
        .with(&mirror(0.25, 0.34).0, v(0.0, 1.5, -0.24), 0.0)
        .soft(
            v(0.0, 1.08, -0.2),
            v(0.62, 0.025, 0.13),
            0.01,
            wood(p::WOOD_LIGHT),
        );
    for x in [-0.12, 0.12] {
        s = s.ball(v(x, 0.89, -0.18), 0.026, gold);
    }
    s = s
        .turned(
            v(-0.22, 1.105, -0.2),
            &[(0.03, 0.0), (0.035, 0.09), (0.028, 0.09), (0.02, 0.03)],
            8,
            shiny(p::WALL_SKY),
        )
        .rod(
            v(-0.22, 1.12, -0.2),
            v(-0.19, 1.3, -0.19),
            (0.007, 0.007),
            4,
            paint(p::DOOR_RED),
        )
        .rod(
            v(-0.22, 1.12, -0.2),
            v(-0.26, 1.29, -0.2),
            (0.007, 0.007),
            4,
            paint(p::GRASS),
        )
        .soft(
            v(0.02, 1.105, -0.19),
            v(0.09, 0.03, 0.06),
            0.012,
            paint(p::BLOSSOM),
        );
    s = bottle(s, v(0.2, 1.105, -0.2), 0.17, p::WALL_LILAC);
    // A towel on a ring.
    s = s
        .rod(
            v(0.42, 1.0, -0.25),
            v(0.42, 1.0, -0.18),
            (0.02, 0.02),
            6,
            gold,
        )
        .rod(
            v(0.32, 1.0, -0.18),
            v(0.52, 1.0, -0.18),
            (0.012, 0.012),
            5,
            gold,
        );
    wall(
        ("washstand", 40.0),
        s.drape(
            (6, 6),
            |a, b| {
                v(
                    0.33 + a * 0.18,
                    0.5 + b * 0.51,
                    -0.16 + 0.014 * (a * 12.0).cos(),
                )
            },
            |_, j| cloth(if j == 1 { p::EYE_WHITE } else { p::WALL_TEAL }),
        ),
    )
}
