//! Beds, wardrobes and what stands beside them.

use glam::Vec3;
use wars_art::house::kit::noise;
use wars_art::mesh::Surface;
use wars_art::palette::{self as p, Rgb};

use super::small::{alarm, books, handle, knob, photo, round_legs};
use super::{Item, middle, wall};
use crate::shape::{Shape, cloth, glow, paint, pole, shiny, v, wood};

/// A quilt of patches that hangs over the sides. It lies on `y` and reaches from `z0` to `z1`.
fn quilt(s: Shape, w: f32, y: f32, (z0, z1): (f32, f32), c: Rgb) -> Shape {
    let (nu, nv) = (10, 9);
    let hang = 0.2;
    let across = w + 2.0 * hang;
    let at = move |a: f32, b: f32| {
        let x = (a - 0.5) * across;
        let puff = |k: f32| (k * std::f32::consts::PI).sin().abs();
        let soft = 0.035 * (puff(a * nu as f32 * 0.5) * puff(b * nv as f32 * 0.5)).sqrt();
        let over = (x.abs() - w * 0.5).max(0.0);
        let wave = 0.018 * (b * 21.0).sin() * (over / hang);
        let round = (over / 0.06).min(1.0);
        let out = x.clamp(-w * 0.5, w * 0.5) + x.signum() * (0.05 * round + wave);
        v(
            out + soft * 0.3 * round * x.signum(),
            y + soft * (1.0 - round) + 0.05 * (1.0 - round) - (over - 0.06).max(0.0) * 1.3,
            z1 + (z0 - z1) * b,
        )
    };
    let patches = [
        c,
        c.mix(p::TRIM_CREAM, 0.72),
        c.shade(0.82),
        c.mix(p::WALL_BUTTER, 0.5),
    ];
    s.drape((nu, nv), at, move |i, j| {
        let (i, j) = (i.div_ceil(2), j.div_ceil(2));
        cloth(patches[((i + 2 * j) % 4) as usize])
    })
    // The front edge and a turned-down sheet.
    .drape(
        (6, 1),
        move |a, b| {
            let x = (a - 0.5) * (w + 0.1);
            v(x, y - 0.12 + b * 0.17, z1 + 0.012 * (1.0 - b))
        },
        move |_, _| cloth(c),
    )
    .drape(
        (8, 2),
        move |a, b| {
            let x = (a - 0.5) * (w + 0.13);
            let side = ((x.abs() - w * 0.5) / 0.06).clamp(0.0, 1.0);
            let up = 0.085 - 0.09 * side + 0.012 * (b * std::f32::consts::PI).sin();
            v(x, y + up, z0 + 0.2 - 0.26 * b)
        },
        |_, _| cloth(p::CLOUD),
    )
}

/// Head or foot of a bed: posts with balls and a board with a bow on top.
fn board(s: Shape, w: f32, z: f32, h: f32, c: Rgb) -> Shape {
    let look = wood(c);
    let mut s = s;
    for x in [-w * 0.5, w * 0.5] {
        s = s
            .rod(v(x, 0.0, z), v(x, h, z), (0.05, 0.042), 7, pole(c))
            .ball(v(x, h + 0.035, z), 0.06, pole(c));
    }
    let arch = |x: f32| h * 0.92 + h * 0.2 * (1.0 - (2.0 * x / w).powi(2));
    const N: u32 = 6;
    let side = |sign: f32| {
        move |a: f32, b: f32| {
            let x = (a - 0.5) * w * sign;
            v(x, 0.22 + b * (arch(x) - 0.22), z + sign * 0.028)
        }
    };
    let along = move |a: f32, b: f32| {
        let x = (a - 0.5) * w;
        v(x, arch(x) + 0.012, z + 0.045 * (1.0 - 2.0 * b))
    };
    s = s
        .drape((N, 1), side(1.0), |_, _| look)
        .drape((N, 1), side(-1.0), |_, _| look)
        .drape((N, 1), along, |_, _| wood(c.shade(1.15)));
    // Two sunk panels.
    for x in [-w * 0.24, w * 0.24] {
        s = s.raised(
            v(x, h * 0.62, z + 0.028),
            w * 0.4,
            h * 0.4,
            0.016,
            wood(c.shade(1.12)),
        );
    }
    s
}

pub fn bed(w: f32, c: Rgb) -> Item {
    let dark = p::WOOD_DARK;
    let l = 2.0;
    let mut s = Shape::new()
        .then(|s| board(s, w + 0.06, -l * 0.5, 0.98, dark))
        .then(|s| board(s, w + 0.06, l * 0.5, 0.5, dark))
        .on(v(0.0, 0.18, 0.0), v(w, 0.16, l - 0.06), wood(dark))
        .soft(
            v(0.0, 0.32, 0.0),
            v(w * 0.98, 0.24, l * 0.95),
            0.07,
            cloth(p::CLOUD),
        )
        .then(|s| quilt(s, w * 0.98, 0.56, (-0.34, l * 0.46), c));
    let pillows: &[f32] = if w < 1.3 { &[0.0] } else { &[-0.24, 0.24] };
    for (i, x) in pillows.iter().enumerate() {
        let one = Shape::new()
            .cushion(Vec3::ZERO, v(0.3, 0.085, 0.2), cloth(p::EYE_WHITE))
            .tilt(0.32, 0.12 - 0.2 * i as f32, 0.0);
        s = s.with(&one.0, v(x * w, 0.66, -l * 0.36), 0.0);
    }
    // A bear that lives here, tucked in.
    let fur = cloth(p::WALL_HONEY.shade(0.85));
    let at = v(if w < 1.3 { 0.2 } else { 0.0 }, 0.72, -0.4);
    s = s
        .ball(at + v(0.0, 0.05, 0.0), 0.085, fur)
        .ball(at + v(0.0, 0.17, -0.02), 0.07, fur)
        .ball(at + v(0.0, 0.155, 0.045), 0.032, cloth(p::ROOT));
    for x in [-1.0, 1.0] {
        s = s
            .ball(at + v(x * 0.055, 0.225, -0.02), 0.028, fur)
            .ball(at + v(x * 0.027, 0.185, 0.042), 0.011, paint(p::INK))
            .blob(at + v(x * 0.09, 0.07, 0.03), v(0.03, 0.05, 0.03), fur);
    }
    wall(("bed", 70.0), s)
}

/// Little cupboard beside a bed, with a lamp, a book and an alarm clock.
pub fn nightstand(c: Rgb) -> Item {
    let mut s = round_legs(Shape::new(), (0.17, 0.14), 0.16, 0.03, p::WOOD_DARK)
        .on(v(0.0, 0.14, 0.0), v(0.44, 0.38, 0.38), wood(c))
        .soft(
            v(0.0, 0.52, 0.0),
            v(0.5, 0.045, 0.44),
            0.018,
            wood(c.shade(1.12)),
        );
    for y in [0.42, 0.24] {
        s = s
            .raised(v(0.0, y, 0.19), 0.38, 0.15, 0.014, wood(c.shade(1.15)))
            .then(|s| knob(s, v(0.0, y, 0.22), 0.022));
    }
    s = s
        .turned(
            v(-0.1, 0.565, -0.06),
            &[(0.07, 0.0), (0.03, 0.03), (0.045, 0.09), (0.015, 0.17)],
            8,
            shiny(p::WALL_TEAL),
        )
        .turned(
            v(-0.1, 0.72, -0.06),
            &[(0.14, 0.0), (0.075, 0.17)],
            10,
            glow(p::WINDOW_GLOW),
        )
        .brick(
            v(0.1, 0.565, -0.06),
            v(0.16, 0.035, 0.22),
            paint(p::DOOR_RED),
        )
        .brick(v(0.11, 0.6, -0.05), v(0.14, 0.03, 0.2), paint(p::WALL_NAVY));
    wall(("nightstand", 12.0), alarm(s, v(0.1, 0.565, 0.13)))
}

/// Two beds, one above the other, with a ladder.
pub fn bunk(c: Rgb, other: Rgb) -> Item {
    let light = p::WOOD_LIGHT;
    let post = pole(light);
    let mut s = Shape::new();
    for (x, z) in [(-0.98, -0.44), (0.98, -0.44), (-0.98, 0.44), (0.98, 0.44)] {
        s = s
            .rod(v(x, 0.0, z), v(x, 1.92, z), (0.052, 0.046), 7, post)
            .ball(v(x, 1.95, z), 0.06, post);
    }
    for (y, c) in [(0.28, c), (1.22, other)] {
        s = s.on(v(0.0, y, 0.0), v(1.94, 0.13, 0.88), wood(light)).soft(
            v(0.0, y + 0.12, 0.0),
            v(1.86, 0.15, 0.82),
            0.05,
            cloth(p::CLOUD),
        );
        // The quilt lies along X here, so it is built turned.
        let cover = quilt(Shape::new(), 0.8, 0.0, (-0.56, 0.86), c);
        s = s.with(&cover.0, v(0.0, y + 0.25, 0.0), std::f32::consts::FRAC_PI_2);
        let pillow = Shape::new()
            .cushion(Vec3::ZERO, v(0.17, 0.075, 0.28), cloth(p::EYE_WHITE))
            .tilt(0.0, 0.1, -0.2);
        s = s.with(&pillow.0, v(-0.74, y + 0.34, 0.0), 0.0);
        for x in [-0.98, 0.98] {
            for up in [0.32, 0.5] {
                s = s.rod(
                    v(x, y + up, -0.44),
                    v(x, y + up, 0.44),
                    (0.022, 0.022),
                    5,
                    post,
                );
            }
        }
    }
    // A rail, so that nobody rolls out of the upper bed.
    s = s.rod(
        v(-0.98, 1.68, 0.44),
        v(0.3, 1.68, 0.44),
        (0.026, 0.026),
        6,
        post,
    );
    for x in [-0.5, -0.1, 0.3] {
        s = s.rod(v(x, 1.3, 0.44), v(x, 1.68, 0.44), (0.02, 0.02), 5, post);
    }
    for x in [0.42, 0.8] {
        s = s.rod(v(x, 0.0, 0.68), v(x, 1.72, 0.49), (0.03, 0.026), 6, post);
    }
    for i in 0..5 {
        let y = 0.24 + i as f32 * 0.29;
        let z = 0.68 - y * 0.11;
        s = s.rod(v(0.42, y, z), v(0.8, y, z), (0.022, 0.022), 5, post);
    }
    wall(("bunk bed", 80.0), s)
}

/// A bed with posts, a roof and curtains.
pub fn four_poster(c: Rgb) -> Item {
    let gold = shiny(p::MONEY);
    let mut s = Shape(bed(1.7, c).mesh);
    let wide = 0.94;
    for (x, z) in [(-wide, -1.04), (wide, -1.04), (-wide, 1.04), (wide, 1.04)] {
        s = s
            .turned(
                v(x, 0.0, z),
                &[
                    (0.07, 0.0),
                    (0.07, 0.5),
                    (0.04, 0.58),
                    (0.055, 0.9),
                    (0.034, 1.6),
                    (0.045, 2.05),
                ],
                7,
                pole(p::WOOD_DARK),
            )
            .ball(v(x, 2.34, z), 0.075, gold);
    }
    s = s.on(v(0.0, 2.05, 0.0), v(2.08, 0.18, 2.28), wood(p::WOOD_DARK));
    // A wavy edge of cloth all around, and curtains tied to the two posts at the head.
    let (hx, hz) = (1.05, 1.15);
    for (yaw, half, out) in [
        (0.0, hx, hz),
        (std::f32::consts::FRAC_PI_2, hz, hx),
        (-std::f32::consts::FRAC_PI_2, hz, hx),
    ] {
        let edge = Shape::new().drape(
            (12, 1),
            |a, b| {
                let wave = (a * 6.0 * std::f32::consts::PI).sin().abs();
                v(
                    (a - 0.5) * 2.0 * half,
                    2.12 - (1.0 - b) * (0.12 + 0.13 * wave),
                    out + 0.012,
                )
            },
            |_, _| cloth(c),
        );
        s = s.with(&edge.0, Vec3::ZERO, yaw);
    }
    for x in [-1.0f32, 1.0] {
        let hang = curtain(0.62, 1.86, cloth(c.shade(0.86)), Some(0.45));
        s = s.with(
            &hang.0,
            v(x * wide, 0.18, -0.74),
            x * std::f32::consts::FRAC_PI_2,
        );
    }
    wall(("four-poster bed", 130.0), s)
}

/// Hanging cloth with folds, `w` wide and `h` high, seen from both sides. `tie` is the height,
/// from 0 to 1, where a band draws it together.
pub fn curtain(w: f32, h: f32, s: Surface, tie: Option<f32>) -> Shape {
    let at = move |a: f32, b: f32| {
        let folds = (w / 0.16).round().max(3.0);
        let narrow = tie.map_or(1.0, |t| {
            let d = ((b - t) / if b > t { 0.5 } else { 0.32 }).abs().min(1.0);
            0.34 + 0.66 * d * d * (3.0 - 2.0 * d)
        });
        let deep = 0.032 * narrow.sqrt();
        v(
            (a - 0.5) * w * narrow,
            b * h,
            deep * (a * folds * std::f32::consts::TAU).cos(),
        )
    };
    let n = ((w / 0.16).round().max(3.0) * 3.0) as u32;
    let rows = if tie.is_some() { 4 } else { 1 };
    let mut out = Shape::new().drape((n, rows), at, |_, _| s).drape(
        (n, rows),
        |a, b| at(1.0 - a, b) - Vec3::Z * 0.004,
        |_, _| s,
    );
    if let Some(t) = tie {
        out = out.on(
            v(0.0, t * h - 0.03, 0.0),
            v(w * 0.38, 0.06, 0.1),
            shiny(p::MONEY),
        );
    }
    out
}

pub fn wardrobe(c: Rgb) -> Item {
    let light = wood(c.shade(1.14));
    let mut s = round_legs(Shape::new(), (0.48, 0.2), 0.12, 0.05, p::WOOD_DARK)
        .on(v(0.0, 0.1, 0.0), v(1.14, 0.3, 0.56), wood(c.shade(0.92)))
        .on(v(0.0, 0.4, 0.0), v(1.08, 1.44, 0.53), wood(c))
        .tub(
            v(0.0, 1.82, 0.0),
            v(1.12, 0.12, 0.57),
            1.1,
            wood(c.shade(0.85)),
        )
        .raised(v(0.0, 0.25, 0.28), 1.0, 0.2, 0.018, light);
    for x in [-1.0, 1.0] {
        s = s
            .raised(v(x * 0.265, 1.42, 0.265), 0.46, 0.72, 0.022, light)
            .raised(v(x * 0.265, 0.72, 0.265), 0.46, 0.56, 0.022, light)
            .raised(
                v(x * 0.265, 1.42, 0.287),
                0.32,
                0.56,
                0.014,
                wood(c.shade(1.26)),
            )
            .raised(
                v(x * 0.265, 0.72, 0.287),
                0.32,
                0.4,
                0.014,
                wood(c.shade(1.26)),
            )
            .then(|s| handle(s, v(x * 0.06, 1.0, 0.28), v(x * 0.06, 1.16, 0.28)))
            .then(|s| knob(s, v(x * 0.27, 0.25, 0.31), 0.026));
    }
    // A suitcase and a hat box on top.
    s = s
        .soft(
            v(-0.2, 1.94, 0.0),
            v(0.58, 0.2, 0.36),
            0.04,
            cloth(p::ROOF_PLUM),
        )
        .turned(
            v(0.32, 1.94, 0.0),
            &[
                (0.17, 0.0),
                (0.17, 0.13),
                (0.185, 0.13),
                (0.185, 0.19),
                (0.0, 0.2),
            ],
            10,
            paint(p::WALL_ROSE.mix(p::PAPER, 0.3)),
        );
    for x in [-0.36, -0.04] {
        s = s.on(v(x, 1.94, 0.0), v(0.045, 0.208, 0.372), wood(p::ROOT));
    }
    wall(("wardrobe", 75.0), s)
}

/// Chest of drawers with a mirror on top.
pub fn dresser(c: Rgb) -> Item {
    let light = wood(c.shade(1.14));
    let mut s = round_legs(Shape::new(), (0.44, 0.17), 0.14, 0.04, p::WOOD_DARK)
        .on(v(0.0, 0.12, 0.0), v(1.02, 0.7, 0.44), wood(c))
        .soft(
            v(0.0, 0.82, 0.0),
            v(1.1, 0.045, 0.5),
            0.018,
            wood(c.shade(0.85)),
        );
    for row in 0..3 {
        let y = 0.24 + row as f32 * 0.225;
        for x in [-0.25, 0.25] {
            s = s
                .raised(v(x, y, 0.22), 0.46, 0.19, 0.016, light)
                .then(|s| knob(s, v(x, y, 0.25), 0.022));
        }
    }
    // A sock looks out of a drawer.
    s = s
        .blob(v(0.1, 0.57, 0.26), v(0.05, 0.03, 0.03), cloth(p::DOOR_RED))
        .with(&mirror(0.27, 0.36).0, v(0.0, 1.36, -0.15), 0.0);
    for x in [-0.24, 0.24] {
        s = s.rod(
            v(x, 0.86, -0.18),
            v(x * 0.86, 1.12, -0.18),
            (0.022, 0.018),
            5,
            pole(c),
        );
    }
    s = photo(s, v(-0.4, 0.865, 0.08), p::WALL_SKY);
    s = super::small::flowers(s, v(0.4, 0.865, 0.0), p::WALL_BUTTER, p::BLOSSOM);
    wall(
        ("dresser", 60.0),
        s.turned(
            v(0.12, 0.865, 0.12),
            &[
                (0.035, 0.0),
                (0.045, 0.05),
                (0.012, 0.07),
                (0.03, 0.1),
                (0.0, 0.11),
            ],
            7,
            shiny(p::WALL_LILAC),
        ),
    )
}

/// Oval mirror around its middle, that faces +Z.
pub fn mirror(rx: f32, ry: f32) -> Shape {
    let flat = std::f32::consts::FRAC_PI_2;
    let glass = p::WINDOW_GLASS.mix(p::EYE_WHITE, 0.35);
    let mut s = Shape::new()
        .turned(
            Vec3::ZERO,
            &[(1.0, 0.0), (0.98, 0.028), (0.9, 0.034), (0.84, 0.016)],
            20,
            shiny(p::MONEY),
        )
        .turned(Vec3::ZERO, &[(0.85, 0.017), (0.0, 0.018)], 20, paint(glass))
        // The back.
        .turned(
            Vec3::ZERO,
            &[(0.0, -0.001), (1.0, 0.0)],
            20,
            wood(p::WOOD_DARK),
        )
        .tilt(flat, 0.0, 0.0);
    // Two light streaks, as on a drawn mirror.
    let bright = paint(glass.mix(p::EYE_WHITE, 0.6));
    for (x, w) in [(-0.3, 0.2), (0.0, 0.08)] {
        let z = 0.022;
        s = s.panel(
            [
                v(x - 0.25, -0.45, z),
                v(x - 0.25 + w, -0.45, z),
                v(x + 0.25 + w, 0.45, z),
                v(x + 0.25, 0.45, z),
            ],
            bright,
        );
    }
    s.bend(|q| v(q.x * rx, q.y * ry, q.z))
}

/// Desk with a lamp, papers and a chair.
pub fn desk(c: Rgb) -> Item {
    let light = wood(c.shade(1.14));
    let mut s = Shape::new()
        .soft(
            v(0.0, 0.72, 0.0),
            v(1.3, 0.05, 0.62),
            0.02,
            wood(c.shade(1.1)),
        )
        .on(v(0.42, 0.06, 0.0), v(0.4, 0.66, 0.54), wood(c))
        .on(v(-0.58, 0.0, 0.0), v(0.06, 0.72, 0.5), wood(c));
    for y in [0.2, 0.4, 0.6] {
        s = s
            .raised(v(0.42, y, 0.27), 0.34, 0.17, 0.014, light)
            .then(|s| knob(s, v(0.42, y, 0.295), 0.02));
    }
    for i in 0..4 {
        let at = v(-0.1 + 0.02 * i as f32, 0.772 + 0.004 * i as f32, 0.08);
        let sheet = Shape::new().slab(Vec3::ZERO, v(0.2, 0.003, 0.28), paint(p::PAPER));
        s = s.with(&sheet.0, at, 0.3 * noise(5, i, 2) - 0.1);
    }
    let green = shiny(p::HEDGE);
    s = s
        .drum(v(-0.45, 0.77, -0.12), 0.08, 0.03, 9, green)
        .pipe(
            &[
                (v(-0.45, 0.79, -0.12), 0.012),
                (v(-0.5, 0.98, -0.16), 0.012),
                (v(-0.3, 1.12, -0.04), 0.012),
            ],
            5,
            shiny(p::METAL),
        )
        .turned(
            v(-0.28, 1.02, -0.03),
            &[(0.1, 0.0), (0.05, 0.1), (0.0, 0.12)],
            9,
            green,
        )
        .ball(v(-0.28, 1.03, -0.03), 0.045, glow(p::WINDOW_GLOW));
    s = books(s, (0.3, 0.62), 0.77, -0.16, 5);
    s = super::small::mug(s, v(0.14, 0.77, -0.1), p::WALL_CORAL);
    let chair = super::seats::chair(p::WOOD_LIGHT, p::WALL_CORAL);
    wall(
        ("desk", 45.0),
        s.with(&chair.0, v(-0.08, 0.0, 0.6), std::f32::consts::PI + 0.35),
    )
}

/// Toys on the floor: a ball, blocks and a wooden train.
pub fn toys() -> Item {
    let mut s = Shape::new()
        .ball(v(-0.36, 0.14, 0.12), 0.14, shiny(p::DOOR_RED))
        .turned(
            v(-0.36, 0.105, 0.12),
            &[(0.139, 0.0), (0.143, 0.035), (0.139, 0.07)],
            12,
            shiny(p::EYE_WHITE),
        );
    for (i, (x, y, z)) in [(0.02, 0.0, -0.14), (0.16, 0.0, -0.12), (0.08, 0.11, -0.13)]
        .into_iter()
        .enumerate()
    {
        let c = [p::WALL_SKY, p::MONEY, p::GRASS][i];
        let block = Shape::new().soft(Vec3::ZERO, Vec3::splat(0.11), 0.012, paint(c));
        s = s.with(&block.0, v(x, y, z), 0.3 * i as f32);
    }
    for (i, x) in [0.02, 0.23, 0.42].into_iter().enumerate() {
        let c = [p::DOOR_RED, p::WALL_BUTTER, p::WALL_TEAL][i];
        s = s.soft(v(x, 0.035, 0.18), v(0.16, 0.08, 0.1), 0.02, paint(c));
        if i == 0 {
            s = s
                .soft(
                    v(x + 0.045, 0.11, 0.18),
                    v(0.07, 0.08, 0.09),
                    0.015,
                    paint(p::WALL_NAVY),
                )
                .drum(v(x - 0.045, 0.11, 0.18), 0.02, 0.06, 6, paint(p::INK));
        }
        for (dx, dz) in [(-0.05, 1.0), (0.05, 1.0), (-0.05, -1.0), (0.05, -1.0)] {
            let wheel = Shape::new()
                .turned(
                    Vec3::ZERO,
                    &[(0.032, -0.014), (0.032, 0.008), (0.0, 0.01)],
                    8,
                    paint(p::MONEY),
                )
                .tilt(std::f32::consts::FRAC_PI_2 * dz, 0.0, 0.0);
            s = s.with(&wheel.0, v(x + dx, 0.032, 0.18 + 0.055 * dz), 0.0);
        }
    }
    middle(("toys", 8.0), s)
}
