//! What the owners of the ten houses do all day when they do not fight: fish, surf, train, paint,
//! sew and collect cups.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::Vec3;
use wars_art::palette as p;
use wars_art::palette::Rgb;

use super::{Item, ceiling, middle, wall};
use crate::shape::{Shape, cloth, glow, leaves, paint, pole, shiny, v, wood};

const COLOURS: [Rgb; 5] = [
    p::DOOR_RED,
    p::WALL_BUTTER,
    p::WALL_TEAL,
    p::BLOSSOM,
    p::WALL_NAVY,
];

/// Fishing rods in a rack, with a net and a basket.
pub fn rods() -> Item {
    let dark = wood(p::WOOD_DARK);
    let mut s = Shape::new()
        .on(v(0.0, 0.0, 0.0), v(1.1, 0.14, 0.34), dark)
        .slab(v(0.0, 1.25, -0.14), v(1.1, 0.12, 0.06), dark);
    for x in [-0.5, 0.5] {
        s = s.slab(v(x, 0.7, -0.15), v(0.09, 1.3, 0.05), pole(p::WOOD_DARK));
    }
    for (i, c) in COLOURS.into_iter().take(4).enumerate() {
        let i = i as f32;
        let x = -0.36 + 0.2 * i;
        let (foot, top) = (v(x, 0.14, 0.05), v(x + 0.05, 1.85 + 0.05 * i, -0.1));
        s = s
            .rod(foot, foot.lerp(top, 0.25), (0.026, 0.02), 6, pole(p::ROOT))
            .rod(foot.lerp(top, 0.25), top, (0.014, 0.005), 5, shiny(c))
            .slab(
                foot.lerp(top, 0.3) + v(0.0, 0.0, 0.05),
                v(0.05, 0.1, 0.08),
                shiny(p::METAL),
            );
    }
    // The net: a hoop with a bag.
    let hoop: Vec<(Vec3, f32)> = (0..9)
        .map(|i| {
            let a = TAU * i as f32 / 8.0;
            (v(0.46 + 0.17 * a.cos(), 1.5 + 0.2 * a.sin(), 0.02), 0.014)
        })
        .collect();
    s = s
        .rod(
            v(0.46, 0.14, 0.08),
            v(0.46, 1.3, 0.02),
            (0.017, 0.017),
            5,
            pole(p::WOOD_LIGHT),
        )
        .pipe(&hoop, 4, shiny(p::METAL))
        .drape(
            (6, 3),
            |a, b| {
                let a = TAU * a;
                let r = (1.0 - b * b).sqrt();
                v(
                    0.46 + 0.17 * r * a.cos(),
                    1.5 + 0.2 * r * a.sin(),
                    0.02 - 0.12 * b,
                )
            },
            |_, _| cloth(p::PAPER),
        )
        .turned(
            v(-0.3, 0.13, 0.03),
            &[(0.11, 0.0), (0.15, 0.2), (0.15, 0.21), (0.0, 0.17)],
            9,
            cloth(p::HAY.shade(0.8)),
        );
    wall(("fishing rods", 8.0), s)
}

/// Three surfboards that lean in a rack.
pub fn surf_rack() -> Item {
    let rail = wood(p::WOOD_LIGHT);
    let mut s = Shape::new()
        .on(v(0.0, 0.0, 0.0), v(1.7, 0.1, 0.4), rail)
        .slab(v(0.0, 1.1, -0.17), v(1.7, 0.1, 0.06), rail);
    for x in [-0.82, 0.82] {
        s = s.slab(v(x, 0.6, -0.17), v(0.09, 1.2, 0.06), pole(p::WOOD_LIGHT));
    }
    for (i, (c, stripe)) in [
        (p::WALL_BUTTER, p::DOOR_RED),
        (p::WALL_CORAL, p::CLOUD),
        (p::ROOF_SEA, p::WALL_BUTTER),
    ]
    .into_iter()
    .enumerate()
    {
        let long = 0.93 + 0.03 * (i % 2) as f32;
        let side = |z: f32| {
            move |a: f32, b: f32| {
                // A pointed oval, a little thicker in the middle.
                let y = 2.0 * b - 1.0;
                let half = 0.25 * (1.0 - y.abs().powf(2.6)).max(0.0).sqrt();
                let x = (2.0 * a - 1.0) * half * z.signum();
                let deep = 1.0 - (2.0 * a - 1.0).powi(2);
                v(x, long * (y + 1.0), z * (0.3 + 0.7 * deep))
            }
        };
        let look = move |i: u32, _: u32| shiny(if i == 1 || i == 2 { stripe } else { c });
        let one = Shape::new()
            .drape((4, 8), side(0.035), look)
            .drape((4, 8), side(-0.035), move |_, _| shiny(c))
            .tilt(-0.12, 0.0, 0.03 - 0.04 * i as f32);
        s = s.with(&one.0, v(-0.53 + 0.53 * i as f32, 0.1, 0.12), 0.0);
    }
    wall(("surfboards", 25.0), s)
}

/// A game in a tall box, with a screen that glows.
pub fn arcade(c: Rgb) -> Item {
    // Outline of a side: out and up.
    let line = [
        (0.36, 0.0),
        (0.36, 0.8),
        (0.42, 0.92),
        (0.12, 1.06),
        (0.0, 1.5),
        (0.22, 1.62),
        (0.22, 1.85),
        (-0.34, 1.85),
    ];
    let mut s = Shape::new();
    for (i, q) in line.windows(2).enumerate() {
        let [(z0, y0), (z1, y1)] = [q[0], q[1]];
        let look = match i {
            2 => paint(p::INK),
            3 => glow(p::WALL_MINT),
            5 => glow(p::WALL_BUTTER),
            _ => paint(c),
        };
        s = s.panel(
            [
                v(-0.34, y0, z0),
                v(0.34, y0, z0),
                v(0.34, y1, z1),
                v(-0.34, y1, z1),
            ],
            look,
        );
    }
    for x in [-1.0, 1.0] {
        let board = paint(c.shade(0.75));
        s = s
            .slab(v(x * 0.36, 0.45, 0.02), v(0.05, 0.9, 0.76), board)
            .slab(v(x * 0.36, 1.2, -0.12), v(0.05, 0.6, 0.46), board)
            .slab(v(x * 0.36, 1.68, -0.05), v(0.05, 0.4, 0.6), board);
    }
    // A little rocket on the screen, two buttons and a stick.
    s = s
        .slab(v(0.0, 1.25, 0.085), v(0.05, 0.12, 0.02), paint(p::DOOR_RED))
        .slab(v(-0.14, 1.36, 0.055), v(0.05, 0.05, 0.02), paint(p::PAPER))
        .slab(v(0.17, 1.32, 0.065), v(0.05, 0.05, 0.02), paint(p::PAPER))
        .rod(
            v(-0.12, 0.96, 0.28),
            v(-0.13, 1.08, 0.3),
            (0.012, 0.012),
            4,
            shiny(p::METAL),
        )
        .ball(v(-0.13, 1.09, 0.3), 0.035, shiny(p::DOOR_RED));
    for (x, c) in [(0.05, p::MONEY), (0.15, p::WALL_CORAL)] {
        s = s.slab(v(x, 0.985, 0.29), v(0.06, 0.05, 0.06), shiny(c));
    }
    wall(("arcade machine", 110.0), s)
}

/// Table with a net, two bats and a ball. It is long along Z.
pub fn ping_pong(c: Rgb) -> Item {
    let white = paint(p::EYE_WHITE);
    let mut s = Shape::new()
        .on(v(0.0, 0.68, 0.0), v(1.3, 0.07, 2.2), paint(c))
        .legs(0.5, 0.85, 0.68, 0.07, wood(p::WOOD_DARK))
        .slab(v(0.0, 0.752, 0.0), v(0.03, 0.01, 2.16), white)
        .sheet(
            [
                v(-0.68, 0.75, 0.0),
                v(0.68, 0.75, 0.0),
                v(0.68, 0.9, 0.0),
                v(-0.68, 0.9, 0.0),
            ],
            cloth(p::PAPER),
        )
        .ball(v(0.24, 0.78, 0.45), 0.03, white);
    for x in [-0.68, 0.68] {
        s = s.slab(v(x, 0.8, 0.0), v(0.03, 0.24, 0.03), shiny(p::METAL));
    }
    for (x, z, turn, c) in [
        (0.3, 0.78, 0.5, p::DOOR_RED),
        (-0.3, -0.75, 2.4, p::WALL_NAVY),
    ] {
        let bat = Shape::new()
            .turned(
                Vec3::ZERO,
                &[(0.1, 0.0), (0.1, 0.02), (0.0, 0.02)],
                9,
                paint(c),
            )
            .slab(v(0.0, 0.01, 0.14), v(0.035, 0.022, 0.12), wood(p::ROOT));
        s = s.with(&bat.0, v(x, 0.752, z), turn);
    }
    middle(("ping-pong table", 65.0), s)
}

/// A bench with a barbell over it, and dumbbells beside it.
pub fn weights(c: Rgb) -> Item {
    let iron = shiny(p::METAL_DARK);
    let mut s = Shape::new()
        .soft(v(0.0, 0.38, 0.1), v(0.36, 0.1, 1.15), 0.04, cloth(c))
        .legs(0.12, 0.45, 0.38, 0.06, iron)
        .rod(
            v(-0.72, 1.12, -0.42),
            v(0.72, 1.12, -0.42),
            (0.02, 0.02),
            6,
            shiny(p::METAL),
        );
    for x in [-1.0f32, 1.0] {
        s = s
            .slab(v(x * 0.32, 0.57, -0.44), v(0.06, 1.14, 0.06), iron)
            .slab(v(x * 0.32, 0.03, -0.3), v(0.08, 0.06, 0.5), iron);
        for (at, r) in [(0.5, 0.22), (0.58, 0.17), (0.65, 0.11)] {
            let disc = Shape::new()
                .turned(
                    v(0.0, -0.03, 0.0),
                    &[(0.0, 0.0), (r, 0.0), (r, 0.055), (0.0, 0.055)],
                    12,
                    paint(if r > 0.2 { c } else { p::CABLE_BLACK }),
                )
                .tilt(0.0, 0.0, FRAC_PI_2);
            s = s.with(&disc.0, v(x * at, 1.12, -0.42), 0.0);
        }
    }
    for z in [0.1, 0.34] {
        for k in [-0.09, 0.09] {
            s = s.slab(
                v(0.5 + k, 0.07, z),
                v(0.09, 0.14, 0.14),
                paint(p::CABLE_BLACK),
            );
        }
        s = s.slab(v(0.5, 0.07, z), v(0.12, 0.04, 0.04), shiny(p::METAL));
    }
    wall(("weights", 120.0), s)
}

/// Heavy bag on a chain, with a patch and somebody's face on it.
pub fn punchbag(c: Rgb) -> Item {
    let ink = paint(p::INK);
    let s = Shape::new()
        .rod(
            v(0.0, -0.55, 0.0),
            Vec3::ZERO,
            (0.012, 0.012),
            4,
            shiny(p::METAL),
        )
        .turned(
            v(0.0, -1.55, 0.0),
            &[
                (0.0, 0.0),
                (0.17, 0.03),
                (0.2, 0.2),
                (0.19, 0.85),
                (0.1, 0.97),
                (0.0, 1.0),
            ],
            10,
            cloth(c),
        )
        .slab(v(-0.06, -0.85, 0.185), v(0.03, 0.06, 0.02), ink)
        .slab(v(0.06, -0.85, 0.185), v(0.03, 0.06, 0.02), ink)
        .slab(v(0.0, -1.0, 0.195), v(0.14, 0.025, 0.02), ink)
        .slab(v(0.03, -1.25, 0.2), v(0.14, 0.12, 0.012), cloth(p::PAPER));
    ceiling(("punchbag", 35.0), s)
}

/// Round wooden tub full of bubbles, with steps and a duck.
pub fn hot_tub(c: Rgb) -> Item {
    let (r, h) = (0.82, 0.74);
    let mut s = Shape::new()
        .turned(
            Vec3::ZERO,
            &[(r, 0.0), (r * 1.03, h), (r * 0.9, h), (r * 0.9, h - 0.12)],
            14,
            pole(p::WOOD_LIGHT),
        )
        .disc(
            v(0.0, h - 0.1, 0.0),
            r * 0.91,
            14,
            shiny(p::PIPE_WATER.mix(p::CLOUD, 0.35)),
        );
    for y in [0.16, 0.52] {
        s = s.turned(
            v(0.0, y, 0.0),
            &[(r * 1.02, 0.0), (r * 1.045, 0.03), (r * 1.03, 0.06)],
            14,
            shiny(p::METAL_DARK),
        );
    }
    for i in 0..11 {
        let a = i as f32 * 2.4;
        let d = r * 0.8 * (i as f32 / 11.0).sqrt();
        s = s.ball(
            v(d * a.cos(), h - 0.09, d * a.sin()),
            0.05 + 0.025 * (i % 3) as f32,
            paint(p::EYE_WHITE),
        );
    }
    let duck = shiny(p::MONEY);
    let at = v(0.28, h - 0.04, 0.3);
    s = s
        .blob(at, v(0.11, 0.07, 0.08), duck)
        .ball(at + v(0.07, 0.1, 0.0), 0.055, duck)
        .slab(
            at + v(0.135, 0.1, 0.0),
            v(0.05, 0.02, 0.04),
            paint(p::PIPE_COPPER),
        )
        // A towel over the rim.
        .slab(v(-0.45, h - 0.12, 0.68), v(0.36, 0.3, 0.04), cloth(c))
        .slab(v(-0.42, h + 0.02, 0.62), v(0.36, 0.03, 0.18), cloth(c));
    middle(("hot tub", 240.0), s)
}

/// A painting on three legs, a palette and a pot with brushes on a stool.
pub fn easel(c: Rgb) -> Item {
    let leg = pole(p::WOOD_LIGHT);
    let top = v(0.0, 1.75, -0.1);
    let s = Shape::new()
        .rod(v(-0.34, 0.0, 0.16), top, (0.025, 0.018), 5, leg)
        .rod(v(0.34, 0.0, 0.16), top, (0.025, 0.018), 5, leg)
        .rod(v(0.0, 0.0, -0.4), top, (0.025, 0.018), 5, leg)
        .slab(v(0.0, 0.72, 0.13), v(0.8, 0.05, 0.1), wood(p::WOOD_LIGHT));
    // The neighbour's house, without its roof.
    let art = Shape::new()
        .slab(Vec3::ZERO, v(0.8, 0.66, 0.03), paint(p::PAPER))
        .face(v(0.0, 0.1, 0.018), 0.74, 0.4, paint(p::WALL_SKY))
        .face(v(0.0, -0.21, 0.018), 0.74, 0.18, paint(p::GRASS))
        .face(v(0.0, -0.06, 0.022), 0.34, 0.22, paint(c))
        .face(v(-0.06, -0.1, 0.026), 0.07, 0.13, paint(p::DOOR_RED))
        .face(v(0.08, -0.05, 0.026), 0.08, 0.07, paint(p::WINDOW_GLOW))
        .panel(
            [
                v(0.1, 0.14, 0.024),
                v(0.36, 0.2, 0.024),
                v(0.26, 0.3, 0.024),
                v(0.26, 0.3, 0.024),
            ],
            paint(p::ROOF_PLUM),
        )
        .tilt(-0.13, 0.0, 0.05);
    let mut s = s
        .with(&art.0, v(0.0, 1.08, 0.12), 0.0)
        .on(v(0.62, 0.0, 0.05), v(0.34, 0.5, 0.34), wood(p::WOOD_DARK))
        .turned(
            v(0.54, 0.5, 0.0),
            &[(0.05, 0.0), (0.06, 0.14), (0.0, 0.12)],
            7,
            shiny(p::WALL_TEAL),
        );
    for (i, c) in COLOURS.into_iter().take(3).enumerate() {
        let x = 0.52 + 0.02 * i as f32;
        let tip = v(x - 0.03 + 0.04 * i as f32, 0.84, 0.0);
        s = s
            .rod(v(x, 0.6, 0.0), tip, (0.008, 0.008), 3, pole(p::ROOT))
            .slab(tip, v(0.025, 0.07, 0.025), paint(c))
            .slab(
                v(0.66, 0.515, 0.07 * i as f32 - 0.02),
                v(0.07, 0.03, 0.05),
                paint(c),
            );
    }
    middle(("easel", 8.0), s)
}

/// Wheel, thread and a stool to sit on.
pub fn spinning_wheel() -> Item {
    let (dark, light) = (wood(p::WOOD_DARK), pole(p::WOOD_LIGHT));
    let hub = v(-0.22, 0.82, 0.0);
    let ring: Vec<(Vec3, f32)> = (0..=14)
        .map(|i| {
            let a = TAU * i as f32 / 14.0;
            (hub + v(0.4 * a.cos(), 0.4 * a.sin(), 0.0), 0.028)
        })
        .collect();
    let mut s = Shape::new()
        .slab(v(0.0, 0.36, 0.0), v(1.0, 0.07, 0.2), dark)
        .pipe(&ring, 5, wood(p::WOOD_LIGHT))
        .slab(hub, v(0.09, 0.09, 0.24), dark);
    for i in 0..4 {
        let a = PI * i as f32 / 4.0;
        let d = v(a.cos(), a.sin(), 0.0) * 0.39;
        s = s.rod(hub - d, hub + d, (0.014, 0.014), 4, light);
    }
    for z in [-0.09, 0.09] {
        s = s
            .rod(
                v(-0.22, 0.38, z),
                hub + Vec3::Z * z,
                (0.024, 0.02),
                5,
                light,
            )
            .rod(
                v(-0.42, 0.0, z * 2.2),
                v(-0.36, 0.36, z),
                (0.026, 0.02),
                5,
                light,
            );
    }
    s = s
        .rod(
            v(0.42, 0.0, 0.0),
            v(0.38, 0.36, 0.0),
            (0.028, 0.022),
            5,
            light,
        )
        .rod(
            v(0.38, 0.38, 0.0),
            v(0.4, 1.1, 0.0),
            (0.022, 0.016),
            5,
            light,
        )
        .blob(v(0.4, 1.15, 0.0), v(0.1, 0.16, 0.1), cloth(p::CLOUD))
        .slab(v(0.36, 0.72, 0.0), v(0.18, 0.1, 0.1), cloth(p::DOOR_RED))
        .rod(
            v(0.36, 0.77, 0.0),
            hub + v(0.1, 0.41, 0.0),
            (0.005, 0.005),
            3,
            cloth(p::DOOR_RED),
        )
        // Wool in a basket.
        .turned(
            v(0.1, 0.0, 0.3),
            &[(0.15, 0.0), (0.2, 0.2), (0.0, 0.16)],
            8,
            cloth(p::HAY.shade(0.8)),
        );
    for (x, z, c) in [
        (0.04, 0.28, p::WALL_TEAL),
        (0.17, 0.33, p::BLOSSOM),
        (0.1, 0.22, p::WALL_BUTTER),
    ] {
        s = s.ball(v(x, 0.22, z), 0.09, cloth(c));
    }
    middle(("spinning wheel", 12.0), s)
}

/// A trough with hay behind bars, and a bucket.
pub fn manger() -> Item {
    let (dark, light) = (wood(p::WOOD_DARK), wood(p::WOOD_LIGHT));
    let hay = cloth(p::HAY);
    let mut s = Shape::new()
        .slab(v(0.0, 0.42, 0.22), v(1.5, 0.26, 0.06), light)
        .slab(v(0.0, 0.3, 0.0), v(1.5, 0.05, 0.44), dark)
        .slab(v(0.0, 1.32, 0.12), v(1.5, 0.08, 0.08), dark)
        .slab(v(0.0, 0.92, -0.2), v(1.5, 0.08, 0.06), dark)
        .blob(v(-0.3, 0.5, 0.0), v(0.42, 0.12, 0.2), hay)
        .blob(v(0.35, 0.49, 0.02), v(0.38, 0.13, 0.19), hay)
        .blob(v(0.0, 1.16, -0.05), v(0.66, 0.2, 0.12), hay);
    for x in [-0.72, 0.72] {
        s = s
            .slab(v(x, 0.68, -0.18), v(0.09, 1.36, 0.08), pole(p::WOOD_DARK))
            .slab(v(x, 0.42, 0.0), v(0.06, 0.26, 0.44), light)
            .slab(v(x, 0.15, 0.18), v(0.09, 0.3, 0.08), pole(p::WOOD_DARK));
    }
    for i in 0..8 {
        let x = -0.6 + 0.171 * i as f32;
        s = s.rod(
            v(x, 0.92, -0.17),
            v(x, 1.32, 0.12),
            (0.013, 0.013),
            4,
            pole(p::WOOD_LIGHT),
        );
    }
    s = s.turned(
        v(0.42, 0.0, 0.42),
        &[
            (0.12, 0.0),
            (0.16, 0.28),
            (0.145, 0.28),
            (0.13, 0.18),
            (0.0, 0.18),
        ],
        9,
        shiny(p::METAL),
    );
    wall(("manger", 40.0), s)
}

/// Coats, dresses and a hat on a rail with wheels.
pub fn clothes_rail() -> Item {
    let steel = shiny(p::METAL);
    let mut s = Shape::new().rod(
        v(-0.75, 1.6, 0.0),
        v(0.75, 1.6, 0.0),
        (0.018, 0.018),
        6,
        steel,
    );
    for x in [-0.75, 0.75] {
        s = s
            .rod(v(x, 0.06, 0.0), v(x, 1.6, 0.0), (0.02, 0.018), 6, steel)
            .slab(v(x, 0.06, 0.0), v(0.05, 0.05, 0.5), steel);
    }
    for i in 0..8 {
        let x = -0.62 + 0.175 * i as f32;
        let long = 0.72 + 0.2 * ((i * 5) % 4) as f32 / 3.0;
        let look = cloth(COLOURS[i % 5].shade(1.0 - 0.12 * (i / 5) as f32));
        // Narrow shoulders, wide hem.
        let line = [(0.05, 1.56), (0.19, 1.44), (0.17, 1.2), (0.24, 1.5 - long)];
        let side = 0.045;
        for way in [-1.0f32, 1.0] {
            for q in line.windows(2) {
                let [(z0, y0), (z1, y1)] = [q[0], q[1]];
                let q = [
                    v(x + way * side, y1, z1 * way),
                    v(x + way * side, y1, -z1 * way),
                    v(x + way * side, y0, -z0 * way),
                    v(x + way * side, y0, z0 * way),
                ];
                s = s.panel(q, look);
                let k = side * way;
                s = s.panel(
                    [
                        v(x - k, y1, z1 * way),
                        v(x + k, y1, z1 * way),
                        v(x + k, y0, z0 * way),
                        v(x - k, y0, z0 * way),
                    ],
                    look,
                );
            }
        }
    }
    s = s
        .turned(
            v(0.72, 1.62, 0.0),
            &[(0.2, 0.0), (0.12, 0.03), (0.1, 0.14), (0.0, 0.16)],
            10,
            cloth(p::HAY),
        )
        .on(
            v(-0.35, 0.09, 0.0),
            v(0.3, 0.14, 0.24),
            paint(p::WALL_CORAL),
        )
        .on(v(0.1, 0.09, 0.0), v(0.34, 0.12, 0.24), paint(p::PAPER));
    for x in [-0.75f32, 0.75] {
        s = s.slab(v(x * 0.5, 0.075, 0.0), v(0.75, 0.03, 0.26), steel);
    }
    wall(("clothes rail", 15.0), s)
}

/// Shelves full of cups. A garden gnome from across the fence stands on top.
pub fn trophies() -> Item {
    let (dark, gold) = (wood(p::WOOD_DARK), shiny(p::MONEY));
    let (w, d) = (1.3, 0.36);
    let mut s = Shape::new()
        .slab(
            v(0.0, 0.8, -d * 0.5 + 0.02),
            v(w, 1.6, 0.04),
            wood(p::WALL_NAVY),
        )
        .on(v(0.0, 0.0, 0.0), v(w, 0.1, d), dark)
        .on(v(0.0, 1.58, 0.0), v(w + 0.1, 0.07, d + 0.05), dark);
    for x in [-0.5, 0.5] {
        s = s.slab(v(x * w, 0.8, 0.0), v(0.06, 1.6, d), pole(p::WOOD_DARK));
    }
    for (row, y) in [0.1, 0.6, 1.1].into_iter().enumerate() {
        if row > 0 {
            s = s.brick(v(0.0, y - 0.04, 0.0), v(w - 0.06, 0.04, d - 0.04), dark);
        }
        for i in 0..3 {
            let k = 0.85 + 0.35 * ((row * 2 + i) % 3) as f32 / 2.0;
            let look = if (row + i) % 3 == 1 {
                shiny(p::METAL)
            } else {
                gold
            };
            let at = v(-0.4 + 0.4 * i as f32, y, 0.02);
            let up = |y: f32| y * 0.3 * k;
            s = s.brick(at, v(0.13, 0.05, 0.13), wood(p::ROOT)).turned(
                at + Vec3::Y * 0.05,
                &[
                    (0.045 * k, 0.0),
                    (0.015 * k, up(0.3)),
                    (0.075 * k, up(0.6)),
                    (0.085 * k, up(1.0)),
                    (0.06 * k, up(0.9)),
                    (0.0, up(0.7)),
                ],
                6,
                look,
            );
            for x in [-1.0, 1.0] {
                s = s.slab(
                    at + v(x * 0.095 * k, 0.05 + up(0.78), 0.0),
                    v(0.03, 0.08, 0.02),
                    look,
                );
            }
        }
    }
    let at = v(0.12, 1.65, 0.0);
    s = s
        .turned(
            at,
            &[(0.12, 0.0), (0.1, 0.16), (0.0, 0.2)],
            8,
            paint(p::WALL_TEAL),
        )
        .ball(at + v(0.0, 0.22, 0.01), 0.075, paint(p::SKIN_PEACH))
        .blob(
            at + v(0.0, 0.16, 0.05),
            v(0.065, 0.08, 0.05),
            cloth(p::EYE_WHITE),
        )
        .ball(at + v(0.0, 0.22, 0.09), 0.022, paint(p::BLUSH))
        .turned(
            at + v(0.0, 0.25, 0.0),
            &[(0.09, 0.0), (0.0, 0.19)],
            8,
            cloth(p::DOOR_RED),
        );
    wall(("trophies", 60.0), s)
}

/// Sewing machine on a table, with cloth that runs over the edge.
pub fn sewing(c: Rgb) -> Item {
    let (ink, cream) = (shiny(p::CABLE_BLACK), wood(p::WOOD_LIGHT));
    let y = 0.74;
    let mut s = Shape::new()
        .on(v(0.0, y - 0.06, 0.0), v(1.2, 0.06, 0.55), cream)
        .legs(0.52, 0.2, y - 0.06, 0.06, wood(p::WOOD_DARK))
        .on(v(-0.12, y, -0.05), v(0.5, 0.06, 0.2), ink)
        .on(v(0.08, y + 0.05, -0.05), v(0.11, 0.26, 0.13), ink)
        .on(v(-0.1, y + 0.29, -0.05), v(0.48, 0.1, 0.13), ink)
        .on(v(-0.3, y + 0.14, -0.05), v(0.08, 0.17, 0.11), ink)
        .rod(
            v(-0.3, y + 0.05, -0.05),
            v(-0.3, y + 0.15, -0.05),
            (0.008, 0.008),
            4,
            shiny(p::METAL),
        )
        .slab(
            v(-0.1, y + 0.33, 0.017),
            v(0.3, 0.02, 0.01),
            shiny(p::MONEY),
        )
        .drape(
            (4, 8),
            move |a, b| {
                let x = -0.52 + 0.36 * a;
                let t = b * 0.95;
                // From behind the needle over the edge of the table and down.
                let (y, z) = if t < 0.45 {
                    (y + 0.07, -0.05 + t * 0.78)
                } else {
                    (y + 0.07 - (t - 0.45) * 1.1, 0.3 + 0.02 * (a * 14.0).sin())
                };
                v(x + 0.02 * (t * 9.0).sin(), y, z)
            },
            move |i, j| cloth(if (i + j) % 2 == 0 { c } else { p::PAPER }),
        );
    let hub = Shape::new()
        .turned(
            v(0.0, 0.0, 0.0),
            &[(0.0, 0.03), (0.08, 0.03), (0.08, 0.0)],
            9,
            shiny(p::METAL),
        )
        .tilt(0.0, 0.0, -FRAC_PI_2);
    s = s.with(&hub.0, v(0.14, y + 0.27, -0.05), 0.0);
    for (i, c) in COLOURS.into_iter().enumerate() {
        let (x, z) = (0.32 + 0.1 * (i % 3) as f32, -0.14 + 0.13 * (i / 3) as f32);
        s = s.turned(
            v(x, y, z),
            &[(0.03, 0.0), (0.03, 0.09), (0.0, 0.09)],
            6,
            cloth(c),
        );
    }
    wall(("sewing machine", 35.0), s)
}

/// A little train that runs around a hill. The table is long along X.
pub fn railway() -> Item {
    let y = 0.72;
    let at = |a: f32, y: f32| v(0.66 * a.cos(), y, 0.3 * a.sin());
    let mut s = Shape::new()
        .on(v(0.0, y - 0.1, 0.0), v(1.7, 0.1, 0.95), wood(p::WOOD_LIGHT))
        .slab(v(0.0, y, 0.0), v(1.6, 0.02, 0.85), cloth(p::GRASS))
        .legs(0.72, 0.36, y - 0.1, 0.07, wood(p::WOOD_DARK))
        .blob(v(-0.18, y, -0.02), v(0.26, 0.2, 0.15), cloth(p::HEDGE))
        .on(v(0.22, y, 0.02), v(0.16, 0.12, 0.13), paint(p::WALL_BUTTER))
        .turned(
            v(0.22, y + 0.12, 0.02),
            &[(0.13, 0.0), (0.0, 0.1)],
            4,
            paint(p::DOOR_RED),
        );
    let ring = |r: f32| -> Vec<(Vec3, f32)> {
        (0..=20)
            .map(|i| {
                let a = TAU * i as f32 / 20.0;
                (at(a, y + 0.018) * v(r, 1.0, r), 0.012)
            })
            .collect()
    };
    s = s
        .pipe(&ring(1.04), 3, shiny(p::METAL_DARK))
        .pipe(&ring(0.94), 3, shiny(p::METAL_DARK));
    for (i, c) in [p::DOOR_RED, p::WALL_NAVY, p::MONEY, p::WALL_TEAL]
        .into_iter()
        .enumerate()
    {
        let a = 1.9 - 0.27 * i as f32;
        let along = (at(a - 0.05, 0.0) - at(a, 0.0)).normalize();
        let turn = (-along.z).atan2(along.x);
        let mut car = Shape::new()
            .on(Vec3::ZERO, v(0.15, 0.06, 0.09), shiny(c))
            .slab(Vec3::ZERO, v(0.13, 0.03, 0.1), paint(p::CABLE_BLACK));
        car = if i == 3 {
            car
        } else if i == 0 {
            car.on(v(-0.045, 0.06, 0.0), v(0.06, 0.07, 0.085), shiny(c))
                .turned(
                    v(0.045, 0.06, 0.0),
                    &[(0.014, 0.0), (0.024, 0.06), (0.0, 0.06)],
                    6,
                    shiny(p::MONEY),
                )
        } else {
            car.blob(
                v(0.0, 0.06, 0.0),
                v(0.055, 0.03, 0.035),
                cloth(p::SOIL_TOPSOIL),
            )
        };
        // The engine pulls the others.
        s = s.with(&car.0, at(a, y + 0.045), turn);
    }
    for (x, z) in [(-0.7, 0.34), (0.68, -0.35), (0.72, 0.33)] {
        s = s.turned(v(x, y, z), &[(0.07, 0.03), (0.0, 0.2)], 5, leaves(p::HEDGE));
    }
    middle(("model railway", 40.0), s)
}

/// Little bed on two curved rockers, with a hood.
pub fn cradle(c: Rgb) -> Item {
    let white = wood(p::TRIM_CREAM);
    let mut s = Shape::new();
    for z in [-0.34, 0.34] {
        let bow: Vec<(Vec3, f32)> = (0..=6)
            .map(|i| {
                let x = -0.34 + 0.68 * i as f32 / 6.0;
                (v(x, 0.03 + 0.7 * x * x, z), 0.026)
            })
            .collect();
        s = s
            .pipe(&bow, 5, wood(p::WOOD_LIGHT))
            .slab(v(0.0, 0.18, z), v(0.34, 0.24, 0.05), white);
    }
    s = s
        .tub(v(0.0, 0.24, 0.0), v(0.5, 0.3, 0.9), 1.18, white)
        .soft(v(0.0, 0.52, 0.12), v(0.54, 0.08, 0.72), 0.04, cloth(c))
        .cushion(v(0.0, 0.58, -0.3), v(0.18, 0.05, 0.11), cloth(p::EYE_WHITE))
        // The hood, a third of a drum.
        .drape(
            (6, 2),
            |a, b| {
                let a = PI * (1.0 - a);
                v(0.3 * a.cos(), 0.52 + 0.36 * a.sin(), -0.08 - 0.4 * b)
            },
            |_, _| cloth(p::PAPER),
        )
        .drape(
            (6, 2),
            |a, b| {
                let a = PI * a;
                v(0.29 * a.cos(), 0.52 + 0.35 * a.sin(), -0.08 - 0.4 * b)
            },
            |_, _| cloth(p::PAPER.shade(0.85)),
        )
        .slab(v(0.0, 0.66, -0.47), v(0.5, 0.3, 0.03), white);
    // A star for each corner of the quilt.
    for (x, z) in [(-0.14, 0.3), (0.14, 0.3), (0.0, 0.1)] {
        s = s.slab(v(x, 0.605, z), v(0.07, 0.01, 0.07), cloth(p::MONEY));
    }
    middle(("cradle", 15.0), s)
}
