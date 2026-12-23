//! Small things that make a room look lived in: books, cups, candles, handles and the like. Each
//! function adds one to a shape.

use glam::Vec3;
use mole_art::house::kit::noise;
use mole_art::palette::{self as p, Rgb};

use crate::shape::{Shape, cloth, glow, grit, leaves, paint, pole, shiny, v, wood};

pub const BOOKS: [Rgb; 7] = [
    p::DOOR_RED,
    p::WALL_BUTTER,
    p::WALL_TEAL,
    p::WALL_LILAC,
    p::WALL_CORAL,
    p::WALL_NAVY,
    p::HEDGE,
];

/// Books in a row on a shelf, from `x0` to `x1`. Some lean, some lie, and some are missing.
pub fn books(mut s: Shape, (x0, x1): (f32, f32), y: f32, z: f32, seed: i32) -> Shape {
    let mut x = x0;
    let mut k = seed * 13;
    while x < x1 - 0.09 {
        let n = |i: i32| noise(7, k, seed + i);
        let c = BOOKS[(n(1) * 6.99) as usize].shade(0.86 + 0.24 * n(2));
        if n(3) > 0.88 && x < x1 - 0.32 {
            // A pile on its side.
            let mut at = y;
            for i in 0..3 {
                let c = BOOKS[(k as usize + i) % BOOKS.len()];
                let w = 0.27 - 0.025 * i as f32;
                s = s.brick(v(x + 0.15, at, z), v(w, 0.055, 0.2), paint(c));
                at += 0.055;
            }
            x += 0.32;
        } else {
            let (w, h) = (0.05 + 0.055 * n(4), 0.24 + 0.13 * n(5));
            s = s.brick(v(x + w * 0.5, y, z), v(w, h, 0.19 + 0.04 * n(6)), paint(c));
            if n(7) > 0.45 {
                // A band across the back of the book.
                let at = v(x + w * 0.5, y + h * 0.76, z + 0.117);
                s = s.face(at, w * 0.9, 0.03, paint(p::MONEY));
            }
            x += w + 0.006;
            if n(8) > 0.9 {
                x += 0.1;
            }
        }
        k += 1;
    }
    s
}

/// Jar with a lid and a label.
pub fn jar(s: Shape, at: Vec3, h: f32, c: Rgb) -> Shape {
    let r = 0.075;
    s.turned(
        at,
        &[(r, 0.0), (r, h * 0.76), (r * 0.72, h * 0.88)],
        7,
        shiny(c),
    )
    .turned(
        at + Vec3::Y * h * 0.86,
        &[(r * 0.86, 0.0), (r * 0.86, 0.04), (0.0, 0.045)],
        7,
        cloth(p::TRIM_CREAM),
    )
    .face(at + v(0.0, h * 0.4, r + 0.002), 0.08, 0.07, paint(p::PAPER))
}

pub fn knob(s: Shape, at: Vec3, r: f32) -> Shape {
    s.ball(at, r, shiny(p::MONEY))
}

/// Bent handle that hangs between two points on a door.
pub fn handle(s: Shape, a: Vec3, b: Vec3) -> Shape {
    let out = Vec3::Z * 0.045;
    let along = (b - a).normalize() * 0.035;
    s.pipe(
        &[
            (a, 0.012),
            (a + out + along, 0.014),
            (b + out - along, 0.014),
            (b, 0.012),
        ],
        5,
        shiny(p::METAL),
    )
}

pub fn mug(s: Shape, at: Vec3, c: Rgb) -> Shape {
    let (r, h) = (0.05, 0.1);
    s.turned(
        at,
        &[(r * 0.9, 0.0), (r, h), (r * 0.82, h), (r * 0.8, h * 0.8)],
        8,
        shiny(c),
    )
    .disc(at + Vec3::Y * h * 0.8, r * 0.82, 8, paint(p::SOIL_MUD))
    .pipe(
        &[
            (at + v(r * 0.9, h * 0.82, 0.0), 0.008),
            (at + v(r * 1.75, h * 0.72, 0.0), 0.009),
            (at + v(r * 1.75, h * 0.32, 0.0), 0.009),
            (at + v(r * 0.9, h * 0.18, 0.0), 0.008),
        ],
        4,
        shiny(c),
    )
}

pub fn plate(s: Shape, at: Vec3, r: f32, c: Rgb) -> Shape {
    s.turned(
        at,
        &[(r * 0.6, 0.0), (r, 0.022), (r * 0.7, 0.012), (0.0, 0.01)],
        10,
        shiny(c),
    )
}

/// Bowl of apples, oranges and a banana.
pub fn fruit(s: Shape, at: Vec3) -> Shape {
    let mut s = s.turned(
        at,
        &[(0.08, 0.0), (0.17, 0.08), (0.155, 0.08), (0.05, 0.02)],
        10,
        shiny(p::WALL_TEAL),
    );
    for (i, (x, z, c)) in [
        (-0.07, 0.03, p::DOOR_RED),
        (0.06, 0.06, p::PIPE_COPPER),
        (0.03, -0.07, p::GRASS_TIP),
        (0.0, 0.0, p::DOOR_RED),
    ]
    .into_iter()
    .enumerate()
    {
        let up = if i == 3 { 0.14 } else { 0.08 };
        s = s.ball(at + v(x, up, z), 0.053, paint(c));
    }
    s.pipe(
        &[
            (at + v(-0.12, 0.13, -0.06), 0.008),
            (at + v(-0.06, 0.17, -0.02), 0.022),
            (at + v(0.02, 0.18, -0.03), 0.022),
            (at + v(0.09, 0.14, -0.06), 0.006),
        ],
        5,
        paint(p::MONEY),
    )
}

/// Vase with flowers.
pub fn flowers(s: Shape, at: Vec3, vase: Rgb, petals: Rgb) -> Shape {
    let mut s = s.turned(
        at,
        &[
            (0.045, 0.0),
            (0.08, 0.08),
            (0.035, 0.17),
            (0.05, 0.21),
            (0.0, 0.19),
        ],
        8,
        shiny(vase),
    );
    for i in 0..5 {
        let a = i as f32 * 2.4;
        let k = if i == 0 { 0.0 } else { 0.1 };
        let head = at + v(a.cos() * k, 0.36 - 0.35 * k + 0.02 * i as f32, a.sin() * k);
        s = s
            .rod(
                at + Vec3::Y * 0.18,
                head,
                (0.007, 0.006),
                3,
                leaves(p::HEDGE),
            )
            .blob(head, v(0.05, 0.035, 0.05), cloth(petals))
            .ball(head + Vec3::Y * 0.03, 0.018, paint(p::MONEY));
    }
    s
}

/// Candle with a flame.
pub fn candle(s: Shape, at: Vec3, h: f32) -> Shape {
    s.rod(at, at + Vec3::Y * h, (0.022, 0.02), 6, paint(p::TRIM_CREAM))
        .disc(at + Vec3::Y * h, 0.02, 6, paint(p::TRIM_CREAM))
        .turned(
            at + Vec3::Y * (h + 0.005),
            &[(0.0, 0.0), (0.017, 0.022), (0.0, 0.07)],
            5,
            glow(p::WINDOW_GLOW),
        )
}

/// Little framed photo that stands on a leg.
pub fn photo(s: Shape, at: Vec3, c: Rgb) -> Shape {
    let one = Shape::new()
        .border(v(0.0, 0.1, 0.0), (0.11, 0.14), 0.022, shiny(p::MONEY))
        .face(v(0.0, 0.1, 0.002), 0.11, 0.14, paint(c))
        .ball(v(0.0, 0.11, 0.0), 0.03, paint(p::SKIN_PEACH))
        .stick(
            v(0.0, 0.14, 0.0),
            v(0.0, 0.0, -0.08),
            0.02,
            1.0,
            wood(p::WOOD_DARK),
        )
        .tilt(-0.16, 0.0, 0.0);
    s.with(&one.0, at, 0.15)
}

/// Alarm clock with two bells.
pub fn alarm(s: Shape, at: Vec3) -> Shape {
    let red = shiny(p::DOOR_RED);
    let mut one = Shape::new()
        .turned(
            Vec3::ZERO,
            &[(0.07, -0.04), (0.075, 0.04), (0.06, 0.042), (0.0, 0.03)],
            10,
            red,
        )
        .tilt(std::f32::consts::FRAC_PI_2, 0.0, 0.0)
        .shift(v(0.0, 0.085, 0.0))
        .with(
            &Shape::new()
                .turned(
                    Vec3::ZERO,
                    &[(0.06, 0.0), (0.0, 0.001)],
                    10,
                    paint(p::PAPER),
                )
                .tilt(std::f32::consts::FRAC_PI_2, 0.0, 0.0)
                .0,
            v(0.0, 0.085, 0.036),
            0.0,
        )
        .slab(v(0.0, 0.102, 0.04), v(0.01, 0.04, 0.004), paint(p::INK))
        .slab(v(0.012, 0.085, 0.04), v(0.032, 0.01, 0.004), paint(p::INK));
    for x in [-0.04, 0.04] {
        one = one.ball(v(x, 0.165, 0.0), 0.026, shiny(p::MONEY)).stick(
            v(x * 0.9, 0.03, 0.0),
            v(x * 1.4, 0.0, 0.0),
            0.016,
            1.0,
            red,
        );
    }
    s.with(&one.0, at, 0.0)
}

pub fn bottle(s: Shape, at: Vec3, h: f32, c: Rgb) -> Shape {
    let r = h * 0.15;
    s.turned(
        at,
        &[
            (r, 0.0),
            (r, h * 0.55),
            (r * 0.4, h * 0.74),
            (r * 0.42, h),
            (0.0, h),
        ],
        8,
        shiny(c),
    )
    .turned(
        at,
        &[(r * 1.03, h * 0.16), (r * 1.03, h * 0.42)],
        8,
        paint(p::PAPER),
    )
}

/// Pan with a long handle.
pub fn pan(s: Shape, at: Vec3, r: f32, c: Rgb) -> Shape {
    s.turned(
        at,
        &[
            (r * 0.8, 0.0),
            (r, 0.06),
            (r * 0.92, 0.06),
            (r * 0.76, 0.012),
            (0.0, 0.012),
        ],
        10,
        shiny(c),
    )
    .rod(
        at + v(r * 0.7, 0.045, r * 0.7),
        at + v(r * 1.9, 0.08, r * 1.7),
        (0.014, 0.02),
        5,
        paint(p::CABLE_BLACK),
    )
}

/// Pot with a lid and two ears.
pub fn pot(s: Shape, at: Vec3, r: f32, c: Rgb) -> Shape {
    let h = r * 1.1;
    let mut s = s
        .turned(
            at,
            &[(r * 0.94, 0.0), (r, h), (r * 1.06, h + 0.01)],
            10,
            shiny(c),
        )
        .turned(
            at + Vec3::Y * h,
            &[(r * 1.06, 0.01), (r * 0.6, 0.05), (0.0, 0.065)],
            10,
            shiny(c.shade(1.15)),
        );
    for x in [-1.0, 1.0] {
        s = s.slab(
            at + v(x * r * 1.14, h * 0.75, 0.0),
            v(r * 0.34, 0.025, 0.09),
            paint(p::CABLE_BLACK),
        );
    }
    s.ball(at + Vec3::Y * (h + 0.085), 0.03, paint(p::CABLE_BLACK))
}

/// Round loaf on a board, with a knife.
pub fn bread(s: Shape, at: Vec3) -> Shape {
    s.soft(at, v(0.42, 0.03, 0.24), 0.012, wood(p::WOOD_DARK))
        .blob(
            at + v(-0.04, 0.075, 0.0),
            v(0.14, 0.075, 0.09),
            grit(p::WALL_HONEY),
        )
        .slab(
            at + v(0.17, 0.036, 0.0),
            v(0.028, 0.008, 0.2),
            shiny(p::METAL),
        )
        .slab(
            at + v(0.17, 0.042, 0.14),
            v(0.032, 0.02, 0.1),
            wood(p::BOOT),
        )
}

/// Turned legs with little feet, `x` and `z` from the middle, up to `top`.
pub fn round_legs(mut s: Shape, (x, z): (f32, f32), top: f32, r: f32, c: Rgb) -> Shape {
    for (i, k) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (foot, high) = (v(i * x * 1.06, 0.0, k * z * 1.06), v(i * x, top, k * z));
        s = s.rod(foot, high, (r * 0.62, r), 6, pole(c));
    }
    s
}
