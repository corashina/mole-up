//! What stops things before they hit: a butterfly net out of a hula hoop, the rug from the living
//! room, and the front of a house, painted on old boxes.

use super::{cloth, nail, shiny, v, wood};
use crate::animals::bee;
use crate::characters::shape::Sculpt;
use crate::house::kit::{noise, rail};
use crate::mesh::{Grain, Mesh, Surface};
use crate::palette::{self, Rgb};
use glam::{Affine3A, Quat, Vec2, Vec3, vec2};
use std::f32::consts::TAU;

/// From the middle of the ring of the net to its hoop.
pub const NET: f32 = 0.29;
/// Where the handle of the net ends, on +Z.
pub const HANDLE: f32 = 1.12;
/// Half as long and half as thick as the rolled rug, which lies along X.
pub const ROLL: [f32; 2] = [0.62, 0.135];
/// Width and height of the folded cardboard.
pub const FOLDED: Vec2 = vec2(0.80, 0.94);

/// A flat piece with corners around it in any order of turning. `out` is the side that one sees.
#[inline(never)]
fn flat(m: &mut Mesh, corners: &[Vec3], out: Vec3, s: Surface) {
    let area: Vec3 = (1..corners.len() - 1)
        .map(|i| (corners[i] - corners[0]).cross(corners[i + 1] - corners[0]))
        .sum();
    let turned = area.dot(out) < 0.0;
    let n = if turned { -area } else { area };
    let all: Vec<u32> = corners.iter().map(|p| m.vertex(*p, n, s)).collect();
    for i in 1..all.len() - 1 {
        if turned {
            m.tri(all[0], all[i + 1], all[i]);
        } else {
            m.tri(all[0], all[i], all[i + 1]);
        }
    }
}

// ---- The net.

/// The hoop lies flat, and its bag hangs below it. The origin is its middle, and the handle runs to +Z.
#[inline(never)]
pub fn net() -> Mesh {
    let mut m = Mesh::new();
    // A bamboo pole from the vegetables, with its knots.
    let bamboo = palette::HAY.mix(palette::WOOD_LIGHT, 0.35);
    let bend = |z: f32| v(0.018 * (z * 3.1).sin(), 0.012 * (z * 4.0).cos(), z);
    let mut pole = Vec::new();
    for i in 0..4 {
        let z = HANDLE - i as f32 * 0.198;
        pole.push((bend(z), 0.0185));
        pole.push((bend(z - 0.172), 0.0175));
        pole.push((bend(z - 0.186), 0.0240));
    }
    pole.push((v(0.0, 0.0, NET - 0.02), 0.015));
    m.limb_painted(&pole, 6, wood(bamboo, Grain::Z), &|r| {
        if r % 3 == 0 {
            bamboo
        } else {
            bamboo.mix(palette::WOOD_DARK, 0.45)
        }
    });
    // Lots of tape where the hoop meets it.
    let tape = palette::DOOR_RED;
    m.limb(
        &[
            (v(0.0, 0.0, NET - 0.03), 0.030),
            (v(0.0, 0.0, NET + 0.09), 0.026),
        ],
        6,
        Surface::paint(tape),
    );
    // It was a hula hoop.
    let hoops = 20;
    let rows: Vec<Vec<Vec3>> = (0..=hoops)
        .map(|i| {
            let a = (i % hoops) as f32 * TAU / hoops as f32;
            (0..5)
                .map(|q| {
                    let (s, c) = (q as f32 * TAU / 5.0).sin_cos();
                    rim(a, NET + 0.017 * c) - Vec3::Y * 0.017 * s
                })
                .collect()
        })
        .collect();
    let blue = palette::PIPE_WATER;
    m.grid(&rows, true, shiny(blue), &|i, _| match i % 5 {
        0 | 1 => palette::MONEY,
        _ => blue,
    });
    // Few and thick strings, because thin ones would flicker from afar. Each is a ribbon that one sees
    // from both sides.
    const AROUND: usize = 9;
    let deep: [(f32, f32); 5] = [
        (-0.005, NET - 0.012),
        (-0.13, 0.262),
        (-0.26, 0.225),
        (-0.375, 0.150),
        (-0.45, 0.045),
    ];
    let knot = |row: usize, i: usize| {
        let (y, r) = deep[row];
        let a = (i as f32 + 0.5 * (row % 2) as f32) * TAU / AROUND as f32;
        // The bag is slack and hangs a little to one side.
        let sag = y * y * 0.35;
        rim(a, r)
            + v(
                0.4 * sag,
                y - 0.02 * (2.0 * a).sin() * (-y * 3.0).min(1.0),
                sag,
            )
    };
    let string = cloth(palette::EYE_WHITE.mix(palette::WALL_SKY, 0.10));
    for row in 0..deep.len() - 1 {
        for i in 0..AROUND {
            let from = knot(row, i);
            // To the knots on both sides below it.
            let left = if row % 2 == 0 { i + AROUND - 1 } else { i };
            for to in [knot(row + 1, left), knot(row + 1, left + 1)] {
                let out = ((from + to) * 0.5).with_y(0.0).normalize_or(Vec3::X);
                let side = (to - from).cross(out).normalize_or(Vec3::X) * 0.0065;
                let ribbon = [from - side, from + side, to + side, to - side];
                flat(&mut m, &ribbon, out, string);
                flat(&mut m, &ribbon, -out, string);
            }
        }
    }
    // The toe is patched with a sock.
    let toe = knot(4, 0) * v(0.0, 1.0, 1.0) + v(0.03, 0.0, 0.0);
    m.limb(
        &[
            (toe + Vec3::Y * 0.03, 0.045),
            (toe - Vec3::Y * 0.025, 0.040),
        ],
        6,
        cloth(palette::WALL_CORAL),
    );
    m
}

/// A place on the hoop, which has lost its round shape.
fn rim(a: f32, r: f32) -> Vec3 {
    let (s, c) = a.sin_cos();
    v(c * r * 0.97, 0.010 * (2.0 * a + 0.5).sin(), s * r * 1.03)
}

/// Six cross bees that wait to get out. The origin is the middle.
#[inline(never)]
pub fn caught_bees() -> Mesh {
    let mut m = Mesh::new();
    for i in 0..6 {
        let from = m.vertices.len();
        let (a, high) = (i as f32 * 2.4, i as f32 / 2.5 - 1.0);
        let out = v(a.cos(), 0.0, a.sin());
        bee(&mut m, 0, 0.92 + 0.3 * noise(5, i, 0));
        let turn = Quat::from_rotation_y(1.2 - a) * Quat::from_rotation_x(0.5 - 0.5 * high);
        let at = out * (0.105 - 0.035 * high.abs()) + Vec3::Y * 0.10 * high;
        m.transform_from(from, Affine3A::from_rotation_translation(turn, at));
    }
    m
}

// ---- The rug.

fn wine() -> Rgb {
    palette::WALL_BARN.mix(palette::ROOF_PLUM, 0.30)
}

/// It lies flat with its middle on the origin, 2 m wide and 3 m long, along Z. It is thin, so that a
/// stretch along Z is all it takes to roll it out.
#[inline(never)]
pub fn rug() -> Mesh {
    let mut m = Mesh::new();
    let (navy, gold, cream) = (
        palette::WALL_NAVY,
        palette::WALL_BUTTER,
        palette::TRIM_CREAM,
    );
    // Woven by hand, so nothing is quite straight.
    let place = |x: f32, z: f32, y: f32| {
        v(
            x + 0.018 * (z * 2.3).sin(),
            y,
            z + 0.022 * (x * 2.6 + 0.4).sin(),
        )
    };
    // Each layer lies 3 mm above the one below it.
    let mut lay = |points: &[(f32, f32)], layer: f32, c: Rgb| {
        let y = 0.024 + 0.003 * layer;
        let all: Vec<Vec3> = points.iter().map(|(x, z)| place(*x, *z, y)).collect();
        flat(&mut m, &all, Vec3::Y, cloth(c));
    };
    let frame = |x: f32, z: f32| [(-x, -z), (x, -z), (x, z), (-x, z)];
    let gem = |x: f32, z: f32, a: f32, b: f32| [(x - a, z), (x, z - b), (x + a, z), (x, z + b)];
    lay(&frame(0.96, 1.46), 0.0, navy);
    lay(&frame(0.76, 1.26), 1.0, cream);
    lay(&frame(0.71, 1.21), 2.0, wine());
    // Gems along the border, in turns.
    for i in 0..9 {
        let z = (i as f32 - 4.0) * 0.305;
        let c = if i % 2 == 0 {
            gold
        } else {
            palette::WALL_CORAL
        };
        for x in [-0.86, 0.86] {
            lay(&gem(x, z, 0.058, 0.105), 1.0, c);
        }
    }
    for i in 0..5 {
        let x = (i as f32 - 2.0) * 0.31;
        let c = if i % 2 == 0 {
            palette::WALL_CORAL
        } else {
            gold
        };
        for z in [-1.36, 1.36] {
            lay(&gem(x, z, 0.105, 0.058), 1.0, c);
        }
    }
    // A corner piece in each corner of the field.
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        for (size, layer, c) in [(0.44, 3.0, gold), (0.36, 4.0, palette::WALL_TEAL)] {
            let (far, deep) = (0.71 * x, 1.21 * z);
            lay(
                &[
                    (far, deep),
                    (far - size * x, deep),
                    (far, deep - size * 1.3 * z),
                ],
                layer,
                c,
            );
        }
        lay(&gem(0.60 * x, 1.08 * z, 0.045, 0.060), 5.0, cream);
    }
    // The medallion with a flower in it, and a small one on both sides.
    let star = |long: f32, wide: f32| -> Vec<(f32, f32)> {
        (0..8)
            .map(|i| {
                let (s, c) = (i as f32 * TAU / 8.0).sin_cos();
                let k = if i % 2 == 0 { 1.0 } else { 0.86 };
                (c * wide * k, s * long * k)
            })
            .collect()
    };
    lay(&gem(0.0, 0.0, 0.66, 0.98), 3.0, gold);
    lay(&gem(0.0, 0.0, 0.58, 0.87), 4.0, navy);
    lay(&star(0.50, 0.36), 5.0, cream);
    lay(&star(0.42, 0.29), 6.0, palette::WALL_CORAL);
    lay(&gem(0.0, 0.0, 0.17, 0.26), 7.0, gold);
    lay(&gem(0.0, 0.0, 0.08, 0.12), 8.0, wine());
    for z in [-0.68, 0.68] {
        lay(&gem(0.0, z, 0.085, 0.085), 5.0, cream);
    }
    // The edge of the cloth.
    let (low, high) = (frame(0.965, 1.465), frame(0.96, 1.46));
    for i in 0..4 {
        let k = (i + 1) % 4;
        let side = [
            (low[i], 0.0),
            (low[k], 0.0),
            (high[k], 0.024),
            (high[i], 0.024),
        ]
        .map(|((x, z), y)| place(x, z, y));
        let out = (side[0] + side[1]).with_y(0.0) + Vec3::Y * 0.1;
        flat(&mut m, &side, out, cloth(navy.shade(0.8)));
    }
    // Fringes, which somebody has stepped on.
    for end in [-1.0f32, 1.0] {
        for i in 0..19 {
            let x = (i as f32 - 9.0) * 0.105;
            let r = |k| noise(11, i + if end > 0.0 { 40 } else { 0 }, k) - 0.5;
            let (from, to) = (1.45 * end, (1.585 + 0.05 * r(0)) * end);
            let aside = 0.05 * r(1);
            let tuft = [
                place(x - 0.022, from, 0.018),
                place(x + 0.022, from, 0.018),
                place(x + aside + 0.034, to, 0.010),
                place(x + aside - 0.034, to, 0.010),
            ];
            let c = cream.shade(0.94 + 0.12 * r(2));
            flat(&mut m, &tuft, Vec3::Y, cloth(c));
        }
    }
    m
}

/// The same rug in the arms, along X with its pattern outside, and tied up with a string.
#[inline(never)]
pub fn rug_rolled() -> Mesh {
    let mut m = Mesh::new();
    let [half, thick] = ROLL;
    let (navy, gold, cream) = (
        palette::WALL_NAVY,
        palette::WALL_BUTTER,
        palette::TRIM_CREAM,
    );
    const SEGS: usize = 12;
    // The borders of the rug are at both ends, and a row of gems runs between them.
    let stops = [
        -half, -0.50, -0.465, -0.30, -0.15, 0.0, 0.15, 0.30, 0.465, 0.50, half,
    ];
    let around = |x: f32, a: f32, r: f32| {
        let (s, c) = a.sin_cos();
        // It sags between the arms.
        v(x, c * r - 0.05 * (x / half).powi(2), s * r)
    };
    let slot = |q: usize| q as f32 * TAU / SEGS as f32;
    let rows: Vec<Vec<Vec3>> = stops
        .iter()
        .map(|x| {
            // A little thinner below the strings.
            let r = thick * if x.abs() == 0.30 { 0.90 } else { 1.0 };
            (0..SEGS).map(|q| around(*x, -slot(q), r)).collect()
        })
        .collect();
    m.grid(&rows, true, cloth(navy), &|r, q| match r {
        0 | 9 => {
            if q % 2 == 0 {
                gold
            } else {
                navy
            }
        }
        1 | 8 => cream,
        4 | 5 if q % 4 == 1 => gold,
        4 | 5 if q % 4 == 2 => palette::WALL_CORAL,
        3 | 6 if q % 4 == 3 => palette::WALL_TEAL,
        _ => wine(),
    });
    // The rings of the roll show at both ends.
    for end in [-1.0f32, 1.0] {
        let out = Vec3::X * end;
        let x = half * end;
        let disc: Vec<Vec3> = (0..SEGS).map(|q| around(x, slot(q), thick)).collect();
        flat(&mut m, &disc, out, cloth(wine().shade(0.72)));
        let turn = |i: usize, wide: f32| {
            let t = i as f32 / 20.0;
            around(
                x + 0.003 * end,
                t * 2.4 * TAU,
                0.118 * (1.0 - t) + 0.008 + wide,
            )
        };
        for i in 0..20 {
            let strip = [
                turn(i, 0.0),
                turn(i + 1, 0.0),
                turn(i + 1, 0.016),
                turn(i, 0.016),
            ];
            flat(&mut m, &strip, out, cloth(cream.shade(0.9)));
        }
    }
    // The end of the rug lies on top, with its fringe towards whoever carries it.
    for i in 0..17 {
        let x = (i as f32 - 8.0) * 0.070;
        let r = |k| noise(23, i, k) - 0.5;
        let (a, b) = (0.38, 0.98 + 0.22 * r(0));
        let aside = 0.03 * r(1);
        let up = |x: f32, a: f32| around(x, a, thick + 0.012);
        let tuft = [
            up(x - 0.013, a),
            up(x + 0.013, a),
            up(x + aside + 0.019, b),
            up(x + aside - 0.019, b),
        ];
        let out = v(0.0, 0.8, 0.6);
        flat(&mut m, &tuft, out, cloth(cream.shade(0.95 + 0.1 * r(2))));
    }
    // Its hem follows the sag in two halves.
    for (from, to) in [(-0.97 * half, 0.0), (0.0, 0.97 * half)] {
        let hem = [(from, 0.10), (to, 0.10), (to, 0.42), (from, 0.42)];
        let hem = hem.map(|(x, a)| around(x, a, thick + 0.013));
        flat(&mut m, &hem, Vec3::Y, cloth(navy));
    }
    let string = cloth(palette::MONEY);
    for x in [-0.30, 0.30] {
        let loop_: Vec<Vec3> = (0..10)
            .map(|q| around(x, q as f32 * TAU / 10.0, thick + 0.002))
            .collect();
        m.hoop(&loop_, 0.012, 3, string);
    }
    m
}

/// The string between a rug and whoever pulls it: one metre along +Y, to be stretched.
#[inline(never)]
pub fn cord() -> Mesh {
    let mut m = Mesh::new();
    let rows: Vec<Vec<Vec3>> = (0..=6)
        .map(|r| {
            (0..4)
                .map(|q| {
                    let (s, c) = (q as f32 * TAU / 4.0).sin_cos();
                    v(c * 0.013, r as f32 / 6.0, s * 0.013)
                })
                .collect()
        })
        .collect();
    let light = palette::MONEY;
    m.grid(&rows, true, cloth(light), &|r, _| {
        if r % 2 == 0 {
            light
        } else {
            light.mix(palette::WOOD_LIGHT, 0.5)
        }
    });
    m
}

// ---- The cardboard house.

fn board() -> Rgb {
    palette::WOOD_LIGHT.mix(palette::MORTAR, 0.35)
}

/// The edge of a box shows its waves, so it is lighter.
fn edge() -> Rgb {
    palette::WOOD_LIGHT.mix(palette::BONE, 0.45)
}

fn tape() -> Surface {
    shiny(palette::SOIL_SAND.mix(palette::BONE, 0.35))
}

/// Half as thick as a sheet of cardboard.
const HALF_SHEET: f32 = 0.016;

/// The part of a flat shape on that side of a line where `out` points.
fn cut(shape: &[Vec2], at: Vec2, out: Vec2) -> Vec<Vec2> {
    let far = |p: Vec2| (p - at).dot(out);
    let mut kept = Vec::new();
    for (i, &a) in shape.iter().enumerate() {
        let b = shape[(i + 1) % shape.len()];
        let (fa, fb) = (far(a), far(b));
        if fa >= 0.0 {
            kept.push(a);
        }
        if fa * fb < 0.0 {
            kept.push(a.lerp(b, fa / (fa - fb)));
        }
    }
    kept
}

/// Cuts a hole into a flat shape. Both bulge everywhere, and the corners of the hole turn left.
fn pierce(shape: &[Vec2], hole: &[Vec2]) -> Vec<Vec<Vec2>> {
    let mut left = shape.to_vec();
    let mut out = Vec::new();
    for (i, &a) in hole.iter().enumerate() {
        let way = hole[(i + 1) % hole.len()] - a;
        let away = vec2(way.y, -way.x);
        let part = cut(&left, a, away);
        if area(&part) > 1e-4 {
            out.push(part);
        }
        left = cut(&left, a, -away);
        if area(&left) < 1e-4 {
            break;
        }
    }
    out
}

fn area(shape: &[Vec2]) -> f32 {
    let around = shape.iter().zip(shape.iter().cycle().skip(1));
    around.map(|(a, b)| a.perp_dot(*b)).sum::<f32>().abs() * 0.5
}

/// Sheets of cardboard that stand across Z, with paint on their front, which is -Z.
#[derive(Default)]
struct Sheets {
    /// Outline, and where the sheet is on Z.
    sheets: Vec<(Vec<Vec2>, f32)>,
    /// Shape, place on Z, and what it is made of.
    paint: Vec<(Vec<Vec2>, f32, Surface)>,
    back: Vec<(Vec<Vec2>, f32, Surface)>,
    holes: Vec<Vec<Vec2>>,
    /// A place and a direction. What lies on that side hangs down to the front.
    fold: Option<(Vec2, Vec2)>,
}

impl Sheets {
    fn sheet(&mut self, z: f32, outline: &[(f32, f32)]) {
        let outline: Vec<Vec2> = outline.iter().map(|p| (*p).into()).collect();
        self.sheets.push((outline, z));
    }

    /// Paints on the newest sheet. Higher layers cover lower ones.
    fn paint(&mut self, layer: u8, c: Rgb, shape: &[(f32, f32)]) {
        self.cover(layer, Surface::paint(c), shape);
    }

    fn cover(&mut self, layer: u8, s: Surface, shape: &[(f32, f32)]) {
        let z = self.front(layer);
        self.paint
            .push((shape.iter().map(|p| (*p).into()).collect(), z, s));
    }

    /// The same on the back of all sheets.
    fn behind(&mut self, layer: u8, s: Surface, shape: &[(f32, f32)]) {
        let z = self.sheets.last().map_or(0.0, |one| one.1);
        self.back.push((
            shape.iter().map(|p| (*p).into()).collect(),
            z + HALF_SHEET + 0.003 * f32::from(layer),
            s,
        ));
    }

    fn front(&self, layer: u8) -> f32 {
        let z = self.sheets.last().map_or(0.0, |one| one.1);
        z - HALF_SHEET - 0.003 * f32::from(layer)
    }

    /// A round blob out of `n` corners.
    fn blob(&mut self, layer: u8, c: Rgb, at: (f32, f32), r: (f32, f32), n: usize) {
        let all: Vec<(f32, f32)> = (0..n)
            .map(|i| {
                let (s, co) = ((i as f32 + 0.3) * TAU / n as f32).sin_cos();
                (at.0 + r.0 * co, at.1 + r.1 * s)
            })
            .collect();
        self.paint(layer, c, &all);
    }

    /// A window with a cross, not quite straight. `lean` moves its upper edge aside.
    fn window(&mut self, at: (f32, f32), half: (f32, f32), lean: f32) {
        let (x, y) = at;
        let (w, h) = half;
        let quad = |x0: f32, x1: f32, y0: f32, y1: f32| {
            let p = |a: f32, b: f32| (x + a * w + lean * b, y + b * h + 0.05 * lean * a);
            [p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]
        };
        self.paint(3, palette::TRIM_CREAM, &quad(-1.0, 1.0, -1.0, 1.0));
        let glass = palette::WINDOW_GLASS;
        self.paint(4, glass, &quad(-0.80, 0.80, -0.82, 0.82));
        // A painted shine, always in the same place.
        self.paint(5, glass.mix(palette::EYE_WHITE, 0.55), &{
            let [a, _, c, d] = quad(-0.70, -0.05, 0.10, 0.74);
            [a, c, d]
        });
        self.paint(7, palette::TRIM_CREAM, &quad(-0.07, 0.09, -0.9, 0.9));
        self.paint(7, palette::TRIM_CREAM, &quad(-0.9, 0.9, -0.06, 0.08));
    }

    fn build(&self, m: &mut Mesh) {
        // What hangs down is made apart, and then turned about the line.
        let mut hangs = Mesh::new();
        let halves = |shape: &[Vec2]| match self.fold {
            Some((at, out)) => [cut(shape, at, -out), cut(shape, at, out)],
            None => [shape.to_vec(), Vec::new()],
        };
        let mut lay = |shape: &[Vec2], z: f32, out: Vec3, s: Surface| {
            let mut parts = vec![shape.to_vec()];
            for hole in &self.holes {
                parts = parts.iter().flat_map(|part| pierce(part, hole)).collect();
            }
            for part in parts {
                for (i, half) in halves(&part).into_iter().enumerate() {
                    if area(&half) > 1e-5 {
                        let mesh = if i == 0 { &mut *m } else { &mut hangs };
                        let all: Vec<Vec3> = half.iter().map(|p| p.extend(z)).collect();
                        flat(mesh, &all, out, s);
                    }
                }
            }
        };
        for (outline, z) in &self.sheets {
            lay(
                outline,
                z - HALF_SHEET,
                Vec3::NEG_Z,
                Surface::paint(board()),
            );
            lay(
                outline,
                z + HALF_SHEET,
                Vec3::Z,
                Surface::paint(board().shade(0.93)),
            );
        }
        for (shape, z, s) in &self.paint {
            lay(shape, *z, Vec3::NEG_Z, *s);
        }
        for (shape, z, s) in &self.back {
            lay(shape, *z, Vec3::Z, *s);
        }
        // The thin sides, around each sheet and in each hole.
        let mut side = |a: Vec2, b: Vec2, z: f32, out: Vec2| {
            let ends = match self.fold {
                Some((at, way)) => {
                    let (fa, fb) = ((a - at).dot(way), (b - at).dot(way));
                    let middle = a.lerp(b, if fa * fb < 0.0 { fa / (fa - fb) } else { 0.0 });
                    vec![(a, middle, fa > 0.0), (middle, b, fb > 0.0)]
                }
                None => vec![(a, b, false)],
            };
            for (a, b, far) in ends {
                if a.distance(b) > 1e-3 {
                    let (front, back) = (z - HALF_SHEET, z + HALF_SHEET);
                    let quad = [
                        a.extend(front),
                        b.extend(front),
                        b.extend(back),
                        a.extend(back),
                    ];
                    let mesh = if far { &mut hangs } else { &mut *m };
                    flat(mesh, &quad, out.extend(0.0), Surface::paint(edge()));
                }
            }
        };
        for (outline, z) in &self.sheets {
            for (i, &a) in outline.iter().enumerate() {
                let b = outline[(i + 1) % outline.len()];
                side(a, b, *z, vec2(b.y - a.y, a.x - b.x));
            }
        }
        for hole in &self.holes {
            let middle = hole.iter().sum::<Vec2>() / hole.len() as f32;
            let inside = |one: &&(Vec<Vec2>, f32)| {
                let all = one.0.iter().zip(one.0.iter().cycle().skip(1));
                all.into_iter()
                    .all(|(a, b)| (*b - *a).perp_dot(middle - *a) > 0.0)
            };
            let z = self.sheets.iter().find(inside).map_or(0.0, |one| one.1);
            for (i, &a) in hole.iter().enumerate() {
                let b = hole[(i + 1) % hole.len()];
                side(a, b, z, middle - (a + b) * 0.5);
            }
        }
        if let Some((at, out)) = self.fold {
            let (at, axis) = (at.extend(-0.03), vec2(-out.y, out.x).extend(0.0));
            let turn = Quat::from_axis_angle(axis.normalize(), HANGS);
            let t = Affine3A::from_translation(at)
                * Affine3A::from_quat(turn)
                * Affine3A::from_translation(-at);
            m.append_at(&hangs, t);
        }
    }
}

/// How far a torn corner hangs down to the front, in radians.
const HANGS: f32 = 2.45;

/// Everything that is on the sheets of the house.
#[inline(never)]
fn front() -> Sheets {
    let mut s = Sheets::default();
    let (wall, roof) = (palette::WALL_BUTTER, palette::ROOF_BRICK);
    let (cream, green) = (palette::TRIM_CREAM, palette::HEDGE);
    // The chimney is a shoe box behind the roof.
    s.sheet(
        0.034,
        &[(0.52, 2.10), (0.90, 2.10), (0.87, 2.50), (0.50, 2.48)],
    );
    s.paint(
        1,
        palette::BRICK,
        &[(0.55, 2.1), (0.86, 2.1), (0.84, 2.38), (0.54, 2.37)],
    );
    s.paint(
        1,
        palette::CONCRETE,
        &[(0.53, 2.40), (0.85, 2.41), (0.84, 2.47), (0.53, 2.45)],
    );

    s.sheet(
        0.0,
        &[(-1.37, 0.0), (1.35, 0.0), (1.31, 1.50), (-1.33, 1.50)],
    );
    // Boards on the wall, which end where the paint ran out.
    for i in 0..6 {
        let (low, high) = (0.065 + i as f32 * 0.222, 0.275 + i as f32 * 0.222);
        let r = |k| 0.05 * noise(31, i, k);
        let c = wall.shade(0.93 + 0.13 * noise(31, i, 4));
        s.paint(
            1,
            c,
            &[
                (-1.31 + r(0), low),
                (1.29 - r(1), low + 0.01),
                (1.28 - r(2), high),
                (-1.30 + r(3), high - 0.01),
            ],
        );
    }
    // The door leans, and its knob is only paint.
    let door = palette::ROOF_SEA;
    s.paint(
        3,
        cream,
        &[(-0.33, 0.03), (0.27, 0.03), (0.33, 1.13), (-0.25, 1.17)],
    );
    s.paint(
        4,
        door,
        &[(-0.27, 0.03), (0.21, 0.03), (0.26, 1.07), (-0.20, 1.10)],
    );
    let deep = door.shade(0.72);
    s.paint(
        5,
        deep,
        &[(-0.19, 0.14), (0.13, 0.14), (0.15, 0.48), (-0.17, 0.49)],
    );
    s.paint(
        5,
        deep,
        &[(-0.16, 0.58), (0.16, 0.57), (0.18, 0.97), (-0.14, 1.00)],
    );
    s.blob(6, palette::MONEY, (-0.18, 0.53), (0.035, 0.035), 6);
    // Too much paint on the brush.
    for (x, y) in [(-0.06, 0.70), (0.07, 0.42), (-0.12, 0.35)] {
        s.paint(
            6,
            door.mix(palette::EYE_WHITE, 0.25),
            &[
                (x, y),
                (x + 0.018, y),
                (x + 0.014, y - 0.16),
                (x + 0.003, y - 0.17),
            ],
        );
    }
    s.window((-0.80, 0.80), (0.29, 0.30), 0.045);
    s.window((0.82, 0.84), (0.27, 0.32), -0.055);
    // Somebody is at home.
    let cat = palette::HAIR_GINGER;
    s.blob(8, cat, (0.90, 0.70), (0.115, 0.10), 7);
    s.paint(8, cat, &[(0.80, 0.74), (0.87, 0.79), (0.79, 0.86)]);
    s.paint(8, cat, &[(0.93, 0.79), (1.00, 0.74), (1.01, 0.85)]);
    for x in [0.852, 0.945] {
        s.blob(9, palette::EYE_WHITE, (x, 0.715), (0.027, 0.032), 5);
        s.blob(10, palette::INK, (x + 0.004, 0.71), (0.012, 0.018), 4);
    }
    // Bushes and flowers, in one stroke each.
    for (x, y, r) in [
        (-1.13, 0.17, 0.17),
        (-0.76, 0.14, 0.23),
        (0.62, 0.15, 0.20),
        (1.03, 0.18, 0.21),
    ] {
        let c = green.mix(palette::GRASS, 0.5 * noise(37, (x * 10.0) as i32, 0));
        s.blob(8, c, (x, y), (r, r * 0.72), 8);
    }
    for (x, y) in [
        (-1.10, 0.23),
        (-0.86, 0.19),
        (-0.66, 0.25),
        (0.60, 0.21),
        (0.95, 0.27),
        (1.12, 0.16),
    ] {
        s.blob(9, palette::BLOSSOM, (x, y), (0.045, 0.045), 5);
    }

    s.sheet(
        -0.036,
        &[(-1.50, 1.33), (1.50, 1.29), (1.13, 2.22), (-1.18, 2.29)],
    );
    s.paint(
        1,
        cream,
        &[(-1.44, 1.355), (1.44, 1.315), (1.42, 1.375), (-1.42, 1.415)],
    );
    // Tiles, row by row. The lower edge of each row is darker.
    for row in 0..4 {
        for i in 0..9 {
            let point = |x: f32, y: f32| {
                let (x, y) = (x / 9.0, y / 4.0);
                let (left, right) = (-1.40 + 0.26 * y, 1.40 - 0.31 * y);
                (
                    left + (right - left) * x,
                    1.435 + 0.80 * y - 0.045 * x * (1.0 - y) - 0.05 * x * y,
                )
            };
            let (x, y) = (i as f32, row as f32);
            let c = roof.shade(0.86 + 0.30 * noise(41, i, row));
            let low = if (i + row) % 2 == 0 { 0.02 } else { 0.10 };
            s.paint(
                1,
                c,
                &[
                    point(x + 0.03, y + low),
                    point(x + 0.97, y + low),
                    point(x + 0.97, y + 0.97),
                    point(x + 0.03, y + 0.97),
                ],
            );
        }
    }
    // The attic.
    s.paint(
        3,
        cream,
        &[
            (-0.47, 1.50),
            (0.17, 1.48),
            (0.20, 1.86),
            (-0.11, 2.15),
            (-0.45, 1.90),
        ],
    );
    s.paint(
        4,
        wall,
        &[
            (-0.41, 1.51),
            (0.11, 1.49),
            (0.14, 1.84),
            (-0.12, 2.07),
            (-0.39, 1.87),
        ],
    );
    s.window((-0.14, 1.69), (0.17, 0.15), 0.03);
    // Tape over the paint, where the boxes meet.
    for [(x, y), (to_x, to_y)] in [[(-1.10, 1.22), (-0.98, 1.50)], [(1.12, 1.18), (1.02, 1.46)]] {
        s.cover(
            6,
            tape(),
            &[
                (x, y),
                (x + 0.10, y + 0.02),
                (to_x + 0.09, to_y),
                (to_x, to_y - 0.02),
            ],
        );
    }

    // From behind it is what it is: two boxes, and arrows for the postman.
    let ink = Surface::paint(palette::WOOD_DARK);
    s.behind(
        14,
        tape(),
        &[(-1.45, 1.38), (1.45, 1.34), (1.45, 1.44), (-1.45, 1.48)],
    );
    s.behind(
        13,
        tape(),
        &[(0.02, 0.02), (0.11, 0.02), (0.13, 1.46), (0.04, 1.46)],
    );
    for x in [-0.95, -0.62] {
        s.behind(
            13,
            ink,
            &[
                (x - 0.04, 0.55),
                (x + 0.04, 0.55),
                (x + 0.04, 0.80),
                (x - 0.04, 0.80),
            ],
        );
        s.behind(13, ink, &[(x - 0.12, 0.80), (x + 0.12, 0.80), (x, 0.99)]);
    }
    s.behind(
        13,
        ink,
        &[(-1.10, 0.44), (-0.47, 0.44), (-0.47, 0.49), (-1.10, 0.49)],
    );
    s
}

/// Old beds and brooms that hold the house up from behind.
fn prop(m: &mut Mesh, top: Vec3, foot: Vec3, c: Rgb) {
    rail(
        m,
        &[foot, top],
        Vec3::X,
        (0.045, 0.060),
        0.010,
        false,
        wood(c, Grain::Y),
    );
}

/// The painted front of a house, 3 m wide and 2.5 m high. It stands on its origin.
#[inline(never)]
pub fn cardboard_house() -> Mesh {
    let mut m = Mesh::new();
    front().build(&mut m);
    for x in [-0.98f32, 0.94] {
        let (c, back) = (palette::WOOD_LIGHT, 0.80 + 0.05 * x);
        prop(&mut m, v(x, 1.62, 0.045), v(x * 1.04, 0.0, back), c);
        prop(
            &mut m,
            v(x, 0.035, 0.045),
            v(x * 1.05, 0.035, back + 0.10),
            c.shade(0.88),
        );
        nail(&mut m, v(x, 1.45, 0.155), v(0.0, 0.5, 1.0).normalize());
    }
    prop(
        &mut m,
        v(-1.16, 0.44, 0.045),
        v(1.12, 0.36, 0.045),
        palette::WOOD_DARK,
    );
    m
}

/// After three hits. One sees the garden through the holes, and a corner of the roof hangs down.
#[inline(never)]
pub fn cardboard_torn() -> Mesh {
    let mut m = Mesh::new();
    let mut s = front();
    let holes = [
        ((-0.62, 0.72), 0.24, 7, 1.0),
        ((0.36, 0.98), 0.13, 5, 3.0),
        ((-0.86, 1.80), 0.18, 6, 5.0),
    ];
    for ((x, y), size, corners, turn) in holes {
        let hole: Vec<Vec2> = (0..corners)
            .map(|i| {
                let a = turn + i as f32 * TAU / corners as f32;
                let r = size * (0.88 + 0.24 * noise(43, i, corners));
                vec2(x + r * a.cos(), y + r * a.sin())
            })
            .collect();
        s.holes.push(hole);
    }
    s.fold = Some((vec2(0.74, 1.97), vec2(0.62, 0.58)));
    s.build(&mut m);
    // Rags of cardboard around each hole, bent to where the thing went.
    for hole in &s.holes {
        let middle = hole.iter().sum::<Vec2>() / hole.len() as f32;
        let z = if middle.y > 1.5 { -0.036 } else { 0.0 };
        for (i, &a) in hole.iter().enumerate() {
            let b = hole[(i + 1) % hole.len()];
            let tip = (a + b) * 0.5 + (middle - (a + b) * 0.5) * 0.42;
            let rag = [a.extend(z), b.extend(z), tip.extend(z + 0.09)];
            let c = Surface::paint(edge().shade(0.90 + 0.06 * (i % 2) as f32));
            flat(&mut m, &rag, Vec3::NEG_Z, c);
            flat(&mut m, &rag, Vec3::Z, c);
        }
    }
    // It has begun to lean to one side, and one prop has given up.
    m.bend_from(0, |p| {
        let slip = 0.06 * p.y;
        v(p.x + slip, p.y - 0.012 * (p.x + 1.4).max(0.0) * p.y, p.z)
    });
    let c = palette::WOOD_LIGHT;
    prop(&mut m, v(-0.90, 1.60, 0.05), v(-1.02, 0.0, 0.76), c);
    prop(&mut m, v(0.45, 0.035, 0.35), v(1.42, 0.035, 0.92), c);
    prop(
        &mut m,
        v(-1.10, 0.44, 0.05),
        v(1.10, 0.30, 0.05),
        palette::WOOD_DARK,
    );
    m
}

/// The house in the arms. The origin is its middle, and one sees the paint from the front.
#[inline(never)]
pub fn cardboard_folded() -> Mesh {
    let mut m = Mesh::new();
    let (w, h) = (FOLDED.x * 0.5, FOLDED.y * 0.5);
    let mut s = Sheets::default();
    let (wall, cream) = (palette::WALL_BUTTER, palette::TRIM_CREAM);
    // The roof is behind and looks out at the top.
    s.sheet(
        0.040,
        &[
            (-w + 0.03, -h + 0.05),
            (w - 0.02, -h + 0.03),
            (w - 0.05, h),
            (-w + 0.07, h - 0.03),
        ],
    );
    for row in 0..2 {
        for i in 0..5 {
            let (x, y) = (-w + 0.10 + i as f32 * 0.124, h - 0.20 + row as f32 * 0.095);
            let c = palette::ROOF_BRICK.shade(0.86 + 0.30 * noise(47, i, row));
            let up = if (i + row) % 2 == 0 { 0.0 } else { 0.012 };
            s.paint(
                1,
                c,
                &[
                    (x, y + up),
                    (x + 0.115, y + up),
                    (x + 0.115, y + 0.085),
                    (x, y + 0.085),
                ],
            );
        }
    }
    s.sheet(
        0.0,
        &[
            (-w, -h),
            (w - 0.04, -h + 0.02),
            (w - 0.03, h - 0.14),
            (-w + 0.02, h - 0.17),
        ],
    );
    s.sheet(
        -0.040,
        &[
            (-w + 0.04, -h + 0.03),
            (w, -h),
            (w - 0.01, h - 0.20),
            (-w + 0.02, h - 0.22),
        ],
    );
    for i in 0..4 {
        let (low, high) = (-h + 0.07 + i as f32 * 0.165, -h + 0.225 + i as f32 * 0.165);
        let r = |k| 0.03 * noise(53, i, k);
        s.paint(
            1,
            wall.shade(0.93 + 0.13 * noise(53, i, 3)),
            &[
                (-w + 0.08 + r(0), low),
                (w - 0.05 - r(1), low),
                (w - 0.05 - r(2), high),
                (-w + 0.07, high),
            ],
        );
    }
    s.window((-0.15, 0.03), (0.17, 0.19), 0.02);
    // Half a door is on this part.
    let door = palette::ROOF_SEA;
    s.paint(
        3,
        cream,
        &[
            (0.10, -h + 0.04),
            (w - 0.02, -h + 0.03),
            (w - 0.03, 0.20),
            (0.13, 0.22),
        ],
    );
    s.paint(
        4,
        door,
        &[
            (0.15, -h + 0.04),
            (w - 0.02, -h + 0.03),
            (w - 0.03, 0.15),
            (0.18, 0.17),
        ],
    );
    s.blob(5, palette::MONEY, (0.21, -0.13), (0.026, 0.026), 6);
    s.blob(8, palette::HEDGE, (-0.22, -h + 0.11), (0.14, 0.09), 8);
    s.blob(9, palette::BLOSSOM, (-0.27, -h + 0.14), (0.035, 0.035), 5);
    s.blob(9, palette::BLOSSOM, (-0.17, -h + 0.11), (0.035, 0.035), 5);
    // The back is behind the roof.
    s.sheets.rotate_left(1);
    let ink = Surface::paint(palette::WOOD_DARK);
    let z = 0.040 + HALF_SHEET + 0.003;
    let mut mark = |shape: &[(f32, f32)], s_: Surface| {
        s.back
            .push((shape.iter().map(|p| (*p).into()).collect(), z, s_));
    };
    for x in [-0.13, 0.11] {
        mark(
            &[
                (x - 0.03, -0.12),
                (x + 0.03, -0.12),
                (x + 0.03, 0.06),
                (x - 0.03, 0.06),
            ],
            ink,
        );
        mark(&[(x - 0.085, 0.06), (x + 0.085, 0.06), (x, 0.19)], ink);
    }
    mark(
        &[
            (-0.24, -0.20),
            (0.22, -0.20),
            (0.22, -0.165),
            (-0.24, -0.165),
        ],
        ink,
    );
    s.build(&mut m);
    // The props travel along, below two strings.
    for (x, c) in [(0.30, palette::WOOD_LIGHT), (0.23, palette::WOOD_DARK)] {
        prop(
            &mut m,
            v(x - 0.03, h + 0.07, 0.085),
            v(x, -h - 0.03, 0.085),
            c,
        );
    }
    for y in [-0.27, 0.14] {
        let (x, z) = (w + 0.008, 0.066);
        let ring = [(-x, -z), (x, -z), (x, z), (-x, z)];
        for i in 0..4 {
            let (a, b) = (ring[i], ring[(i + 1) % 4]);
            // Over the props.
            let deep = |z: f32| if i == 2 { z + 0.052 } else { z };
            let quad = [
                v(a.0, y - 0.013, deep(a.1)),
                v(b.0, y - 0.013, deep(b.1)),
                v(b.0, y + 0.013, deep(b.1)),
                v(a.0, y + 0.013, deep(a.1)),
            ];
            let out = v(a.0 + b.0, 0.0, a.1 + b.1);
            flat(&mut m, &quad, out, cloth(palette::MONEY));
        }
    }
    m
}
