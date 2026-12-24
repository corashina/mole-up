//! Sofas, chairs, tables and rugs.

use glam::Vec3;
use wars_art::house::kit::noise;
use wars_art::palette::{self as p, Rgb};

use super::small::{books, bread, candle, flowers, fruit, mug, plate, round_legs};
use super::{Item, middle, wall};
use crate::shape::{Shape, cloth, grit, paint, pole, shiny, v, wood};

/// A cushion that somebody threw onto a seat.
fn thrown(s: Shape, at: Vec3, c: Rgb, turn: f32) -> Shape {
    let one = Shape::new()
        .cushion(Vec3::ZERO, v(0.2, 0.2, 0.075), cloth(c))
        .tilt(-0.35, 0.0, turn);
    s.with(&one.0, at, turn * 0.6)
}

/// Round arm of a sofa, with a disc on its front.
fn arm(s: Shape, x: f32, (w, top, d): (f32, f32, f32), c: Rgb) -> Shape {
    let r = w * 0.62;
    let front = v(x, top - r * 0.6, d * 0.5);
    let face = Shape::new()
        .turned(
            Vec3::ZERO,
            &[(r, 0.0), (r * 0.82, 0.022), (0.0, 0.022)],
            12,
            cloth(c.shade(1.1)),
        )
        .tilt(std::f32::consts::FRAC_PI_2, 0.0, 0.0);
    s.on(
        v(x, 0.1, 0.0),
        v(w, top - r - 0.05, d - 0.03),
        cloth(c.shade(0.94)),
    )
    .rod(front - Vec3::Z * d, front, (r, r), 12, cloth(c))
    .with(&face.0, front, 0.0)
    .ball(front + Vec3::Z * 0.02, 0.022, shiny(p::MONEY))
}

pub fn sofa(w: f32, c: Rgb) -> Item {
    let arm_w = 0.2;
    let inner = w - 2.0 * arm_w;
    let seats = (inner / 0.62).round().max(1.0);
    let mut s = Shape::new()
        .on(
            v(0.0, 0.1, 0.0),
            v(w - 0.1, 0.24, 0.84),
            cloth(c.shade(0.8)),
        )
        // The back leans a little.
        .with(
            &Shape::new()
                .soft(
                    Vec3::ZERO,
                    v(w - 0.16, 0.66, 0.2),
                    0.08,
                    cloth(c.shade(0.95)),
                )
                .tilt(-0.12, 0.0, 0.0)
                .0,
            v(0.0, 0.26, -0.3),
            0.0,
        );
    for x in [-1.0, 1.0] {
        s = arm(s, x * (w - arm_w) * 0.5, (arm_w, 0.62, 0.88), c);
        for z in [-0.34, 0.36] {
            s = s.rod(
                v(x * (w * 0.5 - 0.1), 0.0, z),
                v(x * (w * 0.5 - 0.1), 0.12, z),
                (0.026, 0.045),
                6,
                pole(p::WOOD_DARK),
            );
        }
    }
    for i in 0..seats as i32 {
        let x = inner * ((i as f32 + 0.5) / seats - 0.5);
        let one = inner / seats;
        s = s
            .soft(
                v(x, 0.33, 0.07),
                v(one - 0.012, 0.16, 0.7),
                0.055,
                cloth(c.shade(1.08)),
            )
            .with(
                &Shape::new()
                    .cushion(Vec3::ZERO, v(one * 0.5, 0.23, 0.1), cloth(c.shade(1.02)))
                    .tilt(-0.2, 0.0, 0.0)
                    .0,
                v(x, 0.68, -0.17),
                0.0,
            );
    }
    s = thrown(s, v(-inner * 0.36, 0.66, 0.0), p::WALL_BUTTER, 0.3);
    if w > 1.5 {
        s = thrown(
            s,
            v(inner * 0.38, 0.65, 0.02),
            p::WALL_TEAL.mix(p::PAPER, 0.3),
            -0.2,
        );
        // A knitted blanket over one arm.
        let stripe = [c.mix(p::TRIM_CREAM, 0.8), p::DOOR_RED, p::WALL_BUTTER];
        let (r, mid) = (arm_w * 0.62 + 0.012, 0.62 - arm_w * 0.62 * 0.6);
        let x = (w - arm_w) * 0.5;
        s = s.drape(
            (6, 10),
            move |a, b| {
                let z = 0.18 - (1.0 - a) * 0.44 + 0.02 * (b * 9.0).sin();
                let t = (b * 1.6 - 0.3).clamp(0.0, 1.0) * std::f32::consts::PI;
                let down = (0.3 - b * 1.6).max(0.0) + (b * 1.6 - 1.3).max(0.0);
                v(x + r * t.cos(), mid + r * t.sin() - down * 0.8, -z)
            },
            move |_, j| cloth(stripe[(j as usize * 2 / 3) % 3]),
        );
    }
    wall(("sofa", 55.0), s)
}

pub fn armchair(c: Rgb) -> Item {
    let s = Shape(sofa(0.98, c).mesh);
    // Buttons in the back.
    wall(
        ("armchair", 28.0),
        s.ball(v(0.0, 0.8, -0.075), 0.02, cloth(c.shade(0.7))).ball(
            v(0.0, 0.62, -0.06),
            0.02,
            cloth(c.shade(0.7)),
        ),
    )
}

/// Smooth modern block sofa with a low table.
pub fn lounge(c: Rgb) -> Item {
    let mut s = Shape::new()
        .soft(
            v(0.0, 0.06, -0.02),
            v(2.5, 0.2, 0.92),
            0.05,
            cloth(c.shade(0.85)),
        )
        .soft(
            v(-0.85, 0.06, 0.72),
            v(0.8, 0.2, 0.7),
            0.05,
            cloth(c.shade(0.85)),
        )
        .soft(
            v(-1.17, 0.24, -0.02),
            v(0.16, 0.34, 0.92),
            0.06,
            cloth(c.shade(1.04)),
        )
        .soft(
            v(1.17, 0.24, -0.02),
            v(0.16, 0.34, 0.92),
            0.06,
            cloth(c.shade(1.04)),
        );
    for x in [-0.73, 0.0, 0.73] {
        s = s
            .soft(
                v(x, 0.25, 0.06),
                v(0.72, 0.17, 0.76),
                0.06,
                cloth(c.shade(1.06)),
            )
            .soft(
                v(x, 0.38, -0.36),
                v(0.72, 0.36, 0.2),
                0.08,
                cloth(c.shade(1.1)),
            );
    }
    s = s.soft(
        v(-0.85, 0.25, 0.75),
        v(0.76, 0.16, 0.62),
        0.06,
        cloth(c.shade(1.06)),
    );
    s = thrown(s, v(0.86, 0.6, -0.1), p::WALL_BUTTER, 0.25);
    s = thrown(s, v(-0.7, 0.6, -0.1), p::WALL_CORAL, -0.3);
    s = s.turned(
        v(0.55, 0.0, 0.98),
        &[
            (0.24, 0.0),
            (0.05, 0.03),
            (0.05, 0.28),
            (0.4, 0.3),
            (0.42, 0.33),
            (0.38, 0.35),
            (0.0, 0.35),
        ],
        16,
        shiny(p::EYE_WHITE),
    );
    s = mug(s, v(0.7, 0.35, 1.05), p::WALL_TEAL);
    s = s
        .with(
            &Shape::new()
                .brick(Vec3::ZERO, v(0.2, 0.012, 0.27), paint(p::WALL_CORAL))
                .brick(v(0.01, 0.012, 0.0), v(0.2, 0.012, 0.27), paint(p::WALL_SKY))
                .0,
            v(0.42, 0.35, 0.94),
            0.4,
        )
        .then(|s| flowers(s, v(0.55, 0.35, 1.2), p::WALL_NAVY, p::WALL_BUTTER));
    middle(("lounger", 50.0), s)
}

/// Chair with a back of bars and a tied cushion. It faces +Z.
pub fn chair(c: Rgb, seat: Rgb) -> Shape {
    let look = pole(c);
    let mut s = round_legs(Shape::new(), (0.17, 0.16), 0.44, 0.024, c)
        .soft(
            v(0.0, 0.42, 0.0),
            v(0.42, 0.045, 0.41),
            0.018,
            wood(c.shade(1.1)),
        )
        .soft(v(0.0, 0.46, 0.01), v(0.36, 0.05, 0.35), 0.022, cloth(seat));
    for x in [-0.175, 0.175] {
        s = s.rod(
            v(x, 0.44, -0.17),
            v(x * 1.05, 0.98, -0.25),
            (0.024, 0.02),
            6,
            look,
        );
    }
    for x in [-0.085, 0.0, 0.085] {
        s = s.rod(
            v(x, 0.46, -0.175),
            v(x, 0.9, -0.24),
            (0.013, 0.013),
            4,
            look,
        );
    }
    // The top board bends around the back.
    let top = move |a: f32, b: f32| {
        let x = (a - 0.5) * 0.44;
        let round = 0.03 * (1.0 - (2.0 * a - 1.0).powi(2));
        v(
            x,
            0.86 + b * 0.13 + b * round,
            -0.225 - 0.02 * b - round * 0.8,
        )
    };
    s.drape(
        (4, 1),
        move |a, b| top(a, b) + Vec3::Z * 0.016,
        |_, _| wood(c),
    )
    .drape(
        (4, 1),
        move |a, b| top(1.0 - a, b) - Vec3::Z * 0.016,
        |_, _| wood(c),
    )
    .drape(
        (4, 1),
        move |a, b| top(a, 1.0) + Vec3::Z * 0.032 * (0.5 - b),
        |_, _| wood(c.shade(1.15)),
    )
}

/// Three-legged stool with a round seat.
pub fn stool(s: Shape, at: Vec3, seat: Rgb) -> Shape {
    let mut one = Shape::new();
    for i in 0..3 {
        let (z, x) = (i as f32 * std::f32::consts::TAU / 3.0).sin_cos();
        one = one.rod(
            v(x, 0.0, z) * 0.19,
            v(x * 0.11, 0.43, z * 0.11),
            (0.018, 0.028),
            6,
            pole(p::WOOD_DARK),
        );
    }
    one = one.turned(
        v(0.0, 0.41, 0.0),
        &[
            (0.15, 0.0),
            (0.18, 0.02),
            (0.175, 0.06),
            (0.12, 0.08),
            (0.0, 0.085),
        ],
        12,
        cloth(seat),
    );
    s.with(&one.0, at, at.x * 3.0)
}

/// Checked cloth over a table that is `w` by `d`, with waves at the edge.
fn table_cloth(s: Shape, y: f32, (w, d): (f32, f32), a: Rgb, b: Rgb) -> Shape {
    let (nu, nv) = ((w / 0.11) as u32, (d / 0.11) as u32);
    let hang = 0.16;
    s.drape(
        (nu + 4, nv + 4),
        move |i, j| {
            let over = |t: f32, half: f32| {
                let x = (t - 0.5) * 2.0 * (half + hang);
                let past = (x.abs() - half).max(0.0);
                (x.clamp(-half, half), x.signum() * past.min(0.03), past)
            };
            let (x, dx, px) = over(i, w * 0.5);
            let (z, dz, pz) = over(1.0 - j, d * 0.5);
            let down = (px.max(pz) - 0.012).max(0.0);
            let wave = 0.02 * ((x + z) * 19.0).sin() * (down / hang);
            v(
                x + dx + wave * dx.signum() * (px > 0.0) as u32 as f32,
                y - down,
                z + dz + wave * dz.signum() * (pz > 0.0) as u32 as f32,
            )
        },
        move |i, j| cloth(if (i + j) % 2 == 0 { a } else { b }),
    )
}

/// Table with chairs and breakfast.
pub fn table(w: f32) -> Item {
    let top = 0.76;
    let mut s = round_legs(Shape::new(), (w * 0.42, 0.32), 0.72, 0.045, p::WOOD_DARK)
        .on(v(0.0, 0.62, 0.0), v(w * 0.9, 0.1, 0.72), wood(p::WOOD_DARK))
        .soft(
            v(0.0, 0.71, 0.0),
            v(w, 0.045, 0.88),
            0.02,
            wood(p::WOOD_LIGHT),
        );
    // A runner along the middle, with fringes that hang down at both ends.
    let half = w * 0.5 + 0.012;
    s = s.drape(
        (14, 1),
        move |a, b| {
            let x = (a - 0.5) * (w + 0.36);
            let down = (x.abs() - half).max(0.0);
            v(x.clamp(-half, half), top + 0.004 - down, 0.17 - 0.34 * b)
        },
        |i, _| {
            cloth(if i % 2 == 0 {
                p::DOOR_RED
            } else {
                p::TRIM_CREAM
            })
        },
    );
    s = fruit(s, v(0.0, top, 0.0));
    let count = (w / 0.8).round().max(1.0);
    for i in 0..count as i32 {
        let x = w * ((i as f32 + 0.5) / count - 0.5);
        for (k, z) in [1.0, -1.0].into_iter().enumerate() {
            let turn = 0.5 * (noise(9, i, k as i32) - 0.5);
            let yaw = if z > 0.0 { std::f32::consts::PI } else { 0.0 };
            let one = chair(p::WOOD_LIGHT, p::WALL_CORAL);
            s = s.with(&one.0, v(x + 0.1 * turn, 0.0, z * 0.68), yaw + turn);
            s = plate(s, v(x, top, z * 0.29), 0.11, p::EYE_WHITE);
            if (i as usize + k).is_multiple_of(2) {
                // A fried egg.
                s = s
                    .disc(v(x, top + 0.02, z * 0.29), 0.06, 9, paint(p::EYE_WHITE))
                    .blob(
                        v(x + 0.01, top + 0.022, z * 0.29),
                        v(0.026, 0.016, 0.026),
                        shiny(p::MONEY),
                    );
            } else {
                s = s.soft(
                    v(x, top + 0.014, z * 0.29),
                    v(0.09, 0.02, 0.09),
                    0.008,
                    grit(p::WALL_HONEY),
                );
            }
            s = mug(s, v(x + 0.19, top, z * 0.24), [p::WALL_SKY, p::DOOR_RED][k]);
        }
    }
    middle(("table", 50.0), s)
}

/// A long table laid for guests that never came.
pub fn banquet(w: f32) -> Item {
    let gold = shiny(p::MONEY);
    let top = 0.77;
    let red = p::DOOR_RED;
    let mut s = round_legs(Shape::new(), (w * 0.46, 0.36), 0.72, 0.06, p::WOOD_DARK).soft(
        v(0.0, 0.71, 0.0),
        v(w, 0.05, 1.0),
        0.02,
        wood(p::WOOD_DARK),
    );
    s = table_cloth(s, top, (w + 0.02, 1.02), p::EYE_WHITE, p::CLOUD);
    let runner = [
        v(-w, 0.0, 0.34),
        v(w, 0.0, 0.34),
        v(w, 0.0, -0.34),
        v(-w, 0.0, -0.34),
    ];
    s = s.panel(
        runner.map(|q| q * 0.5 + Vec3::Y * (top + 0.005)),
        cloth(red),
    );
    let count = (w / 0.75) as i32;
    for i in 0..count {
        let x = w * ((i as f32 + 0.5) / count as f32 - 0.5);
        for z in [-1.0f32, 1.0] {
            let yaw = if z > 0.0 { std::f32::consts::PI } else { 0.0 };
            let one = chair(p::WOOD_DARK, red);
            s = s.with(&one.0, v(x, 0.0, z * 0.82), yaw);
            s = plate(s, v(x, top, z * 0.32), 0.125, p::MONEY);
            s = plate(s, v(x, top + 0.012, z * 0.32), 0.09, p::EYE_WHITE);
            // A glass and a folded napkin.
            s = s
                .turned(
                    v(x + 0.18, top, z * 0.26),
                    &[
                        (0.035, 0.0),
                        (0.006, 0.01),
                        (0.006, 0.07),
                        (0.035, 0.1),
                        (0.03, 0.15),
                    ],
                    7,
                    shiny(p::WINDOW_GLASS.mix(p::EYE_WHITE, 0.5)),
                )
                .turned(
                    v(x, top + 0.025, z * 0.32),
                    &[(0.05, 0.0), (0.0, 0.11)],
                    4,
                    cloth(red),
                );
        }
    }
    for x in [-w * 0.27, w * 0.27] {
        s = s.turned(
            v(x, top, 0.0),
            &[
                (0.09, 0.0),
                (0.02, 0.03),
                (0.035, 0.1),
                (0.014, 0.2),
                (0.03, 0.34),
            ],
            8,
            gold,
        );
        for k in [-0.17, 0.17] {
            s = s
                .pipe(
                    &[
                        (v(x, top + 0.2, 0.0), 0.012),
                        (v(x + k * 0.8, top + 0.2, 0.0), 0.012),
                        (v(x + k, top + 0.3, 0.0), 0.02),
                    ],
                    5,
                    gold,
                )
                .then(|s| candle(s, v(x + k, top + 0.3, 0.0), 0.15));
        }
        s = candle(s, v(x, top + 0.33, 0.0), 0.17);
    }
    s = fruit(s, v(0.0, top, 0.0));
    middle(("dining table", 160.0), bread(s, v(w * 0.13, top, 0.0)))
}

/// Low table with books and a cup, for the middle of a living room.
pub fn coffee_table(c: Rgb) -> Item {
    let mut s = round_legs(Shape::new(), (0.42, 0.2), 0.34, 0.032, c)
        .soft(
            v(0.0, 0.33, 0.0),
            v(1.05, 0.05, 0.58),
            0.02,
            wood(c.shade(1.12)),
        )
        .slab(v(0.0, 0.14, 0.0), v(0.86, 0.025, 0.42), wood(c));
    s = flowers(s, v(-0.32, 0.38, -0.05), p::WALL_SKY, p::DOOR_RED);
    s = mug(s, v(0.12, 0.38, 0.14), p::WALL_BUTTER);
    let pile = Shape::new()
        .brick(Vec3::ZERO, v(0.28, 0.035, 0.2), paint(p::WALL_NAVY))
        .with(
            &Shape::new()
                .brick(Vec3::ZERO, v(0.24, 0.03, 0.18), paint(p::WALL_CORAL))
                .0,
            v(0.0, 0.035, 0.0),
            0.3,
        );
    s = s.with(&pile.0, v(0.32, 0.38, -0.06), -0.2);
    middle(("coffee table", 18.0), books(s, (-0.3, 0.0), 0.153, 0.0, 3))
}

/// A woven rug with a border, rows of diamonds and fringes.
pub fn rug(w: f32, d: f32, c: Rgb) -> Item {
    let cream = p::TRIM_CREAM;
    let flat = |y: f32, (x, z): (f32, f32), inset: f32| {
        let (hx, hz) = (w * 0.5 - inset, d * 0.5 - inset);
        [
            v(x - hx, y, z + hz),
            v(x + hx, y, z + hz),
            v(x + hx, y, z - hz),
            v(x - hx, y, z - hz),
        ]
    };
    let none = (0.0, 0.0);
    let mut s = Shape::new()
        .soft(Vec3::ZERO, v(w, 0.018, d), 0.012, cloth(c))
        .panel(flat(0.021, none, 0.07), cloth(cream))
        .panel(flat(0.024, none, 0.1), cloth(c.shade(0.8)))
        .panel(flat(0.027, none, 0.2), cloth(cream))
        .panel(flat(0.03, none, 0.23), cloth(c.shade(1.1)));
    let diamond = |s: Shape, x: f32, z: f32, r: f32, y: f32, c: Rgb| {
        s.panel(
            [
                v(x - r, y, z),
                v(x, y, z + r),
                v(x + r, y, z),
                v(x, y, z - r),
            ],
            cloth(c),
        )
    };
    let (rows, cols) = (
        ((d - 0.5) / 0.42).max(1.0) as i32,
        ((w - 0.5) / 0.42).max(1.0) as i32,
    );
    for i in 0..cols {
        for j in 0..rows {
            let x = (i as f32 + 0.5 - cols as f32 * 0.5) * 0.42;
            let z = (j as f32 + 0.5 - rows as f32 * 0.5) * 0.42;
            let one = if (i + j) % 2 == 0 {
                cream
            } else {
                c.shade(0.72)
            };
            s = diamond(s, x, z, 0.17, 0.033, one);
            s = diamond(s, x, z, 0.085, 0.036, p::WALL_BUTTER);
        }
    }
    // Triangles along the dark border.
    let n = ((w - 0.3) / 0.2) as i32;
    for i in 0..n {
        let x = (i as f32 + 0.5 - n as f32 * 0.5) * 0.2;
        for z in [-1.0f32, 1.0] {
            let at = z * (d * 0.5 - 0.15);
            s = diamond(s, x, at, 0.036, 0.027, p::WALL_BUTTER);
        }
    }
    let n = (d / 0.09) as i32;
    for i in 0..n {
        let z = (i as f32 + 0.5 - n as f32 * 0.5) * 0.09;
        for x in [-1.0f32, 1.0] {
            let (a, b) = (x * w * 0.5, x * (w * 0.5 + 0.08));
            let q = [v(a.min(b), 0.008, z + 0.022), v(a.max(b), 0.008, z + 0.022)];
            let far = Vec3::Z * -0.044;
            s = s.panel([q[0], q[1], q[1] + far, q[0] + far], cloth(cream));
        }
    }
    middle(("rug", 5.0), s)
}

/// A cloth between two posts, with a cushion.
pub fn hammock(c: Rgb) -> Item {
    let post = pole(p::WOOD_LIGHT);
    let mut s = Shape::new();
    for x in [-1.0, 1.0] {
        s = s
            .rod(
                v(x * 1.05, 0.0, 0.0),
                v(x * 1.24, 1.42, 0.0),
                (0.055, 0.045),
                8,
                post,
            )
            .ball(v(x * 1.24, 1.43, 0.0), 0.06, post)
            .rod(
                v(x * 1.05, 0.05, -0.36),
                v(x * 1.05, 0.05, 0.36),
                (0.045, 0.045),
                6,
                post,
            );
        for z in [-0.1, 0.0, 0.1] {
            s = s.rod(
                v(x * 1.22, 1.26, 0.0),
                v(x * 1.08, 1.06, z),
                (0.01, 0.01),
                3,
                cloth(p::ROOT),
            );
        }
    }
    let at = |side: f32| {
        move |a: f32, b: f32| {
            let x = (a - 0.5) * 2.16 * side;
            let t = x / 1.08;
            let wide = 0.44 - 0.3 * t.powi(4);
            let z = wide * (1.0 - 2.0 * b);
            let bowl = 0.16 * (1.0 - t * t) * (z / 0.44).powi(2);
            v(x, 0.46 + 0.6 * t * t + bowl, z)
        }
    };
    let look = move |i: u32, _: u32| {
        cloth(if i.is_multiple_of(2) {
            c
        } else {
            p::TRIM_CREAM
        })
    };
    s = s
        .drape((12, 4), at(1.0), look)
        .drape((12, 4), at(-1.0), look);
    let pillow = Shape::new()
        .cushion(Vec3::ZERO, v(0.2, 0.08, 0.27), cloth(p::WALL_BUTTER))
        .tilt(0.0, 0.0, -0.45);
    middle(
        ("hammock", 20.0),
        s.with(&pillow.0, v(-0.66, 0.78, 0.0), 0.0),
    )
}
