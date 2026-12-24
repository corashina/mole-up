//! Kitchen and laundry.

use glam::Vec3;
use wars_art::palette::{self as p, Rgb};

use super::small::{bottle, bread, handle, jar, knob, mug, pan, plate, pot};
use super::{Item, wall};
use crate::shape::{Shape, cloth, glow, grit, paint, shiny, v, wood};

/// Old cooker with four burners, an oven and a pipe.
pub fn stove() -> Item {
    let iron = shiny(p::METAL_DARK);
    let body = p::WALL_BUTTER;
    let mut s = super::small::round_legs(Shape::new(), (0.36, 0.24), 0.14, 0.04, p::WOOD_DARK)
        .on(v(0.0, 0.12, 0.0), v(0.86, 0.76, 0.6), shiny(body))
        .soft(v(0.0, 0.88, 0.0), v(0.94, 0.05, 0.68), 0.02, iron)
        .soft(v(0.0, 0.92, -0.31), v(0.9, 0.34, 0.05), 0.02, shiny(body))
        .raised(v(0.0, 0.46, 0.3), 0.7, 0.48, 0.03, shiny(body.shade(1.12)))
        .border(v(0.0, 0.47, 0.33), (0.42, 0.24), 0.035, shiny(p::METAL))
        .face(
            v(0.0, 0.47, 0.335),
            0.42,
            0.24,
            glow(p::PIPE_COPPER.mix(p::WINDOW_GLOW, 0.35)),
        )
        // A cake in the oven.
        .face(v(0.0, 0.43, 0.338), 0.2, 0.1, glow(p::SOIL_TOPSOIL))
        .face(v(0.0, 0.49, 0.338), 0.17, 0.035, glow(p::BLOSSOM))
        .face(v(0.0, 0.372, 0.338), 0.4, 0.012, glow(p::METAL_DARK));
    s = handle(s, v(-0.24, 0.655, 0.33), v(0.24, 0.655, 0.33));
    for i in 0..5 {
        let x = (i as f32 - 2.0) * 0.17;
        let one = Shape::new()
            .turned(
                Vec3::ZERO,
                &[(0.038, 0.0), (0.034, 0.03), (0.0, 0.032)],
                8,
                paint(p::INK),
            )
            .tilt(std::f32::consts::FRAC_PI_2, 0.0, 0.0);
        s = s.with(&one.0, v(x, 0.79, 0.3), 0.0);
    }
    for (x, z) in [(-0.23, 0.14), (0.23, 0.14), (-0.23, -0.14), (0.23, -0.14)] {
        s = s.turned(
            v(x, 0.93, z),
            &[
                (0.13, 0.0),
                (0.12, 0.016),
                (0.08, 0.016),
                (0.07, 0.004),
                (0.0, 0.004),
            ],
            10,
            shiny(p::METAL_DARK.shade(0.7)),
        );
    }
    s = pot(s, v(0.23, 0.945, -0.12), 0.14, p::DOOR_RED);
    s = pan(s, v(-0.23, 0.945, 0.12), 0.13, p::METAL_DARK);
    s = s
        .blob(
            v(-0.23, 0.965, 0.12),
            v(0.07, 0.012, 0.06),
            paint(p::EYE_WHITE),
        )
        .ball(v(-0.22, 0.975, 0.12), 0.024, shiny(p::MONEY))
        .rod(
            v(-0.27, 0.93, -0.22),
            v(-0.27, 2.1, -0.22),
            (0.075, 0.075),
            9,
            iron,
        )
        .turned(
            v(-0.27, 1.62, -0.22),
            &[(0.09, 0.0), (0.09, 0.05)],
            9,
            shiny(p::METAL),
        );
    // A towel over the bar.
    let stripe = [p::TRIM_CREAM, p::WALL_TEAL];
    s = s.drape(
        (2, 6),
        |a, b| {
            v(
                0.1 + a * 0.15,
                0.4 + b * 0.27,
                0.392 + 0.012 * (a * 5.0).sin(),
            )
        },
        move |_, j| cloth(stripe[(j % 2) as usize]),
    );
    wall(("stove", 75.0), s)
}

/// Kitchen units with a sink, things on top and cupboards on the wall.
pub fn counter(w: f32, c: Rgb) -> Item {
    let light = paint(c.mix(p::TRIM_CREAM, 0.12));
    let dark = paint(c.shade(0.8));
    let top = 0.92;
    let mut s = Shape::new()
        .on(v(0.0, 0.0, -0.03), v(w - 0.06, 0.1, 0.48), paint(p::INK))
        .on(v(0.0, 0.09, 0.0), v(w, 0.79, 0.56), dark)
        .soft(
            v(0.0, 0.87, 0.02),
            v(w + 0.05, 0.05, 0.64),
            0.018,
            wood(p::WOOD_LIGHT),
        );
    let doors = (w / 0.48).round().max(1.0) as i32;
    let one = w / doors as f32;
    let place = |i: i32| w * ((i as f32 + 0.5) / doors as f32 - 0.5);
    for i in 0..doors {
        let x = place(i);
        if i % 3 == 1 {
            for (y, h) in [(0.24, 0.24), (0.5, 0.22), (0.74, 0.2)] {
                s = s
                    .raised(v(x, y, 0.28), one - 0.04, h, 0.02, light)
                    .then(|s| handle(s, v(x - 0.07, y, 0.3), v(x + 0.07, y, 0.3)));
            }
        } else {
            let k = if i % 2 == 0 { 0.38 } else { -0.38 };
            s = s
                .raised(v(x, 0.48, 0.28), one - 0.04, 0.72, 0.02, light)
                .raised(
                    v(x, 0.48, 0.3),
                    one - 0.17,
                    0.56,
                    0.012,
                    paint(c.mix(p::TRIM_CREAM, 0.26)),
                )
                .then(|s| handle(s, v(x + k * one, 0.6, 0.3), v(x + k * one, 0.74, 0.3)));
        }
    }
    // The sink, with a tap, plates to dry and soap.
    let sink = place(doors / 2);
    let steel = shiny(p::METAL);
    let rim = |k: f32, y: f32| {
        [
            v(-0.25, y, 0.17),
            v(0.25, y, 0.17),
            v(0.25, y, -0.17),
            v(-0.25, y, -0.17),
        ]
        .map(|q| v(sink + q.x * k, top + q.y, 0.03 + q.z * k))
    };
    let (outer, edge, floor) = (rim(1.0, 0.003), rim(0.9, 0.012), rim(0.8, 0.006));
    for i in 0..4 {
        let j = (i + 1) % 4;
        s = s
            .panel([outer[i], outer[j], edge[j], edge[i]], steel)
            .panel([edge[i], edge[j], floor[j], floor[i]], shiny(p::METAL_DARK));
    }
    s = s.panel(floor, shiny(p::METAL_DARK.shade(0.8)));
    s = s
        .pipe(
            &[
                (v(sink, top, -0.2), 0.024),
                (v(sink, top + 0.26, -0.2), 0.018),
                (v(sink, top + 0.34, -0.14), 0.018),
                (v(sink, top + 0.33, -0.05), 0.018),
                (v(sink, top + 0.26, -0.02), 0.02),
            ],
            6,
            steel,
        )
        .ball(v(sink - 0.1, top + 0.03, -0.2), 0.03, shiny(p::DOOR_RED))
        .ball(v(sink + 0.1, top + 0.03, -0.2), 0.03, shiny(p::PIPE_WATER));
    s = bottle(s, v(sink + 0.3, top, -0.16), 0.2, p::GRASS);
    let left = place(0);
    s = bread(s, v(left, top, 0.08));
    for (i, k) in [0.0, 0.17, 0.34].into_iter().enumerate() {
        let c = [p::WALL_CORAL, p::MONEY, p::WALL_SKY][i];
        s = jar(s, v(left - 0.12 + k, top, -0.18), 0.24 - 0.03 * i as f32, c);
    }
    if doors > 3 {
        // A kettle.
        let at = v(place(doors - 1), top, -0.02);
        s = s
            .turned(
                at,
                &[
                    (0.1, 0.0),
                    (0.13, 0.05),
                    (0.1, 0.15),
                    (0.03, 0.19),
                    (0.0, 0.19),
                ],
                10,
                shiny(p::WALL_TEAL),
            )
            .ball(at + Vec3::Y * 0.2, 0.022, paint(p::INK))
            .rod(
                at + v(0.1, 0.07, 0.0),
                at + v(0.2, 0.17, 0.0),
                (0.03, 0.016),
                6,
                shiny(p::WALL_TEAL),
            )
            .pipe(
                &[
                    (at + v(-0.09, 0.14, 0.0), 0.012),
                    (at + v(-0.05, 0.28, 0.0), 0.016),
                    (at + v(0.05, 0.28, 0.0), 0.016),
                    (at + v(0.09, 0.14, 0.0), 0.012),
                ],
                5,
                paint(p::INK),
            );
    }
    // Shelf on the wall with plates, cups on hooks and pots.
    let y = 1.52;
    s = s
        .soft(
            v(0.0, y, -0.18),
            v(w * 0.92, 0.035, 0.24),
            0.012,
            wood(p::WOOD_LIGHT),
        )
        .slab(
            v(0.0, y - 0.1, -0.27),
            v(w * 0.92, 0.05, 0.03),
            wood(p::WOOD_DARK),
        );
    for x in [-0.38, 0.38] {
        s = s.stick(
            v(x * w, y - 0.2, -0.27),
            v(x * w, y, -0.1),
            0.03,
            1.0,
            wood(p::WOOD_DARK),
        );
    }
    let count = (w * 0.86 / 0.2) as i32;
    for i in 0..count {
        let x = (i as f32 + 0.5 - count as f32 * 0.5) * 0.2;
        s = match i % 4 {
            0 | 1 => {
                let dish = plate(
                    Shape::new(),
                    Vec3::ZERO,
                    0.1,
                    [p::EYE_WHITE, p::WALL_SKY][i as usize % 2],
                )
                .tilt(1.25, 0.0, 0.0);
                s.with(&dish.0, v(x, y + 0.13, -0.24), 0.0)
            }
            2 => jar(s, v(x, y + 0.035, -0.18), 0.2, p::WALL_CORAL),
            _ => mug(s, v(x, y + 0.035, -0.17), p::WALL_BUTTER),
        };
        if i % 2 == 0 {
            let cup = mug(
                Shape::new(),
                v(0.0, -0.1, 0.0),
                super::small::BOOKS[i as usize % 7],
            );
            s = s.with(&cup.0, v(x + 0.06, y - 0.07, -0.18), 1.57);
        }
    }
    wall(("kitchen counter", 120.0), s)
}

pub fn fridge(c: Rgb) -> Item {
    let body = shiny(c);
    let mut s = Shape::new()
        .on(v(0.0, 0.0, -0.02), v(0.7, 0.08, 0.6), paint(p::INK))
        .soft(
            v(0.0, 0.06, -0.03),
            v(0.76, 1.7, 0.6),
            0.08,
            shiny(c.shade(0.92)),
        )
        .raised(v(0.0, 0.62, 0.265), 0.72, 1.04, 0.05, body)
        .raised(v(0.0, 1.43, 0.265), 0.72, 0.5, 0.05, body);
    s = handle(s, v(0.27, 0.8, 0.315), v(0.27, 1.08, 0.315));
    s = handle(s, v(0.27, 1.25, 0.315), v(0.27, 1.42, 0.315));
    // A badge, notes, a child's drawing and magnets.
    s = s
        .raised(v(-0.18, 1.6, 0.315), 0.2, 0.05, 0.01, shiny(p::DOOR_RED))
        .face(v(-0.12, 0.88, 0.319), 0.24, 0.3, paint(p::PAPER))
        .face(v(-0.12, 0.79, 0.321), 0.22, 0.09, paint(p::GRASS))
        .face(v(-0.15, 0.87, 0.322), 0.09, 0.09, paint(p::WALL_CORAL))
        .panel(
            [
                v(-0.21, 0.915, 0.322),
                v(-0.09, 0.915, 0.322),
                v(-0.15, 0.965, 0.322),
                v(-0.15, 0.965, 0.322),
            ],
            paint(p::DOOR_RED),
        )
        .face(v(-0.05, 0.98, 0.322), 0.04, 0.04, paint(p::MONEY))
        .face(v(0.1, 0.76, 0.319), 0.12, 0.12, paint(p::WALL_BUTTER))
        .face(v(0.06, 1.44, 0.319), 0.13, 0.16, paint(p::WALL_SKY));
    for (x, y, c) in [
        (-0.12, 1.035, p::DOOR_RED),
        (0.1, 0.82, p::WALL_TEAL),
        (0.06, 1.52, p::MONEY),
        (-0.2, 0.42, p::WALL_LILAC),
    ] {
        s = s.ball(v(x, y, 0.32), 0.02, shiny(c));
    }
    // A basket and a radio on top.
    s = s
        .soft(
            v(0.16, 1.76, -0.05),
            v(0.3, 0.17, 0.16),
            0.03,
            wood(p::WOOD_LIGHT),
        )
        .face(v(0.1, 1.845, 0.032), 0.14, 0.11, cloth(p::SOIL_MUD))
        .rod(
            v(0.28, 1.92, -0.05),
            v(0.38, 2.12, -0.08),
            (0.006, 0.004),
            4,
            shiny(p::METAL),
        );
    s = knob(s, v(0.24, 1.86, 0.035), 0.02);
    s = s.turned(
        v(-0.17, 1.76, -0.04),
        &[(0.11, 0.0), (0.15, 0.14), (0.13, 0.14), (0.1, 0.03)],
        10,
        grit(p::ROOT),
    );
    for (x, c) in [(-0.22, p::DOOR_RED), (-0.13, p::GRASS_TIP)] {
        s = s.ball(v(x, 1.89, -0.04), 0.055, paint(c));
    }
    wall(("fridge", 90.0), s)
}

/// Washing machine with a basket of clothes on top.
pub fn washer() -> Item {
    let white = p::EYE_WHITE;
    let glass = Shape::new()
        .turned(
            Vec3::ZERO,
            &[(0.235, 0.0), (0.225, 0.05), (0.18, 0.055), (0.165, 0.02)],
            16,
            shiny(p::METAL),
        )
        .turned(
            Vec3::ZERO,
            &[(0.168, 0.02), (0.12, 0.05), (0.0, 0.062)],
            16,
            shiny(p::WINDOW_GLASS.shade(0.75)),
        )
        // Socks behind the glass.
        .blob(
            v(-0.05, 0.05, 0.05),
            v(0.07, 0.022, 0.04),
            cloth(p::DOOR_RED),
        )
        .blob(
            v(0.05, 0.048, 0.07),
            v(0.05, 0.022, 0.05),
            cloth(p::WALL_BUTTER),
        )
        .tilt(std::f32::consts::FRAC_PI_2, 0.0, 0.0);
    let mut s = Shape::new()
        .on(v(0.0, 0.0, 0.0), v(0.6, 0.06, 0.52), paint(p::INK))
        .soft(v(0.0, 0.05, 0.0), v(0.66, 0.82, 0.58), 0.05, shiny(white))
        .raised(
            v(0.0, 0.74, 0.285),
            0.6,
            0.13,
            0.014,
            paint(p::METAL.mix(white, 0.5)),
        )
        .raised(v(-0.2, 0.74, 0.298), 0.16, 0.08, 0.01, paint(white))
        .with(&glass.0, v(0.0, 0.4, 0.288), 0.0);
    for (x, r, c) in [
        (0.03, 0.036, p::METAL_DARK),
        (0.14, 0.018, p::DOOR_RED),
        (0.21, 0.018, p::GRASS),
    ] {
        let one = Shape::new()
            .turned(
                Vec3::ZERO,
                &[(r, 0.0), (r * 0.9, 0.025), (0.0, 0.027)],
                9,
                shiny(c),
            )
            .tilt(std::f32::consts::FRAC_PI_2, 0.0, 0.0);
        s = s.with(&one.0, v(x, 0.74, 0.298), 0.0);
    }
    s = s.turned(
        v(-0.04, 0.87, 0.0),
        &[(0.17, 0.0), (0.23, 0.2), (0.2, 0.2), (0.16, 0.06)],
        12,
        grit(p::ROOT),
    );
    for (x, z, c) in [
        (-0.1, 0.04, p::WALL_SKY),
        (0.05, 0.05, p::EYE_WHITE),
        (-0.02, -0.08, p::WALL_CORAL),
    ] {
        s = s.blob(v(x, 1.07, z), v(0.12, 0.07, 0.1), cloth(c));
    }
    // A sock that hangs over the edge.
    s = s
        .soft(
            v(0.1, 0.93, 0.2),
            v(0.06, 0.16, 0.03),
            0.014,
            cloth(p::WALL_BUTTER),
        )
        .soft(
            v(0.115, 0.89, 0.2),
            v(0.1, 0.055, 0.03),
            0.014,
            cloth(p::WALL_BUTTER),
        );
    wall(("washing machine", 70.0), s)
}
