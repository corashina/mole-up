//! Things that stand in the gardens. Each has its foot at the origin and falls into a hole that is
//! dug under it. The front faces +Z.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::Vec3;
use mole_art::garden::hedge;
use mole_art::house::kit::{blossom, noise};
use mole_art::mesh::Mesh;
use mole_art::palette::{self as p, Rgb};

use crate::furniture::{bale, wheel};
use crate::shape::{Shape, cloth, glow, grit, leaves, paint, pole, shiny, v, wood};

/// Rows of cabbages, carrots and tomatoes.
pub fn vegetables(w: f32, d: f32) -> Mesh {
    let mut s = Shape::new().tub(
        v(0.0, -0.02, 0.0),
        v(w, 0.16, d),
        0.94,
        grit(p::SOIL_TOPSOIL),
    );
    let rows = (d / 0.6) as i32;
    let columns = (w / 0.55) as i32;
    for j in 0..rows {
        let z = d * ((j as f32 + 0.5) / rows as f32 - 0.5);
        for i in 0..columns {
            let x = w * 0.94 * ((i as f32 + 0.5) / columns as f32 - 0.5);
            let at = v(x, 0.13, z);
            let n = noise(5, i, j);
            match j % 3 {
                0 => {
                    let green = p::GRASS_TIP.mix(p::HEDGE, 0.3 * n);
                    s = s.blob(at + Vec3::Y * 0.08, v(0.2, 0.15, 0.2), cloth(green));
                }
                1 => {
                    s = s.turned(
                        at,
                        &[(0.08, -0.04), (0.07, 0.05), (0.0, 0.06)],
                        5,
                        paint(p::PIPE_COPPER),
                    );
                    for a in [n * 6.0, n * 6.0 + 2.1, n * 6.0 + 4.2] {
                        let tip = at + v(a.cos() * 0.12, 0.36, a.sin() * 0.12);
                        s = s.stick(at + Vec3::Y * 0.04, tip, 0.05, 0.2, leaves(p::GRASS));
                    }
                }
                _ => {
                    s = s.stick(at, at + v(0.02, 0.85, 0.0), 0.035, 1.0, pole(p::WOOD_LIGHT));
                    s = s.blob(
                        at + v(0.0, 0.42, 0.0),
                        v(0.17, 0.32, 0.17),
                        leaves(p::HEDGE),
                    );
                    for (y, a) in [(0.3, 0.5), (0.5, 2.4), (0.62, 4.4)] {
                        s = s.ball(
                            at + v((a + n).cos() * 0.17, y, (a + n).sin() * 0.17),
                            0.055,
                            shiny(p::DOOR_RED),
                        );
                    }
                }
            }
        }
    }
    s.done()
}

pub fn scarecrow() -> Mesh {
    let straw = cloth(p::HAY);
    let shirt = cloth(p::WALL_NAVY);
    let mut s = Shape::new()
        .stick(
            v(0.0, -0.1, 0.0),
            v(0.03, 1.7, 0.0),
            0.09,
            1.0,
            pole(p::WOOD_DARK),
        )
        .stick(
            v(-0.85, 1.28, 0.0),
            v(0.85, 1.4, 0.0),
            0.08,
            1.0,
            wood(p::WOOD_DARK),
        )
        .tub(v(0.02, 0.72, 0.0), v(0.56, 0.72, 0.34), 0.75, shirt)
        .stick(v(-0.2, 1.33, 0.0), v(-0.72, 1.27, 0.0), 0.2, 1.15, shirt)
        .stick(v(0.2, 1.36, 0.0), v(0.72, 1.4, 0.0), 0.2, 1.15, shirt)
        .slab(v(0.12, 1.0, 0.19), v(0.18, 0.18, 0.03), cloth(p::DOOR_RED))
        .ball(v(0.03, 1.68, 0.0), 0.23, cloth(p::ROOT))
        .turned(
            v(0.03, 1.82, 0.0),
            &[(0.42, 0.0), (0.22, 0.05), (0.18, 0.25), (0.0, 0.3)],
            9,
            straw,
        )
        .turned(v(0.03, 1.82, 0.0), &[(0.0, 0.03), (0.42, 0.0)], 9, straw);
    for x in [-0.07, 0.11] {
        s = s.ball(v(x, 1.71, 0.21), 0.035, paint(p::INK));
    }
    s = s.stick(
        v(0.02, 1.65, 0.2),
        v(0.02, 1.62, 0.42),
        0.07,
        0.2,
        paint(p::PIPE_COPPER),
    );
    for (x, y) in [(-0.74, 1.27), (0.74, 1.41)] {
        for a in [-0.12, 0.0, 0.12] {
            s = s.stick(v(x, y, 0.0), v(x * 1.3, y + a, a), 0.05, 0.4, straw);
        }
    }
    s.done()
}

pub fn pots() -> Mesh {
    let mut s = Shape::new();
    let clay = grit(p::PIPE_COPPER);
    for (i, (x, z, k)) in [(-0.3, 0.0, 1.0), (0.16, 0.1, 0.75), (0.5, -0.08, 0.9)]
        .into_iter()
        .enumerate()
    {
        s = s.turned(
            v(x, 0.0, z),
            &[
                (0.12 * k, 0.0),
                (0.18 * k, 0.24 * k),
                (0.21 * k, 0.24 * k),
                (0.21 * k, 0.32 * k),
                (0.0, 0.3 * k),
            ],
            8,
            clay,
        );
        s = s.blob(v(x, 0.42 * k, z), Vec3::splat(0.17 * k), leaves(p::HEDGE));
        let petals = cloth([p::BLOSSOM, p::WALL_BUTTER, p::DOOR_RED][i]);
        for a in [0.4f32, 2.5, 4.6] {
            let at = v(x + a.cos() * 0.1, 0.56 * k, z + a.sin() * 0.1);
            blossom(&mut s.0, at, Vec3::Y, 0.09, petals, paint(p::MONEY));
        }
    }
    s.done()
}

/// Chopped wood between two stakes.
pub fn logs() -> Mesh {
    let mut s = Shape::new();
    for x in [-0.95, 0.95] {
        s = s.stick(
            v(x, -0.1, 0.0),
            v(x * 1.03, 1.05, 0.0),
            0.09,
            1.0,
            pole(p::WOOD_DARK),
        );
    }
    for row in 0..4 {
        for i in 0..(6 - row % 2) {
            let n = noise(8, i, row);
            let x = (i as f32 + 0.5 * (row % 2) as f32) * 0.3 - 0.75;
            let log = Shape::new()
                .turned(
                    v(0.0, -0.35, 0.0),
                    &[(0.0, 0.0), (0.14, 0.0), (0.14, 0.7), (0.0, 0.7)],
                    6,
                    wood(p::WOOD_LIGHT.shade(0.8 + 0.4 * n)),
                )
                .tilt(FRAC_PI_2, 0.0, 0.0);
            s = s.with(
                &log.0,
                v(x, 0.14 + row as f32 * 0.25, 0.05 * (n - 0.5)),
                0.0,
            );
        }
    }
    s.done()
}

/// Stones, burning logs and two seats.
pub fn campfire() -> Mesh {
    let mut s = Shape::new();
    for i in 0..9 {
        let a = i as f32 * TAU / 9.0;
        let c = p::SOIL_GRAVEL.shade(0.85 + 0.3 * noise(2, i, 0));
        s = s.blob(
            v(a.cos() * 0.52, 0.06, a.sin() * 0.52),
            v(0.17, 0.13, 0.15),
            grit(c),
        );
    }
    for a in [0.2f32, 1.3, 2.4, 3.5, 4.6, 5.6] {
        s = s.stick(
            v(a.cos() * 0.4, 0.04, a.sin() * 0.4),
            v(0.0, 0.42, 0.0),
            0.1,
            0.7,
            wood(p::WOOD_DARK),
        );
    }
    for (r, h, c) in [(0.24, 0.8, p::PIPE_COPPER), (0.15, 0.62, p::WINDOW_GLOW)] {
        s = s.turned(
            v(0.0, 0.1, 0.0),
            &[(r * 0.6, 0.0), (r, h * 0.25), (r * 0.5, h * 0.62), (0.0, h)],
            6,
            glow(c),
        );
    }
    for (x, yaw) in [(-1.35, 0.3), (1.35, -0.25)] {
        let seat = Shape::new()
            .turned(
                v(0.0, -0.6, 0.0),
                &[(0.0, 0.0), (0.2, 0.0), (0.2, 1.2), (0.0, 1.2)],
                8,
                wood(p::WOOD_LIGHT),
            )
            .tilt(FRAC_PI_2, 0.0, 0.0);
        s = s.with(&seat.0, v(x, 0.19, 0.0), yaw);
    }
    s.done()
}

/// Open boat with benches, along X.
pub fn boat(w: f32, c: Rgb) -> Mesh {
    let h = w * 0.16;
    let mut m = Mesh::new();
    let at = |t: f32, side: f32, y: f32, k: f32| {
        let wide = (1.0 - t.abs().powf(2.4)) * w * 0.17 * k;
        v(
            t * w * 0.5 * (0.92 + 0.08 * k),
            y + h * 0.35 * t.abs().powi(3),
            side * wide,
        )
    };
    let n = 8;
    for i in 0..n {
        let (a, b) = (
            i as f32 / n as f32 * 2.0 - 1.0,
            (i + 1) as f32 / n as f32 * 2.0 - 1.0,
        );
        for side in [1.0f32, -1.0] {
            let q = [
                at(a, side, 0.02, 0.55),
                at(b, side, 0.02, 0.55),
                at(b, side, h, 1.0),
                at(a, side, h, 1.0),
            ];
            let inner = q.map(|p| v(p.x * 0.97, p.y + 0.02, p.z * 0.9));
            let turn = |q: [Vec3; 4], out: bool| {
                if out == (side > 0.0) {
                    q
                } else {
                    [q[3], q[2], q[1], q[0]]
                }
            };
            m.panel(turn(q, true), wood(c));
            m.panel(turn(inner, false), wood(p::WOOD_LIGHT));
            m.panel(
                turn([q[3], q[2], inner[2], inner[3]], true),
                paint(p::TRIM_CREAM),
            );
        }
        let floor = [
            at(a, 1.0, 0.09, 0.6),
            at(b, 1.0, 0.09, 0.6),
            at(b, -1.0, 0.09, 0.6),
            at(a, -1.0, 0.09, 0.6),
        ];
        m.panel(floor, wood(p::WOOD_LIGHT.shade(0.85)));
    }
    let mut s = Shape(m);
    for x in [-0.22, 0.12] {
        s = s.slab(
            v(x * w, h * 0.72, 0.0),
            v(w * 0.07, 0.05, w * 0.29),
            wood(p::WOOD_LIGHT),
        );
    }
    s.stick(
        v(-w * 0.3, h * 1.02, w * 0.1),
        v(w * 0.36, h * 1.02, w * 0.02),
        0.05,
        1.0,
        wood(p::ROOT),
    )
    .slab(
        v(w * 0.4, h * 1.02, w * 0.02),
        v(w * 0.11, 0.03, 0.15),
        wood(p::ROOT),
    )
    .done()
}

/// The same boat, upside down on trestles.
pub fn canoe(w: f32, c: Rgb) -> Mesh {
    let mut s = Shape(boat(w, c)).tilt(PI, 0.0, 0.0).shift(Vec3::Y * 1.05);
    for x in [-w * 0.24, w * 0.24] {
        s = s
            .stick(
                v(x, 0.0, -0.4),
                v(x, 0.8, -0.12),
                0.08,
                1.0,
                pole(p::WOOD_DARK),
            )
            .stick(
                v(x, 0.0, 0.4),
                v(x, 0.8, 0.12),
                0.08,
                1.0,
                pole(p::WOOD_DARK),
            );
    }
    s.done()
}

/// Straw hives on a bench.
pub fn beehives() -> Mesh {
    let mut s = Shape::new()
        .legs(0.8, 0.2, 0.42, 0.09, pole(p::WOOD_DARK))
        .slab(v(0.0, 0.44, 0.0), v(2.0, 0.08, 0.62), wood(p::WOOD_LIGHT));
    for (x, k) in [(-0.6, 1.0), (0.05, 1.15), (0.66, 0.95)] {
        s = s.turned(
            v(x, 0.48, 0.0),
            &[
                (0.27 * k, 0.0),
                (0.3 * k, 0.13 * k),
                (0.27 * k, 0.14 * k),
                (0.27 * k, 0.28 * k),
                (0.2 * k, 0.29 * k),
                (0.17 * k, 0.42 * k),
                (0.0, 0.5 * k),
            ],
            9,
            cloth(p::HAY),
        );
        s = s.blob(v(x, 0.56, 0.28 * k), v(0.07, 0.06, 0.04), paint(p::INK));
    }
    for (x, y, z) in [(-0.3, 1.2, 0.4), (0.35, 1.35, 0.2), (0.8, 1.15, 0.45)] {
        s = s.blob(v(x, y, z), v(0.05, 0.035, 0.035), paint(p::MONEY));
    }
    s.done()
}

pub fn well() -> Mesh {
    let stone = grit(p::PATH_STONE.shade(0.9));
    let roof = wood(p::ROOF_BRICK);
    Shape::new()
        .turned(
            Vec3::ZERO,
            &[
                (0.72, 0.0),
                (0.66, 0.7),
                (0.74, 0.72),
                (0.72, 0.84),
                (0.5, 0.84),
                (0.48, 0.4),
            ],
            11,
            stone,
        )
        .turned(
            v(0.0, 0.42, 0.0),
            &[(0.5, 0.0), (0.0, 0.01)],
            11,
            shiny(p::PIPE_WATER),
        )
        .stick(
            v(-0.62, 0.7, 0.0),
            v(-0.66, 1.9, 0.0),
            0.12,
            1.0,
            pole(p::WOOD_DARK),
        )
        .stick(
            v(0.62, 0.7, 0.0),
            v(0.66, 1.9, 0.0),
            0.12,
            1.0,
            pole(p::WOOD_DARK),
        )
        .stick(
            v(-0.7, 1.45, 0.0),
            v(0.86, 1.45, 0.0),
            0.11,
            1.0,
            wood(p::WOOD_LIGHT),
        )
        .stick(
            v(0.0, 1.42, 0.0),
            v(0.0, 1.06, 0.0),
            0.03,
            1.0,
            cloth(p::ROOT),
        )
        .turned(
            v(0.0, 0.84, 0.0),
            &[(0.11, 0.0), (0.15, 0.24), (0.0, 0.2)],
            7,
            pole(p::WOOD_LIGHT),
        )
        .with(&tent(1.9, 1.5, 0.55, roof).0, v(0.0, 1.82, 0.0), 0.03)
        .done()
}

/// Two sloping sheets with a ridge along X, seen from both sides.
pub fn tent(w: f32, d: f32, h: f32, s: mole_art::mesh::Surface) -> Shape {
    let (x, z) = (w * 0.5, d * 0.5);
    let mut out = Shape::new();
    for side in [1.0f32, -1.0] {
        let q = |x: f32, y: f32, z: f32| v(x * side, y, z * side);
        let top = [
            q(-x, 0.0, z),
            q(x, 0.0, z),
            q(x * 0.94, h, 0.0),
            q(-x * 0.94, h, 0.0),
        ];
        let low = top.map(|p| p - Vec3::Y * 0.09);
        mole_art::house::kit::slab(&mut out.0, top, low, s, s, s);
    }
    out
}

pub fn flamingo() -> Mesh {
    let pink = paint(p::BLOSSOM);
    Shape::new()
        .stick(
            v(-0.03, -0.05, 0.0),
            v(-0.02, 0.62, 0.0),
            0.03,
            1.0,
            shiny(p::METAL_DARK),
        )
        .stick(
            v(0.06, -0.05, 0.0),
            v(0.04, 0.62, 0.0),
            0.03,
            1.0,
            shiny(p::METAL_DARK),
        )
        .blob(v(0.0, 0.72, 0.0), v(0.26, 0.15, 0.13), pink)
        .stick(v(-0.2, 0.75, 0.0), v(-0.42, 0.86, 0.0), 0.16, 0.2, pink)
        .stick(v(0.2, 0.75, 0.0), v(0.32, 1.02, 0.0), 0.08, 0.9, pink)
        .stick(v(0.32, 1.0, 0.0), v(0.22, 1.2, 0.0), 0.07, 0.9, pink)
        .blob(v(0.26, 1.24, 0.0), v(0.1, 0.08, 0.07), pink)
        .stick(
            v(0.33, 1.24, 0.0),
            v(0.47, 1.14, 0.0),
            0.06,
            0.5,
            paint(p::INK),
        )
        .done()
}

/// Kettle barbecue with smoke-free sausages.
pub fn barbecue() -> Mesh {
    let red = shiny(p::DOOR_RED);
    let mut s = Shape::new();
    for a in [0.5f32, 2.6, 4.7] {
        s = s.stick(
            v(a.cos() * 0.34, 0.0, a.sin() * 0.34),
            v(a.cos() * 0.16, 0.6, a.sin() * 0.16),
            0.05,
            1.0,
            shiny(p::METAL),
        );
    }
    s = s
        .turned(
            v(0.0, 0.5, 0.0),
            &[
                (0.0, 0.0),
                (0.24, 0.05),
                (0.38, 0.3),
                (0.34, 0.3),
                (0.0, 0.26),
            ],
            10,
            red,
        )
        .turned(
            v(0.0, 0.77, 0.0),
            &[(0.34, 0.0), (0.0, 0.01)],
            10,
            paint(p::METAL_DARK),
        );
    for x in [-0.14, 0.0, 0.14] {
        s = s.blob(v(x, 0.82, 0.04), v(0.05, 0.05, 0.15), shiny(p::ROOF_BRICK));
    }
    let lid = Shape::new()
        .turned(
            Vec3::ZERO,
            &[(0.38, 0.0), (0.27, 0.22), (0.0, 0.3)],
            10,
            red,
        )
        .turned(
            Vec3::ZERO,
            &[(0.0, 0.02), (0.38, 0.0)],
            10,
            shiny(p::METAL_DARK),
        )
        .tilt(-1.5, 0.0, 0.0);
    s.with(&lid.0, v(0.0, 1.12, -0.36), 0.0).done()
}

/// Paddling pool with a rubber ring.
pub fn paddling_pool() -> Mesh {
    let mut s = Shape::new();
    for (y, c) in [
        (0.0, p::WALL_CORAL),
        (0.16, p::WALL_BUTTER),
        (0.32, p::WALL_SKY),
    ] {
        s = s.turned(
            v(0.0, y, 0.0),
            &[(1.12, 0.0), (1.24, 0.08), (1.12, 0.16), (1.0, 0.16)],
            14,
            shiny(c),
        );
    }
    s.turned(
        v(0.0, 0.34, 0.0),
        &[(1.12, 0.0), (0.0, 0.02)],
        14,
        shiny(p::PIPE_WATER.mix(p::CLOUD, 0.25)),
    )
    .turned(
        v(0.3, 0.33, 0.2),
        &[
            (0.2, 0.0),
            (0.33, 0.07),
            (0.2, 0.14),
            (0.14, 0.07),
            (0.2, 0.0),
        ],
        9,
        shiny(p::DOOR_RED),
    )
    .done()
}

pub fn parasol(c: Rgb) -> Mesh {
    let mut s = Shape::new().stick(
        v(0.0, -0.1, 0.0),
        v(0.14, 2.15, 0.0),
        0.06,
        1.0,
        pole(p::TRIM_CREAM),
    );
    let n = 8;
    let top = v(0.15, 2.3, 0.0);
    for i in 0..n {
        let at = |i: i32| {
            let a = i as f32 * TAU / n as f32;
            top + v(a.cos() * 1.25, -0.42, a.sin() * 1.25)
        };
        let tone = cloth(if i % 2 == 0 { c } else { p::TRIM_CREAM });
        let (a, b) = (at(i), at(i + 1));
        s = s
            .sheet([a, top, top, b], tone)
            .sheet([a, b, b - Vec3::Y * 0.16, a - Vec3::Y * 0.16], tone);
    }
    s.done()
}

pub fn deck_chair(c: Rgb) -> Mesh {
    let frame = wood(p::WOOD_LIGHT);
    let mut s = Shape::new();
    for x in [-0.3, 0.3] {
        s = s
            .stick(v(x, 0.02, 0.6), v(x, 0.95, -0.5), 0.06, 1.0, frame)
            .stick(v(x, 0.0, -0.45), v(x, 0.55, 0.35), 0.06, 1.0, frame);
    }
    for i in 0..5 {
        let (a, b) = (i as f32 / 5.0, (i + 1) as f32 / 5.0);
        let at = |t: f32| {
            v(
                0.0,
                0.34 + 0.6 * t * t - 0.16 * (t * PI).sin(),
                0.42 - 0.9 * t,
            )
        };
        let tone = if i % 2 == 0 { c } else { p::TRIM_CREAM };
        let (q, r, x) = (at(a), at(b), Vec3::X * 0.28);
        s = s.sheet([q - x, q + x, r + x, r - x], cloth(tone));
    }
    s.done()
}

/// A board stuck upright into the sand.
pub fn surfboard(c: Rgb) -> Mesh {
    let mut s = Shape::new();
    let wide = |t: f32| 0.31 * (1.0 - (2.0 * t - 0.95).abs().powf(2.6)).max(0.05);
    for i in 0..7 {
        let (a, b) = (i as f32 / 7.0, (i + 1) as f32 / 7.0);
        let at = |t: f32, x: f32| v(x * wide(t), 2.2 * t - 0.15, 0.1 * (t - 0.5).powi(2));
        let tone = if i == 4 { p::TRIM_CREAM } else { c };
        let front = [at(a, -1.0), at(a, 1.0), at(b, 1.0), at(b, -1.0)];
        let back = front.map(|p| p - Vec3::Z * 0.07);
        mole_art::house::kit::slab(
            &mut s.0,
            front,
            back,
            shiny(tone),
            shiny(tone),
            shiny(p::TRIM_CREAM),
        );
    }
    s.tilt(-0.12, 0.0, 0.06).done()
}

pub fn sandcastle() -> Mesh {
    let sand = grit(p::SOIL_SAND.shade(0.95));
    let mut s = Shape::new()
        .tub(Vec3::ZERO, v(1.1, 0.3, 1.1), 0.85, sand)
        .tub(v(0.0, 0.28, 0.0), v(0.5, 0.36, 0.5), 0.85, sand);
    for (x, z) in [(-0.42, -0.42), (0.42, -0.42), (-0.42, 0.42), (0.42, 0.42)] {
        s = s
            .turned(
                v(x, 0.0, z),
                &[(0.2, 0.0), (0.15, 0.46), (0.0, 0.46)],
                7,
                sand,
            )
            .turned(v(x, 0.46, z), &[(0.17, 0.0), (0.0, 0.24)], 7, sand);
    }
    s.stick(
        v(0.0, 0.6, 0.0),
        v(0.0, 1.05, 0.0),
        0.025,
        1.0,
        pole(p::WOOD_DARK),
    )
    .sheet(
        [
            v(0.0, 0.86, 0.0),
            v(0.26, 0.94, 0.0),
            v(0.26, 0.96, 0.0),
            v(0.0, 1.05, 0.0),
        ],
        cloth(p::DOOR_RED),
    )
    .turned(
        v(0.85, 0.0, 0.3),
        &[(0.11, 0.0), (0.16, 0.26), (0.0, 0.2)],
        7,
        shiny(p::WALL_SKY),
    )
    .done()
}

/// A ring to throw to swimmers, on a post.
pub fn life_ring() -> Mesh {
    let mut s = Shape::new().stick(
        v(0.0, -0.1, -0.08),
        v(0.0, 1.75, -0.08),
        0.12,
        0.9,
        pole(p::TRIM_CREAM),
    );
    let n = 12;
    for i in 0..n {
        let at = |i: i32, r: f32| {
            let a = i as f32 * TAU / n as f32;
            v(a.cos() * r, 1.35 + a.sin() * r, 0.06)
        };
        let tone = shiny(if i % 3 == 0 { p::CLOUD } else { p::DOOR_RED });
        let front = [at(i, 0.2), at(i, 0.38), at(i + 1, 0.38), at(i + 1, 0.2)];
        mole_art::house::kit::slab(
            &mut s.0,
            front,
            front.map(|p| p - Vec3::Z * 0.12),
            tone,
            tone,
            tone,
        );
    }
    s.done()
}

/// Clipped hedge in the shape of a snail.
pub fn hedge_snail() -> Mesh {
    let leaf = leaves(p::HEDGE.mix(p::GRASS, 0.25));
    let pale = leaves(p::HEDGE.mix(p::GRASS, 0.6));
    Shape::new()
        .blob(v(0.1, 0.24, 0.0), v(1.0, 0.28, 0.32), leaf)
        .blob(v(-0.12, 0.86, 0.0), v(0.66, 0.66, 0.34), pale)
        .blob(v(-0.08, 0.9, 0.0), v(0.42, 0.42, 0.42), leaf)
        .blob(v(-0.04, 0.92, 0.0), v(0.2, 0.2, 0.5), pale)
        .stick(v(0.82, 0.2, 0.0), v(1.02, 0.86, 0.0), 0.34, 0.8, leaf)
        .blob(v(1.04, 0.95, 0.0), v(0.24, 0.2, 0.2), leaf)
        .stick(v(1.08, 1.05, 0.08), v(1.16, 1.42, 0.16), 0.05, 1.0, leaf)
        .stick(v(1.08, 1.05, -0.08), v(1.16, 1.42, -0.16), 0.05, 1.0, leaf)
        .ball(v(1.17, 1.45, 0.17), 0.075, paint(p::BLOSSOM))
        .ball(v(1.17, 1.45, -0.17), 0.075, paint(p::BLOSSOM))
        .done()
}

/// Arch of roses over a path along Z.
pub fn rose_arch() -> Mesh {
    let white = paint(p::TRIM_CREAM);
    let mut s = Shape::new();
    let arch = |t: f32, r: f32| {
        let a = PI * t;
        let y = if t <= 0.0 || t >= 1.0 {
            0.0
        } else {
            1.35 + a.sin() * r
        };
        v(-a.cos() * r, y, 0.0)
    };
    for z in [-0.35, 0.35] {
        for x in [-0.95, 0.95] {
            s = s.stick(v(x, -0.05, z), v(x, 1.4, z), 0.08, 1.0, white);
        }
        for i in 1..7 {
            let at = |i: i32| {
                let a = PI * (i - 1) as f32 / 6.0;
                v(-a.cos() * 0.95, 1.38 + a.sin() * 0.95, z)
            };
            s = s.stick(at(i), at(i + 1), 0.08, 1.0, white);
        }
    }
    for i in 0..15 {
        let t = i as f32 / 14.0;
        let at = if t < 0.25 {
            v(-0.98, t * 5.6, 0.0)
        } else if t > 0.75 {
            v(0.98, (1.0 - t) * 5.6, 0.0)
        } else {
            arch((t - 0.25) * 1.96 + 0.01, 1.0)
        };
        let n = noise(4, i, 0) - 0.5;
        s = s.blob(
            at + v(0.0, 0.0, n * 0.3),
            v(0.26, 0.24, 0.42),
            leaves(p::HEDGE.mix(p::GRASS, 0.35 + n * 0.3)),
        );
        let out = v(at.x, (at.y - 1.38).max(0.0), 0.0).normalize_or(Vec3::Y);
        for z in [0.4f32, -0.4] {
            let up = (out * 0.6 + Vec3::Z * z.signum()).normalize();
            let c = if i % 3 == 0 { p::DOOR_RED } else { p::BLOSSOM };
            blossom(
                &mut s.0,
                at + out * 0.14 + v(0.0, n * 0.2, z),
                up,
                0.13,
                cloth(c),
                paint(p::MONEY),
            );
        }
    }
    s.done()
}

/// Part of a pond or pool. `corner` has the signs of x and z of the sides with a rim, or 0 for none.
pub fn water(size: [f32; 2], corner: [f32; 2], stones: bool) -> Mesh {
    let [w, d] = size;
    let [sx, sz] = corner;
    let mut s = Shape::new();
    let deep = shiny(
        p::PIPE_WATER
            .mix(p::WALL_TEAL, if stones { 0.45 } else { 0.1 })
            .mix(p::CLOUD, if stones { 0.0 } else { 0.2 }),
    );
    let half = v(w * 0.5, 0.0, d * 0.5);
    let y = Vec3::Y * 0.09;
    s = s.panel(
        [
            v(-half.x, 0.0, half.z),
            v(half.x, 0.0, half.z),
            v(half.x, 0.0, -half.z),
            v(-half.x, 0.0, -half.z),
        ]
        .map(|p| p + y),
        deep,
    );
    let shine = shiny(p::CLOUD);
    for (x, z, l) in [(-0.2, 0.15, 0.7), (0.15, -0.2, 0.5)] {
        s = s.slab(v(x * w, 0.095, z * d), v(l, 0.01, 0.05), shine);
    }
    let edges = [
        (v(-half.x, 0.0, sz * half.z), v(half.x, 0.0, sz * half.z)),
        (v(sx * half.x, 0.0, -half.z), v(sx * half.x, 0.0, half.z)),
    ];
    for (i, (a, b)) in edges.into_iter().enumerate() {
        if [sz, sx][i] == 0.0 {
            continue;
        }
        let n = ((b - a).length() / if stones { 0.5 } else { 1.1 })
            .round()
            .max(1.0);
        for i in 0..n as i32 {
            let q = a.lerp(b, (i as f32 + 0.5) / n);
            if stones {
                let r = 0.24 + 0.12 * noise(6, i, a.x as i32);
                s = s.blob(
                    q + Vec3::Y * 0.06,
                    v(r * 1.15, r * 0.7, r),
                    grit(p::SOIL_GRAVEL.shade(0.8 + 0.4 * noise(6, i, 9))),
                );
            } else {
                let along = (b - a) / n;
                let size = v(along.x.abs().max(0.5), 0.17, along.z.abs().max(0.5));
                s = s.on(q, size, grit(p::PAPER));
            }
        }
    }
    if stones {
        for (x, z, r) in [(-0.1, -0.1, 0.28), (0.2, 0.18, 0.2)] {
            s = s.turned(
                v(x * w, 0.1, z * d),
                &[(r, 0.0), (0.0, 0.03)],
                8,
                leaves(p::GRASS),
            );
        }
        blossom(
            &mut s.0,
            v(-0.1 * w, 0.18, -0.1 * d),
            Vec3::Y,
            0.15,
            cloth(p::BLOSSOM),
            paint(p::MONEY),
        );
        for i in 0..4 {
            let q = v(
                sx * half.x * 0.8 - 0.13 * i as f32 * sx,
                0.0,
                sz * half.z * 0.84,
            );
            s = s
                .stick(
                    q,
                    q + v(0.04, 0.8 + 0.15 * (i % 2) as f32, 0.02),
                    0.03,
                    1.0,
                    leaves(p::GRASS),
                )
                .stick(
                    q + v(0.04, 0.72, 0.02),
                    q + v(0.05, 0.98, 0.02),
                    0.08,
                    1.0,
                    cloth(p::WOOD_DARK),
                );
        }
    }
    s.done()
}

/// Round fountain with a second bowl; the mansion's is larger.
pub fn fountain(r: f32) -> Mesh {
    let stone = grit(p::PATH_STONE.mix(p::CLOUD, 0.35));
    let water = shiny(p::PIPE_WATER.mix(p::CLOUD, 0.3));
    let mut s = Shape::new()
        .turned(
            Vec3::ZERO,
            &[
                (r, 0.0),
                (r, 0.36),
                (r * 1.05, 0.38),
                (r * 1.05, 0.5),
                (r * 0.9, 0.5),
                (r * 0.9, 0.3),
            ],
            16,
            stone,
        )
        .turned(
            v(0.0, 0.38, 0.0),
            &[(r * 0.92, 0.0), (0.0, 0.02)],
            16,
            water,
        )
        .turned(
            Vec3::ZERO,
            &[
                (r * 0.2, 0.3),
                (r * 0.1, r * 0.4),
                (r * 0.12, r * 0.62),
                (r * 0.42, r * 0.78),
                (r * 0.44, r * 0.84),
                (r * 0.36, r * 0.82),
                (0.0, r * 0.8),
            ],
            12,
            stone,
        )
        .turned(
            v(0.0, r * 0.82, 0.0),
            &[(r * 0.38, 0.0), (0.0, 0.02)],
            12,
            water,
        )
        .turned(
            v(0.0, r * 0.8, 0.0),
            &[(r * 0.08, 0.0), (r * 0.06, r * 0.3), (0.0, r * 0.32)],
            8,
            stone,
        );
    // A stone fish that spouts.
    s = s.blob(v(0.0, r * 1.2, 0.0), v(r * 0.12, r * 0.17, r * 0.1), stone);
    let jet = shiny(p::CLOUD.mix(p::PIPE_WATER, 0.2));
    for i in 0..8 {
        let a = (i as f32 + 0.5) * TAU / 8.0;
        let at = |t: f32| {
            let y = 0.4 + r * (0.96 + 0.62 * t - 1.58 * t * t);
            v(a.cos() * r * 0.68 * t, y, a.sin() * r * 0.68 * t)
        };
        for k in 0..4 {
            let (from, to) = (at(k as f32 / 4.0), at((k + 1) as f32 / 4.0));
            s = s.stick(from, to, 0.03 + 0.008 * k as f32, 1.25, jet);
        }
    }
    s.done()
}

pub fn statue() -> Mesh {
    // A proud stone hedgehog in a cape.
    let stone = grit(p::CONCRETE.mix(p::CLOUD, 0.3));
    let mut s = Shape::new()
        .tub(Vec3::ZERO, v(0.9, 0.75, 0.9), 0.85, stone)
        .on(v(0.0, 0.74, 0.0), v(0.95, 0.12, 0.95), stone)
        .turned(
            v(0.0, 0.86, 0.0),
            &[(0.26, 0.0), (0.36, 0.28), (0.26, 0.62), (0.0, 0.7)],
            9,
            stone,
        )
        .blob(v(0.0, 1.62, 0.02), v(0.26, 0.24, 0.26), stone)
        .stick(v(0.0, 1.58, 0.2), v(0.0, 1.54, 0.5), 0.2, 0.25, stone)
        .ball(v(0.0, 1.54, 0.5), 0.05, stone)
        .stick(v(0.28, 1.35, 0.0), v(0.52, 1.95, 0.1), 0.12, 0.8, stone)
        .stick(v(-0.28, 1.35, 0.0), v(-0.36, 1.02, 0.22), 0.12, 0.8, stone);
    for i in 0..9 {
        let (a, y) = (
            -0.9 + 1.8 * (i % 3) as f32 / 2.0,
            1.15 + (i / 3) as f32 * 0.28,
        );
        let out = v(a.sin(), 0.35, -a.cos());
        s = s.stick(
            v(0.0, y, 0.0) + out * 0.2,
            v(0.0, y, 0.0) + out * 0.5,
            0.13,
            0.1,
            stone,
        );
    }
    s.done()
}

pub fn urn() -> Mesh {
    let stone = grit(p::PATH_STONE.mix(p::CLOUD, 0.3));
    let mut s = Shape::new()
        .on(Vec3::ZERO, v(0.5, 0.4, 0.5), stone)
        .turned(
            v(0.0, 0.4, 0.0),
            &[
                (0.16, 0.0),
                (0.08, 0.1),
                (0.28, 0.36),
                (0.33, 0.52),
                (0.0, 0.5),
            ],
            9,
            stone,
        )
        .blob(v(0.0, 1.02, 0.0), v(0.32, 0.22, 0.32), leaves(p::HEDGE));
    for a in [0.3f32, 1.6, 2.9, 4.2, 5.5] {
        blossom(
            &mut s.0,
            v(a.cos() * 0.24, 1.17, a.sin() * 0.24),
            v(a.cos() * 0.5, 1.0, a.sin() * 0.5),
            0.12,
            cloth(p::DOOR_RED),
            paint(p::MONEY),
        );
    }
    s.done()
}

/// Old street lamp, lit.
pub fn street_lamp() -> Mesh {
    let iron = shiny(p::CABLE_BLACK.mix(p::ROOF_SLATE, 0.35));
    Shape::new()
        .turned(
            Vec3::ZERO,
            &[
                (0.2, 0.0),
                (0.16, 0.3),
                (0.07, 0.4),
                (0.05, 2.5),
                (0.12, 2.6),
                (0.0, 2.6),
            ],
            7,
            iron,
        )
        .slab(v(0.0, 2.3, 0.0), v(0.7, 0.05, 0.05), iron)
        .turned(
            v(0.0, 2.6, 0.0),
            &[(0.12, 0.0), (0.2, 0.42), (0.0, 0.42)],
            6,
            glow(p::WINDOW_GLOW),
        )
        .turned(
            v(0.0, 3.02, 0.0),
            &[(0.27, 0.0), (0.08, 0.2), (0.0, 0.34)],
            6,
            iron,
        )
        .tilt(0.0, 0.0, 0.04)
        .done()
}

pub fn bench(c: Rgb) -> Mesh {
    let iron = shiny(p::METAL_DARK);
    let mut s = Shape::new();
    for x in [-0.7, 0.7] {
        s = s
            .stick(v(x, 0.0, 0.2), v(x, 0.45, 0.16), 0.07, 1.0, iron)
            .stick(v(x, 0.0, -0.28), v(x, 0.95, -0.24), 0.07, 1.0, iron);
    }
    for (y, z) in [(0.46, 0.14), (0.46, -0.06), (0.7, -0.2), (0.88, -0.24)] {
        let size = if y < 0.5 {
            v(1.7, 0.05, 0.17)
        } else {
            v(1.7, 0.13, 0.05)
        };
        s = s.slab(v(0.0, y, z), size, wood(c));
    }
    s.done()
}

pub fn bins() -> Mesh {
    let mut s = Shape::new();
    for (x, c) in [(-0.36, p::HEDGE), (0.36, p::WALL_NAVY)] {
        s = s
            .tub(v(x, 0.05, 0.0), v(0.52, 0.86, 0.56), 1.12, paint(c))
            .tub(
                v(x, 0.9, 0.0),
                v(0.64, 0.12, 0.7),
                0.85,
                paint(c.shade(1.15)),
            )
            .with(
                &wheel(0.1, 0.06, p::METAL).0,
                v(x - 0.2, 0.1, -0.3),
                FRAC_PI_2,
            )
            .with(
                &wheel(0.1, 0.06, p::METAL).0,
                v(x + 0.2, 0.1, -0.3),
                FRAC_PI_2,
            );
    }
    s.slab(v(-0.3, 1.04, 0.1), v(0.4, 0.05, 0.3), cloth(p::PAPER))
        .done()
}

pub fn bicycle(c: Rgb) -> Mesh {
    let tube = shiny(c);
    let dark = paint(p::CABLE_BLACK);
    let ring = |s: Shape, x: f32| {
        (0..10).fold(s, |s, i| {
            let at = |i: i32| {
                let a = i as f32 * TAU / 10.0;
                v(x + a.cos() * 0.33, 0.35 + a.sin() * 0.33, 0.0)
            };
            s.stick(at(i), at(i + 1), 0.045, 1.0, dark)
        })
    };
    let (rear, front, seat, head, crank) = (
        v(-0.52, 0.35, 0.0),
        v(0.52, 0.35, 0.0),
        v(-0.2, 0.86, 0.0),
        v(0.36, 0.86, 0.0),
        v(-0.06, 0.34, 0.0),
    );
    let mut s = ring(ring(Shape::new(), -0.52), 0.52);
    for (a, b) in [
        (rear, seat),
        (rear, crank),
        (crank, seat),
        (crank, head),
        (seat, head),
        (head, front),
        (head, head + v(-0.03, 0.2, 0.0)),
    ] {
        s = s.stick(a, b, 0.045, 1.0, tube);
    }
    s.on(
        seat + v(-0.02, 0.05, 0.0),
        v(0.28, 0.07, 0.15),
        wood(p::WOOD_DARK),
    )
    .slab(head + v(-0.03, 0.2, 0.0), v(0.05, 0.05, 0.5), dark)
    .on(
        front + v(-0.06, 0.5, 0.0),
        v(0.3, 0.22, 0.34),
        cloth(p::HAY),
    )
    .tilt(0.1, 0.0, 0.0)
    .done()
}

/// Red letter box for the street.
pub fn pillar_box() -> Mesh {
    let red = shiny(p::DOOR_RED);
    Shape::new()
        .turned(
            Vec3::ZERO,
            &[
                (0.3, 0.0),
                (0.26, 0.12),
                (0.26, 1.1),
                (0.32, 1.14),
                (0.3, 1.26),
                (0.0, 1.38),
            ],
            10,
            red,
        )
        .slab(v(0.0, 0.98, 0.25), v(0.3, 0.05, 0.05), paint(p::INK))
        .slab(v(0.0, 0.7, 0.25), v(0.2, 0.26, 0.04), paint(p::PAPER))
        .done()
}

pub fn hay_stack() -> Mesh {
    Shape::new()
        .with(&bale().0, v(-0.6, 0.0, 0.1), 0.1)
        .with(&bale().0, v(0.62, 0.0, 0.0), -0.12)
        .with(&bale().0, v(0.0, 0.61, 0.05), 0.3)
        .done()
}

pub fn pumpkins() -> Mesh {
    let mut s = Shape::new();
    for (x, z, r) in [(-0.45, 0.1, 0.3), (0.15, -0.15, 0.4), (0.62, 0.3, 0.24)] {
        let fruit = Shape::new()
            .blob(
                v(0.0, r * 0.75, 0.0),
                v(r, r * 0.78, r),
                paint(p::PIPE_COPPER),
            )
            .bend(|p| {
                let k = 1.0 + 0.07 * (p.z.atan2(p.x) * 7.0).cos();
                v(p.x * k, p.y, p.z * k)
            })
            .stick(
                v(0.0, r * 1.42, 0.0),
                v(0.05, r * 1.85, 0.0),
                r * 0.25,
                0.7,
                leaves(p::HEDGE),
            );
        s = s.with(&fruit.0, v(x, 0.0, z), x * 5.0);
    }
    s.done()
}

pub fn milk_churns() -> Mesh {
    let mut s = Shape::new();
    for (x, z) in [(-0.3, 0.0), (0.26, 0.12)] {
        s = s.turned(
            v(x, 0.0, z),
            &[
                (0.2, 0.0),
                (0.22, 0.5),
                (0.12, 0.66),
                (0.17, 0.74),
                (0.16, 0.8),
                (0.0, 0.82),
            ],
            9,
            shiny(p::METAL),
        );
    }
    s.done()
}

pub fn tractor(c: Rgb) -> Mesh {
    let body = shiny(c);
    let mut s = Shape::new()
        .tub(v(0.0, 0.62, 0.72), v(0.78, 0.62, 1.5), 0.9, body)
        .on(v(0.0, 0.5, -0.5), v(0.95, 0.36, 1.1), body)
        .on(
            v(0.0, 0.86, -0.62),
            v(0.55, 0.13, 0.5),
            paint(p::CABLE_BLACK),
        )
        .on(
            v(0.0, 0.92, -0.88),
            v(0.55, 0.45, 0.12),
            paint(p::CABLE_BLACK),
        )
        .slab(v(0.0, 0.92, 1.48), v(0.56, 0.4, 0.05), paint(p::METAL_DARK))
        .stick(
            v(0.24, 1.2, 0.95),
            v(0.24, 1.85, 0.95),
            0.1,
            1.0,
            paint(p::METAL_DARK),
        )
        .stick(
            v(0.0, 1.1, 0.0),
            v(0.0, 1.42, -0.26),
            0.06,
            1.0,
            paint(p::METAL_DARK),
        )
        .slab(
            v(0.0, 1.43, -0.27),
            v(0.42, 0.05, 0.36),
            paint(p::CABLE_BLACK),
        );
    for x in [-1.0f32, 1.0] {
        s = s
            .stick(
                v(x * 0.52, 0.7, -1.0),
                v(x * 0.52, 2.1, -0.94),
                0.07,
                1.0,
                paint(p::METAL_DARK),
            )
            .stick(
                v(x * 0.52, 0.8, 0.04),
                v(x * 0.52, 2.1, -0.06),
                0.07,
                1.0,
                paint(p::METAL_DARK),
            )
            .with(
                &wheel(0.72, 0.36, p::WALL_BUTTER).0,
                v(x * 0.72, 0.72, -0.6),
                FRAC_PI_2,
            )
            .with(
                &wheel(0.4, 0.24, p::WALL_BUTTER).0,
                v(x * 0.56, 0.4, 1.0),
                FRAC_PI_2,
            )
            .ball(v(x * 0.27, 1.06, 1.5), 0.1, shiny(p::EYE_WHITE));
    }
    s.on(v(0.0, 2.08, -0.5), v(1.24, 0.1, 1.25), body).done()
}

/// Wind pump on a lattice tower.
pub fn wind_pump() -> Mesh {
    let steel = shiny(p::METAL);
    let mut s = Shape::new();
    let h = 6.4;
    let leg = |i: usize, t: f32| {
        let (x, z) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i % 4];
        let k = 0.85 - 0.7 * t;
        v(x * k, h * t, z * k)
    };
    for i in 0..4 {
        s = s.stick(leg(i, -0.01), leg(i, 1.0), 0.1, 0.8, steel);
        for t in [0.02, 0.36, 0.68] {
            s = s.stick(leg(i, t), leg(i + 1, t + 0.3), 0.045, 1.0, steel);
        }
    }
    let hub = v(0.0, h + 0.15, 0.35);
    for i in 0..10 {
        let a = i as f32 * TAU / 10.0;
        let (out, side) = (v(a.cos(), a.sin(), 0.0), v(-a.sin(), a.cos(), 0.3) * 0.2);
        let c = if i % 2 == 0 {
            p::TRIM_CREAM
        } else {
            p::DOOR_RED
        };
        s = s.sheet(
            [
                hub + out * 0.35 - side * 0.5,
                hub + out * 1.35 - side,
                hub + out * 1.35 + side,
                hub + out * 0.35 + side * 0.5,
            ],
            paint(c),
        );
    }
    s.ball(hub, 0.16, steel)
        .stick(hub, v(0.0, h + 0.15, -1.3), 0.07, 1.0, steel)
        .sheet(
            [
                v(0.0, h - 0.2, -1.2),
                v(0.0, h - 0.35, -2.0),
                v(0.0, h + 0.65, -2.0),
                v(0.0, h + 0.5, -1.2),
            ],
            paint(p::DOOR_RED),
        )
        .done()
}

/// Long low seat to sunbathe on.
pub fn lounger(c: Rgb) -> Mesh {
    let white = paint(p::EYE_WHITE);
    Shape::new()
        .legs(0.28, 0.8, 0.24, 0.07, white)
        .slab(v(0.0, 0.26, 0.22), v(0.7, 0.07, 1.5), white)
        .on(v(0.0, 0.29, 0.22), v(0.62, 0.12, 1.46), cloth(c))
        .with(
            &Shape::new()
                .slab(v(0.0, 0.0, -0.36), v(0.64, 0.13, 0.76), cloth(c))
                .tilt(0.7, 0.0, 0.0)
                .0,
            v(0.0, 0.34, -0.5),
            0.0,
        )
        .tub(
            v(0.0, 0.62, -0.92),
            v(0.4, 0.13, 0.16),
            0.8,
            cloth(p::TRIM_CREAM),
        )
        .done()
}

/// Modern art: three rings that nobody understands.
pub fn sculpture() -> Mesh {
    let mut s = Shape::new().on(Vec3::ZERO, v(1.1, 0.35, 1.1), grit(p::CONCRETE));
    for (k, (r, y, c)) in [
        (0.75, 1.1, p::WALL_CORAL),
        (0.5, 1.75, p::WALL_BUTTER),
        (0.32, 2.3, p::WALL_TEAL),
    ]
    .into_iter()
    .enumerate()
    {
        let n = 14;
        let turn = k as f32 * 0.9 + 0.3;
        for i in 0..n {
            let at = |i: i32| {
                let a = i as f32 * TAU / n as f32;
                v(
                    a.cos() * r * turn.cos(),
                    y + a.sin() * r,
                    a.cos() * r * turn.sin(),
                )
            };
            s = s.stick(at(i), at(i + 1), 0.17, 1.0, shiny(c));
        }
    }
    s.done()
}

/// Ball of light on the lawn.
pub fn globe() -> Mesh {
    Shape::new()
        .drum(Vec3::ZERO, 0.16, 0.12, 8, shiny(p::METAL_DARK))
        .turned(
            v(0.0, 0.34, 0.0),
            &[
                (0.12, -0.24),
                (0.24, -0.12),
                (0.27, 0.0),
                (0.24, 0.12),
                (0.13, 0.23),
                (0.0, 0.27),
            ],
            9,
            glow(p::WINDOW_GLOW),
        )
        .done()
}

/// Steps up to a door, `h` high. The door is behind them.
pub fn steps(h: f32, w: f32, c: Rgb) -> Mesh {
    let n = (h / 0.24).ceil().max(1.0);
    let mut s = Shape::new();
    // A long flight is steeper, so that it stays close to the house.
    let deep = if h > 1.0 { 0.24 } else { 0.3 };
    for i in 0..n as i32 {
        let y = h * (i + 1) as f32 / n;
        let z = (n - 1.0 - i as f32) * deep + deep * 0.5;
        s = s.slab(
            v(0.0, y - 0.045, z),
            v(w, 0.09, deep + 0.05),
            wood(c.shade(0.94 + 0.05 * (i % 3) as f32)),
        );
    }
    for x in [-w * 0.46, w * 0.46] {
        s = s.stick(
            v(x, 0.0, n * deep),
            v(x, h - 0.05, 0.0),
            0.12,
            1.0,
            wood(p::WOOD_DARK),
        );
        if h > 1.0 {
            s = s.stick(
                v(x, 0.85, n * deep),
                v(x, h + 0.85, 0.05),
                0.07,
                1.0,
                wood(p::TRIM_CREAM),
            );
            for t in [0.02, 0.5, 0.98] {
                let foot = v(x, (h - 0.05) * t, n * deep * (1.0 - t));
                s = s.stick(foot, foot + Vec3::Y * 0.9, 0.07, 1.0, pole(p::TRIM_CREAM));
            }
        }
    }
    s.done()
}

/// Piece of clipped hedge along X.
pub fn box_hedge(w: f32, h: f32, d: f32, seed: u32) -> Mesh {
    hedge(v(w * 0.52, h * 0.5, d * 0.5), seed)
}

/// Satellite dish on a pole.
pub fn dish() -> Mesh {
    let bowl = Shape::new()
        .turned(
            Vec3::ZERO,
            &[
                (0.0, 0.0),
                (0.4, 0.1),
                (0.62, 0.26),
                (0.38, 0.13),
                (0.0, 0.04),
            ],
            12,
            shiny(p::CLOUD),
        )
        .stick(
            v(0.0, 0.05, 0.0),
            v(0.0, 0.5, 0.0),
            0.04,
            1.0,
            shiny(p::METAL_DARK),
        )
        .tilt(0.9, 0.0, 0.0);
    Shape::new()
        .stick(
            v(0.0, -0.1, 0.0),
            v(0.0, 1.1, 0.0),
            0.1,
            1.0,
            shiny(p::METAL_DARK),
        )
        .with(&bowl.0, v(0.0, 1.15, 0.0), 0.0)
        .done()
}

/// Coloured lamps on a wire between two posts, along X.
pub fn fairy_lights(w: f32) -> Mesh {
    let mut s = Shape::new();
    let post = pole(p::WOOD_DARK);
    for x in [-w * 0.5, w * 0.5] {
        s = s.stick(v(x, -0.1, 0.0), v(x * 1.02, 2.3, 0.0), 0.09, 0.9, post);
    }
    let at = |t: f32| v(w * (t - 0.5), 2.25 - 2.4 * t * (1.0 - t), 0.0);
    let n = (w / 0.5) as i32;
    for i in 0..n {
        let (a, b) = (at(i as f32 / n as f32), at((i + 1) as f32 / n as f32));
        s = s.stick(a, b, 0.02, 1.0, paint(p::CABLE_BLACK));
        if i > 0 {
            let c = [p::WINDOW_GLOW, p::WALL_CORAL, p::WALL_MINT][i as usize % 3];
            s = s.ball(a - Vec3::Y * 0.08, 0.075, glow(c));
        }
    }
    s.done()
}

/// A pine table with benches fixed to it.
pub fn picnic_table() -> Mesh {
    let mut s = Shape::new();
    for x in [-0.6, 0.6] {
        s = s
            .stick(
                v(x, 0.0, -0.62),
                v(x, 0.74, 0.2),
                0.09,
                1.0,
                wood(p::WOOD_DARK),
            )
            .stick(
                v(x, 0.0, 0.62),
                v(x, 0.74, -0.2),
                0.09,
                1.0,
                wood(p::WOOD_DARK),
            )
            .slab(v(x, 0.4, 0.0), v(0.08, 0.08, 1.5), wood(p::WOOD_DARK));
    }
    s = s.slab(v(0.0, 0.76, 0.0), v(1.7, 0.07, 0.74), wood(p::WOOD_LIGHT));
    for z in [-0.68, 0.68] {
        s = s.slab(v(0.0, 0.46, z), v(1.7, 0.06, 0.28), wood(p::WOOD_LIGHT));
    }
    s.turned(
        v(0.3, 0.8, 0.0),
        &[(0.09, 0.0), (0.11, 0.2), (0.0, 0.2)],
        7,
        shiny(p::DOOR_RED),
    )
    .done()
}
