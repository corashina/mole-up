//! What stands in the rooms. Everything has its back at the wall, faces +Z and stands on `y = 0`.
//! It is decoration: nothing here pays or blocks anybody.

use glam::Vec3;
use mole_art::house::kit::noise;
use mole_art::mesh::Mesh;
use mole_art::palette::{self as p, Rgb};

use crate::shape::{Shape, cloth, glow, grit, leaves, paint, pole, shiny, v, wood};

/// Where in a room a piece of furniture goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Wall,
    Middle,
    Ceiling,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub mesh: Mesh,
    pub spot: Spot,
    /// Room it takes along the wall and into the room.
    pub width: f32,
    pub depth: f32,
}

fn item(shape: Shape, spot: Spot) -> Item {
    let mesh = shape.done();
    let (lo, hi) = mesh.bounds().unwrap_or_default();
    Item {
        width: 2.0 * hi.x.max(-lo.x),
        depth: 2.0 * hi.z.max(-lo.z),
        mesh,
        spot,
    }
}

fn wall(shape: Shape) -> Item {
    item(shape, Spot::Wall)
}

fn middle(shape: Shape) -> Item {
    item(shape, Spot::Middle)
}

fn ceiling(shape: Shape) -> Item {
    item(shape, Spot::Ceiling)
}

const BOOKS: [Rgb; 5] = [
    p::DOOR_RED,
    p::WALL_BUTTER,
    p::WALL_TEAL,
    p::WALL_LILAC,
    p::WALL_CORAL,
];

pub fn bed(w: f32, quilt: Rgb) -> Item {
    let dark = wood(p::WOOD_DARK);
    let l = 2.0;
    let mut s = Shape::new()
        .tub(v(0.0, 0.14, 0.0), v(w, 0.26, l), 1.0, dark)
        .tub(v(0.0, 0.0, -l * 0.5), v(w + 0.12, 1.15, 0.14), 0.86, dark)
        .tub(v(0.0, 0.0, l * 0.5), v(w + 0.12, 0.62, 0.12), 0.9, dark)
        .on(
            v(0.0, 0.38, 0.02),
            v(w * 0.94, 0.2, l * 0.92),
            cloth(p::CLOUD),
        )
        .on(
            v(0.0, 0.42, 0.28),
            v(w * 1.02, 0.22, l * 0.62),
            cloth(quilt),
        );
    let pillows: &[f32] = if w < 1.3 { &[0.0] } else { &[-0.25, 0.25] };
    for x in pillows {
        s = s.tub(
            v(x * w, 0.56, -l * 0.33),
            v(0.52, 0.16, 0.36),
            0.8,
            cloth(p::TRIM_CREAM),
        );
    }
    for i in 0..3 {
        // Stripes across the quilt.
        let z = 0.06 + i as f32 * 0.24;
        s = s.slab(
            v(0.0, 0.642, z),
            v(w * 0.98, 0.012, 0.09),
            cloth(p::TRIM_CREAM),
        );
    }
    wall(s)
}

/// Two beds, one above the other, with a ladder.
pub fn bunk(quilt: Rgb, other: Rgb) -> Item {
    let post = pole(p::WOOD_LIGHT);
    let mut s = Shape::new();
    for (x, z) in [(-0.95, -0.42), (0.95, -0.42), (-0.95, 0.42), (0.95, 0.42)] {
        s = s.stick(v(x, 0.0, z), v(x, 1.95, z), 0.1, 1.0, post);
    }
    for (y, c) in [(0.3, quilt), (1.25, other)] {
        s = s
            .on(v(0.0, y, 0.0), v(1.9, 0.12, 0.86), wood(p::WOOD_LIGHT))
            .on(v(0.1, y + 0.12, 0.0), v(1.6, 0.17, 0.8), cloth(c))
            .tub(
                v(-0.72, y + 0.12, 0.0),
                v(0.36, 0.22, 0.6),
                0.8,
                cloth(p::CLOUD),
            );
    }
    for x in [0.35, 0.7] {
        s = s.stick(v(x, 0.0, 0.62), v(x, 1.6, 0.47), 0.06, 1.0, post);
    }
    for i in 0..4 {
        let y = 0.3 + i as f32 * 0.34;
        s = s.slab(v(0.525, y, 0.6 - y * 0.09), v(0.36, 0.05, 0.05), post);
    }
    wall(s)
}

/// A bed with posts, a roof and curtains.
pub fn four_poster(quilt: Rgb) -> Item {
    let gold = shiny(p::MONEY);
    let mut s = Shape(bed(1.7, quilt).mesh);
    for (x, z) in [(-0.9, -1.0), (0.9, -1.0), (-0.9, 1.0), (0.9, 1.0)] {
        s = s
            .stick(v(x, 0.0, z), v(x, 2.05, z), 0.11, 0.8, pole(p::WOOD_DARK))
            .ball(v(x, 2.32, z), 0.08, gold);
    }
    s = s.tub(v(0.0, 2.02, 0.0), v(2.05, 0.2, 2.25), 1.04, cloth(quilt));
    for x in [-0.86, 0.86] {
        s = s.slab(
            v(x, 1.2, -0.72),
            v(0.1, 1.66, 0.5),
            cloth(quilt.shade(0.85)),
        );
    }
    wall(s)
}

pub fn sofa(w: f32, c: Rgb) -> Item {
    let mut s = Shape::new()
        .on(v(0.0, 0.12, 0.0), v(w, 0.32, 0.86), cloth(c.shade(0.8)))
        .tub(v(0.0, 0.3, -0.34), v(w, 0.74, 0.26), 0.92, cloth(c));
    for side in [-1.0, 1.0] {
        s = s
            .tub(
                v(side * (w * 0.5 - 0.02), 0.08, 0.0),
                v(0.26, 0.62, 0.92),
                0.9,
                cloth(c.shade(0.92)),
            )
            .on(
                v(side * w * 0.21, 0.42, 0.07),
                v(w * 0.4, 0.17, 0.66),
                cloth(c.shade(1.08)),
            );
    }
    s = s.tub(
        v(-w * 0.26, 0.58, -0.08),
        v(0.38, 0.34, 0.16),
        0.75,
        cloth(p::WALL_BUTTER),
    );
    wall(s)
}

pub fn armchair(c: Rgb) -> Item {
    sofa(0.95, c)
}

fn stool(s: Shape, at: Vec3) -> Shape {
    let mut one = Shape::new().legs(0.13, 0.13, 0.42, 0.055, pole(p::WOOD_DARK));
    one = one.on(v(0.0, 0.4, 0.0), v(0.4, 0.08, 0.4), wood(p::WALL_CORAL));
    s.with(&one.0, at, at.x * 3.0)
}

/// Table with stools and something to eat.
pub fn table(w: f32) -> Item {
    let mut s = Shape::new()
        .legs(w * 0.42, 0.32, 0.72, 0.09, pole(p::WOOD_DARK))
        .on(v(0.0, 0.7, 0.0), v(w, 0.09, 0.9), wood(p::WOOD_LIGHT))
        .turned(
            v(-w * 0.2, 0.79, 0.05),
            &[(0.17, 0.0), (0.2, 0.05), (0.0, 0.06)],
            8,
            shiny(p::CLOUD),
        )
        .drum(v(w * 0.18, 0.79, -0.1), 0.08, 0.17, 7, shiny(p::DOOR_RED));
    let count = (w / 0.8).round().max(1.0);
    for i in 0..count as i32 {
        let x = w * ((i as f32 + 0.5) / count - 0.5);
        s = stool(s, v(x, 0.0, 0.72));
        s = stool(s, v(x + 0.06, 0.0, -0.72));
    }
    middle(s)
}

/// A long table laid for guests that never came.
pub fn banquet(w: f32) -> Item {
    let gold = shiny(p::MONEY);
    let mut s = Shape::new()
        .tub(
            v(0.0, 0.0, 0.0),
            v(w * 0.96, 0.74, 0.9),
            1.02,
            cloth(p::CLOUD),
        )
        .on(v(0.0, 0.73, 0.0), v(w, 0.07, 1.0), cloth(p::DOOR_RED));
    let count = (w / 0.75) as i32;
    for i in 0..count {
        let x = w * ((i as f32 + 0.5) / count as f32 - 0.5);
        for z in [-1.0f32, 1.0] {
            s = s
                .with(
                    &Shape::new()
                        .brick(Vec3::ZERO, v(0.42, 0.44, 0.42), cloth(p::WALL_NAVY))
                        .0,
                    v(x, 0.0, z * 0.86),
                    if z > 0.0 { 0.0 } else { std::f32::consts::PI },
                )
                .tub(
                    v(x, 0.4, z * 1.04),
                    v(0.44, 0.75, 0.1),
                    0.85,
                    wood(p::WOOD_DARK),
                )
                .panel(
                    [(-0.12, 0.12), (0.12, 0.12), (0.12, -0.12), (-0.12, -0.12)]
                        .map(|(a, b)| v(x + a, 0.815, z * 0.32 + b)),
                    gold,
                );
        }
    }
    s = s.stick(v(0.0, 0.8, 0.0), v(0.0, 1.15, 0.0), 0.07, 0.7, gold);
    for x in [-0.22, 0.0, 0.22] {
        s = s
            .stick(
                v(x, 1.12, 0.0),
                v(x, 1.36, 0.0),
                0.05,
                1.0,
                paint(p::TRIM_CREAM),
            )
            .brick(v(x, 1.36, 0.0), v(0.07, 0.12, 0.07), glow(p::WINDOW_GLOW));
    }
    middle(s)
}

pub fn stove() -> Item {
    let iron = shiny(p::METAL_DARK);
    wall(
        Shape::new()
            .on(v(0.0, 0.1, 0.0), v(0.84, 0.78, 0.62), shiny(p::WALL_BUTTER))
            .on(v(0.0, 0.86, 0.0), v(0.94, 0.08, 0.7), iron)
            .slab(v(0.0, 0.5, 0.32), v(0.56, 0.42, 0.05), shiny(p::TRIM_CREAM))
            .slab(
                v(0.0, 0.52, 0.35),
                v(0.36, 0.18, 0.03),
                glow(p::WINDOW_GLOW.mix(p::PIPE_COPPER, 0.5)),
            )
            .drum(v(0.2, 0.94, 0.0), 0.17, 0.24, 8, shiny(p::PIPE_COPPER))
            .stick(v(-0.25, 0.9, -0.2), v(-0.25, 1.9, -0.2), 0.14, 1.0, iron),
    )
}

/// Kitchen units with a sink.
pub fn counter(w: f32, c: Rgb) -> Item {
    let mut s = Shape::new()
        .on(v(0.0, 0.08, 0.0), v(w, 0.8, 0.56), paint(c))
        .on(
            v(0.0, 0.86, 0.02),
            v(w + 0.06, 0.07, 0.64),
            wood(p::WOOD_LIGHT),
        );
    let doors = (w / 0.5).round() as i32;
    for i in 0..doors {
        let x = w * ((i as f32 + 0.5) / doors as f32 - 0.5);
        s = s
            .face(
                v(x, 0.47, 0.285),
                w / doors as f32 - 0.08,
                0.62,
                paint(c.shade(1.12)),
            )
            .slab(v(x + 0.12, 0.66, 0.3), v(0.04, 0.12, 0.03), shiny(p::METAL));
    }
    let tap = shiny(p::METAL);
    s = s
        .slab(
            v(0.0, 0.935, 0.03),
            v(0.5, 0.015, 0.36),
            shiny(p::METAL_DARK),
        )
        .stick(v(0.0, 0.93, -0.2), v(0.0, 1.2, -0.2), 0.05, 1.0, tap)
        .stick(v(0.0, 1.18, -0.2), v(0.0, 1.14, 0.0), 0.05, 0.9, tap);
    wall(s)
}

pub fn fridge(c: Rgb) -> Item {
    wall(
        Shape::new()
            .on(Vec3::ZERO, v(0.74, 1.72, 0.66), shiny(c))
            .slab(
                v(0.0, 1.18, 0.335),
                v(0.76, 0.03, 0.03),
                shiny(p::METAL_DARK),
            )
            .slab(v(0.28, 1.4, 0.36), v(0.05, 0.28, 0.05), shiny(p::METAL))
            .slab(v(0.28, 0.85, 0.36), v(0.05, 0.4, 0.05), shiny(p::METAL))
            .face(v(-0.12, 1.45, 0.34), 0.2, 0.16, paint(p::WALL_BUTTER)),
    )
}

/// Shelves with books, or jars for a cellar.
pub fn shelf(w: f32, jars: bool) -> Item {
    let dark = wood(p::WOOD_DARK);
    let mut s = Shape::new();
    for x in [-w * 0.5, w * 0.5] {
        s = s.slab(v(x, 0.95, 0.0), v(0.07, 1.9, 0.34), dark);
    }
    for row in 0..4 {
        let y = 0.12 + row as f32 * 0.52;
        s = s.slab(v(0.0, y, 0.0), v(w, 0.06, 0.32), dark);
        let mut x = -w * 0.5 + 0.08;
        let mut k = row * 9;
        while row < 3 && x < w * 0.5 - 0.22 {
            let n = noise(7, k, row);
            let c = BOOKS[(k as usize * 3 + row as usize) % 5];
            if jars {
                s = s.brick(
                    v(x + 0.1, y + 0.03, 0.02),
                    v(0.16, 0.2 + 0.1 * n, 0.16),
                    shiny(c),
                );
                x += 0.27;
            } else {
                let width = 0.16 + 0.22 * n;
                s = s.brick(
                    v(x + width * 0.5, y + 0.03, 0.0),
                    v(width, 0.28 + 0.12 * n, 0.24),
                    paint(c),
                );
                x += width + if n > 0.7 { 0.14 } else { 0.015 };
            }
            k += 1;
        }
    }
    wall(s)
}

pub fn wardrobe(c: Rgb) -> Item {
    let gold = shiny(p::MONEY);
    wall(
        Shape::new()
            .tub(v(0.0, 0.06, 0.0), v(1.1, 1.8, 0.55), 1.05, wood(c))
            .on(v(0.0, 1.84, 0.0), v(1.26, 0.13, 0.66), wood(c.shade(0.8)))
            .face(v(-0.27, 0.98, 0.29), 0.46, 1.5, wood(c.shade(1.15)))
            .face(v(0.27, 0.98, 0.29), 0.46, 1.5, wood(c.shade(1.15)))
            .ball(v(-0.07, 0.95, 0.31), 0.04, gold)
            .ball(v(0.07, 0.95, 0.31), 0.04, gold),
    )
}

pub fn bath() -> Item {
    let white = shiny(p::EYE_WHITE);
    let mut s = Shape::new()
        .tub(v(0.0, 0.1, 0.0), v(1.4, 0.5, 0.66), 1.14, white)
        .slab(
            v(0.0, 0.606, 0.0),
            v(1.36, 0.02, 0.6),
            shiny(p::WINDOW_GLASS),
        )
        .legs(0.5, 0.22, 0.14, 0.1, shiny(p::MONEY))
        .stick(
            v(0.72, 0.5, 0.0),
            v(0.72, 0.98, 0.0),
            0.06,
            1.0,
            shiny(p::MONEY),
        )
        .stick(
            v(0.74, 0.96, 0.0),
            v(0.52, 0.92, 0.0),
            0.06,
            1.0,
            shiny(p::MONEY),
        );
    for (x, z, r) in [
        (-0.35, 0.1, 0.17),
        (-0.12, -0.1, 0.14),
        (-0.5, -0.08, 0.12),
        (0.12, 0.08, 0.1),
    ] {
        s = s.ball(v(x, 0.64, z), r, cloth(p::CLOUD));
    }
    // A rubber duck.
    s = s
        .blob(v(0.32, 0.68, 0.0), v(0.11, 0.08, 0.08), paint(p::MONEY))
        .ball(v(0.39, 0.79, 0.0), 0.06, paint(p::MONEY));
    wall(s)
}

pub fn toilet() -> Item {
    let white = shiny(p::EYE_WHITE);
    wall(
        Shape::new()
            .turned(
                v(0.0, 0.0, 0.08),
                &[(0.16, 0.0), (0.12, 0.2), (0.24, 0.42), (0.0, 0.43)],
                9,
                white,
            )
            .drum(v(0.0, 0.42, 0.08), 0.25, 0.06, 9, wood(p::WOOD_LIGHT))
            .on(v(0.0, 0.4, -0.22), v(0.46, 0.46, 0.2), white),
    )
}

/// A chunky television with aerials.
pub fn television() -> Item {
    let mut s = Shape::new()
        .legs(0.34, 0.16, 0.34, 0.06, pole(p::WOOD_DARK))
        .on(v(0.0, 0.32, 0.0), v(0.98, 0.7, 0.48), wood(p::WOOD_LIGHT))
        .slab(
            v(-0.1, 0.68, 0.24),
            v(0.68, 0.52, 0.04),
            paint(p::CABLE_BLACK),
        )
        .face(
            v(-0.1, 0.68, 0.265),
            0.58,
            0.42,
            glow(p::WINDOW_GLASS.mix(p::SKY_TOP, 0.3)),
        )
        .face(v(-0.18, 0.6, 0.268), 0.2, 0.16, glow(p::WALL_BUTTER));
    for y in [0.82, 0.64] {
        s = s.ball(v(0.38, y, 0.25), 0.05, shiny(p::METAL));
    }
    for x in [-0.3, 0.3] {
        s = s.stick(
            v(0.0, 1.0, 0.0),
            v(x, 1.5, 0.0),
            0.025,
            1.0,
            shiny(p::METAL),
        );
    }
    wall(s)
}

pub fn lamp(shade: Rgb) -> Item {
    wall(
        Shape::new()
            .drum(Vec3::ZERO, 0.18, 0.06, 8, shiny(p::METAL_DARK))
            .stick(
                v(0.0, 0.05, 0.0),
                v(0.04, 1.4, 0.0),
                0.045,
                1.0,
                shiny(p::METAL_DARK),
            )
            .turned(
                v(0.04, 1.28, 0.0),
                &[(0.0, 0.03), (0.27, 0.0), (0.15, 0.36), (0.0, 0.37)],
                8,
                glow(shade.mix(p::WINDOW_GLOW, 0.5)),
            ),
    )
}

pub fn plant(h: f32) -> Item {
    let mut s = Shape::new().turned(
        Vec3::ZERO,
        &[(0.15, 0.0), (0.23, 0.3), (0.25, 0.36), (0.0, 0.37)],
        8,
        grit(p::PIPE_COPPER),
    );
    let leaf = leaves(p::HEDGE.mix(p::GRASS, 0.45));
    for i in 0..7 {
        let a = i as f32 * 2.4;
        let out = v(a.cos(), 0.0, a.sin());
        let side = v(-a.sin(), 0.0, a.cos()) * 0.1;
        let y = h * (0.6 + 0.4 * noise(3, i, 1));
        let (mid, tip) = (out * 0.22 + Vec3::Y * y * 0.8, out * 0.46 + Vec3::Y * y);
        s = s.sheet(
            [v(0.0, 0.3, 0.0) + out * 0.04, mid - side, tip, mid + side],
            leaf,
        );
    }
    wall(s)
}

/// A flat round or square rug.
pub fn rug(w: f32, d: f32, c: Rgb) -> Item {
    let flat = |y: f32, k: f32| {
        [v(-w, y, d), v(w, y, d), v(w, y, -d), v(-w, y, -d)]
            .map(|q| v(q.x * 0.5 * k, q.y, q.z * 0.5 * k))
    };
    middle(
        Shape::new()
            .panel(flat(0.015, 1.0), cloth(c))
            .panel(flat(0.022, 0.82), cloth(p::TRIM_CREAM))
            .panel(flat(0.029, 0.66), cloth(c.shade(1.12))),
    )
}

pub fn piano() -> Item {
    let black = shiny(p::CABLE_BLACK);
    let mut s = Shape::new()
        .on(Vec3::ZERO, v(1.5, 1.2, 0.5), black)
        .on(v(0.0, 0.62, 0.36), v(1.5, 0.12, 0.34), black)
        .legs(0.68, 0.46, 0.64, 0.08, black)
        .slab(v(0.0, 0.75, 0.38), v(1.38, 0.03, 0.24), shiny(p::EYE_WHITE))
        .face(v(0.0, 0.98, 0.27), 0.5, 0.32, paint(p::PAPER));
    for i in 0..9 {
        s = s.brick(
            v(-0.6 + i as f32 * 0.15, 0.76, 0.33),
            v(0.05, 0.03, 0.13),
            black,
        );
    }
    s = stool(s, v(0.0, 0.0, 0.95));
    wall(s)
}

/// Grandfather clock.
pub fn clock() -> Item {
    let dark = wood(p::WOOD_DARK);
    wall(
        Shape::new()
            .on(Vec3::ZERO, v(0.56, 0.4, 0.4), dark)
            .on(v(0.0, 0.38, 0.0), v(0.4, 1.1, 0.32), dark)
            .tub(v(0.0, 1.46, 0.0), v(0.56, 0.56, 0.4), 0.9, dark)
            .face(v(0.0, 1.74, 0.21), 0.36, 0.36, paint(p::PAPER))
            .slab(v(0.0, 1.78, 0.215), v(0.025, 0.14, 0.01), paint(p::INK))
            .slab(v(0.04, 1.74, 0.215), v(0.1, 0.025, 0.01), paint(p::INK))
            .face(v(0.0, 0.9, 0.165), 0.22, 0.7, shiny(p::WINDOW_GLASS))
            .ball(v(0.03, 0.72, 0.18), 0.07, shiny(p::MONEY)),
    )
}

/// Suit of armour that nobody is in.
pub fn armour() -> Item {
    let steel = shiny(p::METAL);
    wall(
        Shape::new()
            .on(Vec3::ZERO, v(0.6, 0.12, 0.5), wood(p::WOOD_DARK))
            .stick(v(-0.12, 0.1, 0.0), v(-0.1, 0.8, 0.0), 0.17, 1.1, steel)
            .stick(v(0.12, 0.1, 0.0), v(0.1, 0.8, 0.0), 0.17, 1.1, steel)
            .turned(
                v(0.0, 0.76, 0.0),
                &[
                    (0.0, 0.0),
                    (0.2, 0.04),
                    (0.28, 0.42),
                    (0.12, 0.6),
                    (0.0, 0.6),
                ],
                8,
                steel,
            )
            .stick(v(-0.32, 1.22, 0.0), v(-0.38, 0.72, 0.12), 0.12, 0.9, steel)
            .stick(v(0.32, 1.22, 0.0), v(0.4, 0.78, 0.16), 0.12, 0.9, steel)
            .turned(
                v(0.0, 1.36, 0.0),
                &[(0.14, 0.0), (0.17, 0.16), (0.1, 0.32), (0.0, 0.36)],
                8,
                steel,
            )
            .slab(v(0.0, 1.52, 0.16), v(0.2, 0.05, 0.04), paint(p::INK))
            .stick(
                v(0.0, 1.7, -0.02),
                v(0.0, 2.02, -0.16),
                0.1,
                0.3,
                cloth(p::DOOR_RED),
            )
            .stick(
                v(0.42, 0.1, 0.2),
                v(0.42, 1.95, 0.2),
                0.05,
                1.0,
                pole(p::WOOD_LIGHT),
            ),
    )
}

pub fn chandelier() -> Item {
    let gold = shiny(p::MONEY);
    let mut s = Shape::new()
        .stick(v(0.0, -0.75, 0.0), Vec3::ZERO, 0.04, 1.0, gold)
        .ball(v(0.0, -0.8, 0.0), 0.12, gold);
    for i in 0..6 {
        let a = i as f32 * std::f32::consts::TAU / 6.0;
        let out = v(a.cos() * 0.5, -0.7, a.sin() * 0.5);
        s = s
            .stick(v(0.0, -0.84, 0.0), out, 0.04, 1.0, gold)
            .stick(out, out + Vec3::Y * 0.16, 0.06, 1.0, paint(p::TRIM_CREAM))
            .brick(
                out + Vec3::Y * 0.16,
                v(0.08, 0.13, 0.08),
                glow(p::WINDOW_GLOW),
            );
    }
    ceiling(s)
}

/// A lamp that hangs on a wire.
pub fn pendant(c: Rgb) -> Item {
    ceiling(
        Shape::new()
            .stick(
                v(0.0, -0.5, 0.0),
                Vec3::ZERO,
                0.03,
                1.0,
                paint(p::CABLE_BLACK),
            )
            .turned(
                v(0.0, -0.74, 0.0),
                &[(0.0, 0.1), (0.28, 0.0), (0.1, 0.24), (0.0, 0.26)],
                8,
                shiny(c),
            )
            .ball(v(0.0, -0.7, 0.0), 0.09, glow(p::WINDOW_GLOW)),
    )
}

pub fn barrel() -> Item {
    let band = shiny(p::METAL_DARK);
    wall(
        Shape::new()
            .turned(
                Vec3::ZERO,
                &[
                    (0.28, 0.0),
                    (0.36, 0.42),
                    (0.29, 0.84),
                    (0.26, 0.84),
                    (0.0, 0.8),
                ],
                9,
                pole(p::WOOD_LIGHT),
            )
            .turned(v(0.0, 0.2, 0.0), &[(0.335, 0.0), (0.352, 0.07)], 9, band)
            .turned(v(0.0, 0.58, 0.0), &[(0.355, 0.0), (0.338, 0.07)], 9, band),
    )
}

/// Boxes that were never unpacked.
pub fn crates() -> Item {
    let mut s = Shape::new();
    for (i, (x, y, k)) in [(-0.3, 0.0, 0.62), (0.36, 0.0, 0.54), (-0.05, 0.6, 0.5)]
        .into_iter()
        .enumerate()
    {
        let c = p::WOOD_LIGHT.shade(0.9 + 0.12 * i as f32);
        s = s.on(v(x, y, 0.0), v(k, k, k), wood(c));
        for q in [0.09, k - 0.09] {
            s = s.brick(
                v(x, y + q - 0.045, k * 0.5),
                v(k + 0.02, 0.09, 0.05),
                wood(p::WOOD_DARK),
            );
        }
    }
    wall(s)
}

pub fn sacks(c: Rgb) -> Item {
    let sack = |s: Shape, x: f32, z: f32, k: f32| {
        s.turned(
            v(x, 0.0, z),
            &[
                (0.22 * k, 0.0),
                (0.3 * k, 0.2 * k),
                (0.22 * k, 0.5 * k),
                (0.07, 0.6 * k),
                (0.13, 0.7 * k),
                (0.0, 0.68 * k),
            ],
            8,
            cloth(c),
        )
    };
    let s = sack(Shape::new(), -0.28, -0.06, 1.0);
    wall(sack(sack(s, 0.3, -0.08, 1.12), 0.02, 0.28, 0.8))
}

/// Workbench with a vice, a saw and paint pots.
pub fn workbench(w: f32) -> Item {
    let mut s = Shape::new()
        .legs(w * 0.44, 0.22, 0.82, 0.11, pole(p::WOOD_DARK))
        .on(v(0.0, 0.8, 0.0), v(w, 0.1, 0.62), wood(p::WOOD_LIGHT))
        .slab(v(0.0, 0.3, 0.0), v(w * 0.92, 0.05, 0.5), wood(p::WOOD_DARK))
        .slab(v(0.0, 1.45, -0.26), v(w * 0.94, 0.72, 0.04), wood(p::ROOT))
        .on(
            v(w * 0.34, 0.9, 0.18),
            v(0.26, 0.18, 0.2),
            shiny(p::METAL_DARK),
        );
    for (i, x) in [-0.36, -0.12, 0.14].into_iter().enumerate() {
        s = s.brick(v(x * w, 0.9, -0.05), v(0.17, 0.18, 0.17), shiny(BOOKS[i]));
        s = s.brick(
            v(x * w, 0.33, 0.0),
            v(0.24, 0.2, 0.24),
            grit(p::PIPE_COPPER),
        );
    }
    for (x, l, c) in [
        (-0.35, 0.46, p::METAL),
        (-0.15, 0.36, p::DOOR_RED),
        (0.05, 0.5, p::METAL),
        (0.3, 0.4, p::WALL_BUTTER),
    ] {
        s = s
            .slab(v(x * w, 1.5, -0.22), v(0.07, l, 0.03), shiny(c))
            .slab(
                v(x * w, 1.5 + l * 0.45, -0.21),
                v(0.2, 0.09, 0.04),
                shiny(p::METAL_DARK),
            );
    }
    wall(s)
}

pub fn mower() -> Item {
    let red = shiny(p::DOOR_RED);
    let mut s = Shape::new()
        .tub(v(0.0, 0.14, 0.0), v(0.52, 0.22, 0.66), 0.9, red)
        .on(v(0.0, 0.34, 0.06), v(0.3, 0.2, 0.32), shiny(p::METAL_DARK))
        .stick(
            v(-0.2, 0.3, -0.3),
            v(-0.2, 0.98, -0.72),
            0.04,
            1.0,
            shiny(p::METAL),
        )
        .stick(
            v(0.2, 0.3, -0.3),
            v(0.2, 0.98, -0.72),
            0.04,
            1.0,
            shiny(p::METAL),
        )
        .stick(
            v(-0.24, 0.98, -0.72),
            v(0.24, 0.98, -0.72),
            0.06,
            1.0,
            paint(p::CABLE_BLACK),
        );
    for (x, z) in [(-0.29, 0.22), (0.29, 0.22), (-0.29, -0.22), (0.29, -0.22)] {
        s = s.with(
            &wheel(0.13, 0.08, p::METAL).0,
            v(x, 0.13, z),
            std::f32::consts::FRAC_PI_2,
        );
    }
    middle(s)
}

/// Upright wheel that rolls along X.
pub fn wheel(r: f32, w: f32, hub: Rgb) -> Shape {
    Shape::new()
        .turned(
            v(0.0, -w * 0.5, 0.0),
            &[(0.0, 0.0), (r, 0.0), (r, w), (0.0, w)],
            10,
            paint(p::CABLE_BLACK),
        )
        .turned(
            v(0.0, -w * 0.5 - 0.01, 0.0),
            &[
                (0.0, 0.0),
                (r * 0.5, 0.0),
                (r * 0.5, w + 0.02),
                (0.0, w + 0.02),
            ],
            8,
            shiny(hub),
        )
        .tilt(std::f32::consts::FRAC_PI_2, 0.0, 0.0)
}

/// Hay bales, stacked.
pub fn hay() -> Item {
    wall(
        Shape::new()
            .with(&bale().0, v(-0.62, 0.0, 0.0), 0.05)
            .with(&bale().0, v(0.62, 0.0, 0.02), -0.06)
            .with(&bale().0, v(0.05, 0.62, 0.0), 0.12),
    )
}

pub fn bale() -> Shape {
    let twine = cloth(p::DOOR_RED);
    Shape::new()
        .on(Vec3::ZERO, v(1.15, 0.6, 0.66), cloth(p::HAY))
        .slab(v(-0.28, 0.305, 0.0), v(0.05, 0.62, 0.68), twine)
        .slab(v(0.28, 0.305, 0.0), v(0.05, 0.62, 0.68), twine)
}

/// A framed picture, hung on the wall.
pub fn picture(c: Rgb) -> Item {
    wall(
        Shape::new()
            .slab(v(0.0, 1.55, -0.02), v(0.9, 0.66, 0.06), shiny(p::MONEY))
            .face(v(0.0, 1.55, 0.015), 0.76, 0.52, paint(c))
            .face(v(0.0, 1.4, 0.02), 0.76, 0.2, paint(p::GRASS))
            .face(v(0.18, 1.65, 0.02), 0.14, 0.14, paint(p::MONEY)),
    )
}

/// A little car for the garage.
pub fn car(c: Rgb) -> Item {
    let body = shiny(c);
    let mut s = Shape::new()
        .tub(v(0.0, 0.26, 0.0), v(1.5, 0.5, 2.9), 0.94, body)
        .tub(v(0.0, 0.74, -0.25), v(1.32, 0.56, 1.6), 0.78, body)
        .tub(
            v(0.0, 0.8, -0.25),
            v(1.34, 0.36, 1.3),
            0.84,
            shiny(p::WINDOW_GLASS),
        )
        .tub(
            v(0.0, 0.8, -0.25),
            v(1.0, 0.36, 1.62),
            0.82,
            shiny(p::WINDOW_GLASS),
        )
        .on(v(0.0, 0.24, 1.46), v(1.44, 0.14, 0.14), shiny(p::METAL))
        .on(v(0.0, 0.24, -1.46), v(1.44, 0.14, 0.14), shiny(p::METAL));
    for x in [-0.5, 0.5] {
        s = s.ball(v(x, 0.56, 1.4), 0.12, shiny(p::EYE_WHITE));
        for z in [-0.9, 0.9] {
            s = s.with(
                &wheel(0.3, 0.2, p::METAL).0,
                v(x * 1.4, 0.3, z),
                std::f32::consts::FRAC_PI_2,
            );
        }
    }
    middle(s)
}

/// A cloth between two posts, with a cushion.
pub fn hammock(c: Rgb) -> Item {
    let post = pole(p::WOOD_LIGHT);
    let mut s = Shape::new()
        .stick(v(-1.1, 0.0, 0.0), v(-1.2, 1.4, 0.0), 0.1, 0.9, post)
        .stick(v(1.1, 0.0, 0.0), v(1.2, 1.4, 0.0), 0.1, 0.9, post);
    let y = |x: f32| 0.5 + 0.62 * (x / 1.15).powi(2);
    for i in 0..6 {
        let (a, b) = (
            -1.15 + i as f32 * 2.3 / 6.0,
            -1.15 + (i + 1) as f32 * 2.3 / 6.0,
        );
        let w = |x: f32| 0.42 - 0.3 * (x / 1.15).powi(4);
        let tone = if i % 2 == 0 { c } else { p::TRIM_CREAM };
        s = s.sheet(
            [
                v(a, y(a), w(a)),
                v(b, y(b), w(b)),
                v(b, y(b), -w(b)),
                v(a, y(a), -w(a)),
            ],
            cloth(tone),
        );
    }
    middle(s.blob(
        v(-0.6, 0.72, 0.0),
        v(0.22, 0.1, 0.26),
        cloth(p::WALL_BUTTER),
    ))
}

pub fn washer() -> Item {
    wall(
        Shape::new()
            .on(Vec3::ZERO, v(0.66, 0.86, 0.6), shiny(p::EYE_WHITE))
            .with(
                &Shape::new()
                    .turned(
                        Vec3::ZERO,
                        &[(0.23, 0.0), (0.2, 0.05), (0.15, 0.03), (0.0, 0.03)],
                        10,
                        shiny(p::WINDOW_GLASS),
                    )
                    .tilt(std::f32::consts::FRAC_PI_2, 0.0, 0.0)
                    .0,
                v(0.0, 0.42, 0.3),
                0.0,
            )
            .face(v(0.0, 0.77, 0.305), 0.5, 0.1, paint(p::METAL)),
    )
}

/// Smooth modern block sofa.
pub fn lounge(c: Rgb) -> Item {
    middle(
        Shape::new()
            .on(v(0.0, 0.06, 0.0), v(2.5, 0.34, 0.95), cloth(c))
            .on(v(0.0, 0.38, -0.36), v(2.5, 0.36, 0.24), cloth(c.shade(1.1)))
            .on(v(-0.85, 0.06, 0.75), v(0.8, 0.34, 0.7), cloth(c))
            .tub(
                v(0.8, 0.4, -0.15),
                v(0.4, 0.34, 0.14),
                0.8,
                cloth(p::WALL_BUTTER),
            )
            .drum(v(0.55, 0.0, 0.95), 0.42, 0.3, 10, shiny(p::EYE_WHITE)),
    )
}
