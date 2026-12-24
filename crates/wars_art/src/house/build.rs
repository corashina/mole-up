//! Reusable building pieces. Every function takes its measurements, so any
//! house in the game can be put together from them.
//!
//! Walls, windows and doors are described in *wall space*: X runs along the
//! wall as seen from outside, Y is up, and +Z points out of the building with
//! the outer face at `z = 0`. [`Side::place`] moves that into house space.

use super::kit::{blossom, cut, lid, lid_sides, loop_path, noise, rail, slab, timber};
use crate::mesh::{Grain, Material, Mesh, Rng, Surface, box_corners};
use crate::palette::{self, Rgb};
use glam::{Affine3A, Mat3, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Which way a wall faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// +Z; wall X is house X.
    Front,
    /// +X; wall X is house -Z.
    Right,
    /// -Z; wall X is house -X.
    Back,
    /// -X; wall X is house Z.
    Left,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::Front, Self::Right, Self::Back, Self::Left];

    /// Wall space to house space, for an outer face `dist` metres from the
    /// middle of the house.
    pub fn place(self, dist: f32) -> Affine3A {
        Affine3A::from_quat(Quat::from_rotation_y(self as usize as f32 * FRAC_PI_2))
            * Affine3A::from_translation(v(0.0, 0.0, dist))
    }
}

/// One smooth bend for a whole building. Apply it to every part and they still
/// meet, but nothing is square any more. The ground stays where it is.
#[derive(Clone, Copy, Debug)]
pub struct Crook {
    /// Half the footprint.
    pub half: (f32, f32),
    /// Sideways lean in X and Z, metres per metre of height.
    pub lean: (f32, f32),
    /// Turn around the vertical axis, radians per metre of height.
    pub twist: f32,
    /// How much wider the building gets per metre of height.
    pub flare: f32,
    /// Dip of the middle of the ridge in metres, starting at height `sag_from`
    /// and complete at `sag_to`.
    pub sag: f32,
    pub sag_from: f32,
    pub sag_to: f32,
    /// Dip along X or along Z.
    pub sag_along_x: bool,
}

impl Crook {
    pub fn apply(&self, p: Vec3) -> Vec3 {
        self.level(p.y).apply(p)
    }

    /// Works out what all points at one height share. That is most of the work.
    fn level(&self, y: f32) -> Level<'_> {
        let h = y.max(0.0);
        // Ease in, so foundations sit flat on the lawn.
        let up = h * h / (h + 0.4);
        let ease = |a: f32, b: f32| {
            let t = ((y - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        Level {
            crook: self,
            up,
            turn: (self.twist * up).sin_cos(),
            wider: 1.0 + self.flare * up,
            sag: self.sag * ease(self.sag_from, self.sag_to),
            tilt: ease(0.0, 2.0),
            sway: 0.02 * (y * 1.7).sin(),
        }
    }

    pub fn bend(&self, m: &mut Mesh) {
        const E: f32 = 1e-2;
        let levels = |y: f32| [y - E, y, y + E].map(|y| self.level(y));
        let mut last = (f32::NAN, levels(0.0));
        for v in &mut m.vertices {
            let p = v.position();
            if p.y != last.0 {
                last = (p.y, levels(p.y));
            }
            let [low, here, high] = &last.1;
            let (x, y, z) = (Vec3::X * E, Vec3::Y * E, Vec3::Z * E);
            v.bend(
                here.apply(p),
                Mat3::from_cols(
                    (here.apply(p + x) - here.apply(p - x)) / (2.0 * E),
                    (high.apply(p + y) - low.apply(p - y)) / (2.0 * E),
                    (here.apply(p + z) - here.apply(p - z)) / (2.0 * E),
                ),
            );
        }
    }
}

/// How a [`Crook`] moves the points at one height.
struct Level<'a> {
    crook: &'a Crook,
    up: f32,
    /// Sine and cosine of the turn.
    turn: (f32, f32),
    wider: f32,
    sag: f32,
    tilt: f32,
    sway: f32,
}

impl Level<'_> {
    fn apply(&self, p: Vec3) -> Vec3 {
        let (Crook { half, lean, .. }, up, k) = (self.crook, self.up, self.wider);
        let (s, c) = self.turn;
        let (x, z) = (k * (p.x * c + p.z * s), k * (p.z * c - p.x * s));
        let t = if self.crook.sag_along_x {
            p.x / half.0
        } else {
            p.z / half.1
        };
        let dip = self.sag * (1.0 - t * t);
        // Floors and sills tilt with the lean instead of staying level.
        let tilt = (lean.0 * p.x + lean.1 * p.z) * self.tilt;
        v(
            x + lean.0 * up + self.sway,
            p.y - dip - tilt,
            z + lean.1 * up,
        )
    }
}

/// A hole in a wall, in wall space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    /// Middle of the hole along the wall.
    pub x: f32,
    /// Bottom edge.
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Round instead of square.
    pub round: bool,
}

impl Opening {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            round: false,
        }
    }
    /// Round hole around `(x, y)`.
    pub const fn round(x: f32, y: f32, r: f32) -> Self {
        Self {
            x,
            y: y - r,
            w: 2.0 * r,
            h: 2.0 * r,
            round: true,
        }
    }
    pub fn center(&self) -> Vec3 {
        v(self.x, self.y + self.h * 0.5, 0.0)
    }
    /// The hole's left and right edge at height `y`, if it reaches that far.
    fn at(&self, y: f32) -> Option<(f32, f32)> {
        let t = (y - self.y) / self.h * 2.0 - 1.0;
        if t.abs() >= 1.0 {
            return None;
        }
        let r = self.w
            * 0.5
            * if self.round {
                (1.0 - t * t).sqrt()
            } else {
                1.0
            };
        Some((self.x - r, self.x + r))
    }
}

/// How a wall is made.
#[derive(Clone, Copy, Debug)]
pub struct WallStyle {
    pub outside: Rgb,
    pub inside: Rgb,
    pub thickness: f32,
    /// Height of one course of boards. Put the edges of openings on multiples
    /// of this above the wall's bottom; the window frame hides small misses.
    pub board: f32,
    /// Overlapping boards outside, or plain plaster on both sides.
    pub siding: bool,
    /// Second colour for striped wallpaper inside.
    pub stripe: Option<Rgb>,
}

/// One breakable stretch of wall from `x.0` to `x.1` and `y.0` to `y.1`.
///
/// The whole wall spans `whole`; ends inside it are ragged, board by board, and
/// match the neighbouring stretch if that uses the same `seed`. `clip` narrows
/// the wall by height, which makes gables and dormer cheeks.
pub fn wall(
    x: (f32, f32),
    y: (f32, f32),
    whole: (f32, f32),
    openings: &[Opening],
    clip: &dyn Fn(f32) -> (f32, f32),
    style: &WallStyle,
    seed: u32,
) -> Mesh {
    let mut m = Mesh::new();
    let rows = ((y.1 - y.0) / style.board).round().max(1.0) as i32;
    let t = style.thickness;
    let inner = Surface::paint(style.inside);
    let raw = Surface::wood(palette::WOOD_LIGHT, Grain::X);
    let end = |e: f32, r: i32| {
        let flush = (e - whole.0).abs() < 1e-3 || (e - whole.1).abs() < 1e-3;
        if flush {
            e
        } else {
            e + (noise(seed, (e * 100.0) as i32, r) - 0.5) * 0.34
        }
    };
    for r in 0..rows {
        let step = (y.1 - y.0) / rows as f32;
        let (lo, hi) = (y.0 + step * r as f32, y.0 + step * (r + 1) as f32);
        let mid = (lo + hi) * 0.5;
        let (a, b) = (end(x.0, r), end(x.1, r));
        // Left and right edges at the bottom and top of this board.
        let edges = |yy: f32| {
            let c = clip(yy);
            let mut e = vec![a.max(c.0)];
            let mut holes: Vec<_> = openings
                .iter()
                .filter(|o| o.at(mid).is_some())
                .map(|o| {
                    o.at(yy.clamp(o.y + 0.02, o.y + o.h - 0.02))
                        .unwrap_or((o.x, o.x))
                })
                .collect();
            holes.sort_by(|p, q| p.0.total_cmp(&q.0));
            for (p, q) in holes {
                e.extend([p, q]);
            }
            e.push(b.min(c.1));
            e
        };
        let (e0, e1) = (edges(lo), edges(hi));
        for (k, (p, q)) in e0.chunks_exact(2).zip(e1.chunks_exact(2)).enumerate() {
            let (p, mut q) = ([p[0], p[1]], [q[0], q[1]]);
            if (p[1] - p[0]) + (q[1] - q[0]) < 0.08 {
                continue;
            }
            if q[1] < q[0] {
                q = [(q[0] + q[1]) * 0.5; 2];
            }
            if p[1] < p[0] {
                continue;
            }
            let n = |i: i32| noise(seed, r * 8 + k as i32, i);
            let flat = |z: f32| {
                [
                    v(p[0], lo, z),
                    v(p[1], lo, z),
                    v(q[1], hi, z),
                    v(q[0], hi, z),
                ]
            };
            if style.siding {
                let c = style.outside.shade(0.93 + 0.13 * n(1));
                let (l, d) = (0.016, 0.05 + 0.014 * n(2));
                let j = 0.012 * (n(3) - 0.5);
                let f = [
                    v(p[0], lo - l + j, d),
                    v(p[1], lo - l - j, d),
                    v(q[1], hi - 0.002, 0.014),
                    v(q[0], hi - 0.002, 0.014),
                ];
                lid(&mut m, f, flat(-0.01), 0.022, Surface::wood(c, Grain::X));
                slab(&mut m, flat(-0.02), flat(-t), raw, inner, raw);
            } else {
                slab(
                    &mut m,
                    flat(0.0),
                    flat(-t),
                    Surface::paint(style.outside),
                    inner,
                    inner,
                );
            }
            if let Some(stripe) = style.stripe {
                // Paper strips, a hair proud of the wall.
                let (lo_u, hi_u, w) = (p[0].max(q[0]), p[1].min(q[1]), 0.5);
                for i in (lo_u / w).floor() as i32..(hi_u / w).ceil() as i32 {
                    let (a, b) = ((i as f32 * w).max(lo_u), ((i + 1) as f32 * w).min(hi_u));
                    let color = if i.rem_euclid(2) == 0 {
                        stripe
                    } else {
                        style.inside
                    };
                    if b > a {
                        let z = -t - 0.004;
                        m.panel(
                            [v(b, lo, z), v(a, lo, z), v(a, hi, z), v(b, hi, z)],
                            Surface::paint(color),
                        );
                    }
                }
            }
        }
    }
    m
}

/// A wall of upright planks, each a solid board: for sheds and fences.
/// Planks are counted from the middle, so stretches with neighbouring `planks`
/// ranges fit together. `top` gives the wall height along X.
pub fn plank_wall(
    planks: std::ops::Range<i32>,
    plank: f32,
    y0: f32,
    top: &dyn Fn(f32) -> f32,
    openings: &[Opening],
    colors: &dyn Fn(i32) -> Rgb,
    seed: u32,
) -> Mesh {
    let mut m = Mesh::new();
    let edge = |k: i32| (k as f32 + 0.3 * (noise(seed, k, 1) - 0.5)) * plank;
    for k in planks {
        let (a, b) = (edge(k), edge(k + 1));
        let (x, w) = ((a + b) * 0.5, b - a);
        let holes = openings.iter().filter_map(|o| {
            let half = o.w * 0.5;
            let d = (x - o.x).abs();
            (d < half).then(|| {
                let r = if o.round {
                    (1.0 - (d / half).powi(2)).sqrt()
                } else {
                    1.0
                } * o.h
                    * 0.5;
                (o.y + o.h * 0.5 - r, o.y + o.h * 0.5 + r)
            })
        });
        let (ta, tb) = (top(a), top(b));
        let height = (ta + tb) * 0.5;
        let z = -0.03
            + 0.012 * if k.rem_euclid(2) == 0 { 1.0 } else { -1.0 }
            + 0.006 * (noise(seed, k, 2) - 0.5);
        for (lo, hi) in cut(y0 - 0.05 * noise(seed, k, 3), height, holes.collect()) {
            let start = m.vertices.len();
            let steps = ((hi - lo) / 0.75).ceil() as usize;
            timber(
                &mut m,
                v(x, lo, z),
                v(x, hi, z),
                Vec3::Z,
                (w + 0.035, 0.05),
                steps,
                Surface::wood(colors(k), Grain::Y),
            );
            for p in &mut m.vertices[start..] {
                if hi == height && p.pos[1] > hi - 1e-3 {
                    p.pos[1] += (p.pos[0] - x) / w * (tb - ta);
                }
            }
            for y in [lo + 0.12, hi - 0.12] {
                if hi - lo > 0.5 {
                    nail(
                        &mut m,
                        v(
                            x + 0.05 * (noise(seed, k, y as i32 + 9) - 0.5),
                            y,
                            z + 0.025,
                        ),
                    );
                }
            }
        }
    }
    m
}

/// Chunky nail head on a surface facing +Z.
fn nail(m: &mut Mesh, at: Vec3) {
    let r = 0.018;
    let q = |z: f32, k: f32| {
        [
            v(-r * k, -r * k, z),
            v(r * k, -r * k, z),
            v(r * k, r * k, z),
            v(-r * k, r * k, z),
        ]
        .map(|p| p + at)
    };
    let n = q(0.012, 0.7);
    let b = q(-0.004, 1.0);
    let s = Surface::new(palette::METAL_DARK, Material::Shiny);
    m.panel(n, s);
    for k in 0..4 {
        let j = (k + 1) % 4;
        m.panel([n[k], b[k], b[j], n[j]], s);
    }
}

/// A beam or post in whole-house space, split so that it bends smoothly.
pub fn beam(a: Vec3, b: Vec3, depth: Vec3, size: (f32, f32), color: Rgb) -> Mesh {
    let mut m = Mesh::new();
    let d = b - a;
    let grain = if d.x.abs() > d.y.abs().max(d.z.abs()) {
        Grain::X
    } else if d.z.abs() > d.y.abs() {
        Grain::Z
    } else {
        Grain::Y
    };
    let steps = (d.length() / 0.9).ceil().max(1.0) as usize;
    let path: Vec<Vec3> = (0..=steps)
        .map(|i| a.lerp(b, i as f32 / steps as f32))
        .collect();
    rail(
        &mut m,
        &path,
        depth,
        size,
        0.04,
        false,
        Surface::wood(color, grain),
    );
    m
}

/// Floor boards running along X with their top at `y`. Ends that are not on
/// `whole` are ragged and match a neighbour with the same `seed`.
pub fn floor(
    x: (f32, f32),
    z: (f32, f32),
    y: f32,
    whole: (f32, f32),
    color: Rgb,
    seed: u32,
) -> Mesh {
    let mut m = Mesh::new();
    let rows = ((z.1 - z.0) / 0.36).round().max(1.0) as i32;
    let w = (z.1 - z.0) / rows as f32;
    for r in 0..rows {
        let c = z.0 + (r as f32 + 0.5) * w;
        let key = (c * 50.0).round() as i32;
        let end = |e: f32| {
            if (e - whole.0).abs() < 1e-3 || (e - whole.1).abs() < 1e-3 {
                e
            } else {
                e + (noise(seed, (e * 100.0) as i32, key) - 0.5) * 0.5
            }
        };
        let lift = 0.008 * noise(seed, key, 5);
        let s = Surface::wood(color.shade(0.88 + 0.2 * noise(seed, key, 6)), Grain::X);
        timber(
            &mut m,
            v(end(x.0), y - 0.035 + lift, c),
            v(end(x.1), y - 0.035 + lift, c),
            Vec3::Y,
            (w - 0.006, 0.07),
            2,
            s,
        );
    }
    m
}

/// Foundation stones along one side, in wall space, from `x.0` to `x.1`. They
/// reach 30 cm below ground.
pub fn foundation(x: (f32, f32), top: f32, depth: f32, rng: &mut Rng) -> Mesh {
    let mut m = Mesh::new();
    let core = |z: f32| {
        [
            v(x.0, -0.3, z),
            v(x.1, -0.3, z),
            v(x.1, top - 0.02, z),
            v(x.0, top - 0.02, z),
        ]
    };
    let mortar = Surface::new(palette::MORTAR.shade(0.8), Material::Grit);
    slab(&mut m, core(0.0), core(-depth), mortar, mortar, mortar);
    let mut at = x.0;
    while at < x.1 - 0.05 {
        let mut w = rng.range(0.42, 0.72);
        if x.1 - at - w < 0.3 {
            w = x.1 - at;
        }
        let split = if rng.unit() < 0.35 {
            rng.range(0.4, 0.6) * top
        } else {
            top
        };
        for (lo, hi) in cut(-0.3, top, vec![(split, split)]) {
            let j = rng.jitter(0.025);
            let c = palette::CONCRETE
                .mix(palette::PATH_STONE, rng.unit() * 0.8)
                .shade(rng.range(0.86, 1.08));
            let g = 0.012;
            let z = rng.range(0.05, 0.11);
            let q = |z: f32, i: f32| {
                [
                    v(at + g + i, lo + g, z),
                    v(at + w - g - i, lo + g, z),
                    v(at + w - g - i, hi - g - i * 0.4, z),
                    v(at + g + i, hi - g - i * 0.4, z),
                ]
            };
            let mut f = q(z, 0.02);
            f[2] += v(j.x, 0.0, j.z);
            f[3] += v(j.y, 0.0, -j.z);
            lid(
                &mut m,
                f,
                q(-0.03, 0.0),
                0.05,
                Surface::new(c, Material::Grit),
            );
        }
        at += w;
    }
    m
}

/// Cross-section of a roof slope: straight or, with `hollow`, curved in like a
/// witch's hat. Heights are for the top of the roof deck.
#[derive(Clone, Copy, Debug)]
pub struct RoofCurve {
    /// Horizontal distance from ridge to eave.
    pub run: f32,
    pub ridge: f32,
    pub eave: f32,
    pub hollow: f32,
}

impl RoofCurve {
    /// Height at horizontal distance `d` from the ridge.
    pub fn height(&self, d: f32) -> f32 {
        let t = (d / self.run).clamp(0.0, 1.0);
        self.ridge + (self.eave - self.ridge) * t - self.hollow * 4.0 * t * (1.0 - t)
    }
    /// Distance from the ridge at which the roof has height `y`.
    pub fn reach(&self, y: f32) -> f32 {
        let (mut lo, mut hi) = (0.0, self.run);
        for _ in 0..20 {
            let mid = (lo + hi) * 0.5;
            if self.height(mid) > y {
                lo = mid
            } else {
                hi = mid
            }
        }
        lo
    }
    /// Length measured up the slope.
    pub fn length(&self) -> f32 {
        (0..24).map(|i| self.chord(i)).sum()
    }
    fn chord(&self, i: usize) -> f32 {
        let (a, b) = (self.run * i as f32 / 24.0, self.run * (i + 1) as f32 / 24.0);
        (b - a).hypot(self.height(b) - self.height(a))
    }
    /// Distance from the ridge after going `s` metres up from the eave.
    pub fn up(&self, mut s: f32) -> f32 {
        for i in (0..24).rev() {
            let c = self.chord(i);
            if s <= c {
                return self.run * (i as f32 + 1.0 - s / c) / 24.0;
            }
            s -= c;
        }
        0.0
    }
}

/// Look of a tiled roof.
#[derive(Clone, Copy, Debug)]
pub struct RoofStyle {
    pub color: Rgb,
    /// Width and visible length of one tile.
    pub tile: (f32, f32),
    /// Colour of the boards under the tiles, seen from inside.
    pub deck: Rgb,
}

/// Part of one roof slope: overlapping chunky tiles on a boarded deck.
///
/// `at(u, s)` gives the deck surface `u` metres along the eave (left to right,
/// seen from outside) and `s` metres up the slope. `rows` picks courses and
/// `columns` tiles along `u`; `open(s)` lists the stretches of `u` that have
/// roof at all, which cuts eaves, valleys and holes for dormers. Neighbours
/// with the same `seed` interlock.
pub fn roof_slab(
    at: &dyn Fn(f32, f32) -> Vec3,
    rows: std::ops::Range<i32>,
    columns: std::ops::Range<i32>,
    open: &dyn Fn(f32) -> Vec<(f32, f32)>,
    style: &RoofStyle,
    seed: u32,
) -> Mesh {
    let mut m = Mesh::new();
    let (tw, th) = style.tile;
    let lift = |u: f32, s: f32, by: f32| {
        let e = 0.02;
        let n = (at(u + e, s) - at(u - e, s)).cross(at(u, s + e) - at(u, s - e));
        at(u, s) + n.normalize_or(Vec3::Y) * by
    };
    let edge = |r: i32, k: i32| {
        (k as f32 + 0.5 * r.rem_euclid(2) as f32 + 0.24 * (noise(seed, k, r) - 0.5)) * tw
    };
    for r in rows {
        let (lo, hi) = (r as f32 * th, (r + 1) as f32 * th);
        let clear = open((lo + hi) * 0.5);
        let (first, last) = (edge(r, columns.start), edge(r, columns.end));
        for (a, b) in clear.iter().map(|c| (c.0.max(first), c.1.min(last))) {
            // Two pieces, so the deck follows a sagging ridge.
            for i in 0..2 {
                let (p, q) = (
                    a + (b - a) * i as f32 * 0.5,
                    a + (b - a) * (i + 1) as f32 * 0.5,
                );
                if q - p < 0.02 {
                    continue;
                }
                let f = |by: f32| {
                    [
                        lift(p, lo, by),
                        lift(q, lo, by),
                        lift(q, hi, by),
                        lift(p, hi, by),
                    ]
                };
                let s = Surface::wood(style.deck.shade(0.85 + 0.25 * noise(seed, r, 77)), Grain::X);
                slab(&mut m, f(0.0), f(-0.06), s, s, s);
            }
        }
        for k in columns.clone() {
            let (a, b) = (edge(r, k), edge(r, k + 1));
            for (c0, c1) in &clear {
                let (a, b) = (a.max(*c0), b.min(*c1));
                if b - a < 0.06 {
                    continue;
                }
                let n = |i: i32| noise(seed ^ 0x55, k * 64 + r, i);
                let whole = b - a > tw * 0.6;
                if whole && n(1) < 0.012 {
                    continue; // a missing tile
                }
                // Now and then one has slipped.
                let slip = if whole && n(2) < 0.05 { 0.12 } else { 0.0 };
                let (s0, s1) = (lo - 0.09 - 0.06 * n(3) - slip, hi);
                let turn = (n(4) - 0.5) * if slip > 0.0 { 0.16 } else { 0.05 };
                let g = 0.006;
                let h = 0.085 + 0.025 * n(5);
                let f = [
                    lift(a + g, s0 + turn, h),
                    lift(b - g, s0 - turn, h),
                    lift(b - g, s1, 0.03),
                    lift(a + g, s1, 0.03),
                ];
                let k = [
                    lift(a + g, s0 + turn, 0.012),
                    lift(b - g, s0 - turn, 0.012),
                    lift(b - g, s1, -0.01),
                    lift(a + g, s1, -0.01),
                ];
                let c = style.color.shade(0.82 + 0.34 * n(6));
                // The upper edge is always under the next course.
                let turned = |c: [Vec3; 4]| [c[3], c[0], c[1], c[2]];
                lid_sides(
                    &mut m,
                    turned(f),
                    turned(k),
                    0.035,
                    Surface::new(c, Material::Grit),
                    3,
                );
                if r == 0 {
                    // The lowest course can be seen from beneath.
                    m.panel([k[1], k[0], k[3], k[2]], Surface::new(c, Material::Grit));
                }
            }
        }
    }
    m
}

/// Row of ridge caps along a path.
pub fn ridge_caps(path: &[Vec3], size: f32, color: Rgb, rng: &mut Rng) -> Mesh {
    let mut m = Mesh::new();
    for w in path.windows(2) {
        let d = (w[1] - w[0]).normalize_or(Vec3::X);
        let side = d.cross(Vec3::Y).normalize_or(Vec3::Z);
        let c = color.shade(rng.range(0.8, 1.12));
        let j = rng.range(-0.02, 0.03);
        // A saddle: two sloping lids sharing the ridge line.
        let p =
            |along: f32, out: f32, y: f32| w[0].lerp(w[1], along) + side * out + Vec3::Y * (y + j);
        let hood: [Vec3; 8] = [
            p(-0.04, -size, -size * 0.75),
            p(1.05, -size, -size * 0.75),
            p(-0.04, -size * 0.35, size * 0.34),
            p(1.05, -size * 0.35, size * 0.28),
            p(-0.04, size, -size * 0.75),
            p(1.05, size, -size * 0.75),
            p(-0.04, size * 0.35, size * 0.34),
            p(1.05, size * 0.35, size * 0.28),
        ];
        m.hexa(hood, 0.05, Surface::new(c, Material::Grit));
    }
    m
}

/// Board along the sloping edge of a roof, or any other curved trim.
pub fn curved_trim(path: &[Vec3], depth: Vec3, size: (f32, f32), color: Rgb) -> Mesh {
    let mut m = Mesh::new();
    rail(
        &mut m,
        path,
        depth,
        size,
        0.025,
        false,
        Surface::paint(color),
    );
    m
}

/// Crooked brick stack standing at `base`, `w` wide, with a slab and pots on
/// top. `wander` pushes the middle sideways, giving it an S shape.
pub fn chimney(base: Vec3, w: f32, height: f32, wander: f32, pots: u32, rng: &mut Rng) -> Mesh {
    let mut m = Mesh::new();
    let courses = (height / 0.21).round().max(2.0) as i32;
    let step = height / courses as f32;
    let grit = |c: Rgb| Surface::new(c, Material::Grit);
    let mortar = grit(palette::MORTAR.shade(0.85));
    let hw = w * 0.5;
    timber(
        &mut m,
        Vec3::ZERO,
        v(0.0, height, 0.0),
        Vec3::Z,
        (w - 0.05, w - 0.05),
        courses as usize / 2,
        mortar,
    );
    for r in 0..courses {
        let y = r as f32 * step;
        let turn =
            Affine3A::from_translation(v(rng.range(-0.012, 0.012), y, rng.range(-0.012, 0.012)));
        let flare = if r + 2 >= courses { 0.06 } else { 0.0 };
        for face in 0..4 {
            let q = Affine3A::from_rotation_y(face as f32 * FRAC_PI_2);
            let split = if (r + face) % 2 == 0 {
                rng.range(0.28, 0.42)
            } else {
                rng.range(0.58, 0.72)
            };
            for (a, b) in [(0.0, split), (split, 1.0)] {
                let c = palette::BRICK
                    .mix(palette::ROOF_BRICK, rng.unit())
                    .shade(rng.range(0.8, 1.16));
                let out = hw
                    + 0.012
                    + flare
                    + if rng.unit() < 0.18 {
                        0.045
                    } else {
                        rng.range(0.0, 0.015)
                    };
                let e = hw + flare;
                let (x0, x1) = (-e + 2.0 * e * a + 0.008, -e + 2.0 * e * b - 0.008);
                let at = |z: f32| {
                    [
                        v(x0, 0.01, z),
                        v(x1, 0.01, z),
                        v(x1, step - 0.012, z),
                        v(x0, step - 0.012, z),
                    ]
                    .map(|p| (turn * q).transform_point3(p))
                };
                lid(&mut m, at(out), at(hw - 0.05), 0.028, grit(c));
            }
        }
    }
    let top = height + 0.05;
    m.block(
        v(0.0, top, 0.0),
        v(w + 0.28, 0.13, w + 0.28),
        0.04,
        grit(palette::CONCRETE.shade(1.05)),
    );
    for i in 0..pots {
        let x = (i as f32 - (pots as f32 - 1.0) * 0.5) * w * 0.52;
        let r = 0.13;
        let h = 0.34 + 0.12 * i as f32;
        let pot = Surface::new(
            palette::PIPE_COPPER.mix(palette::ROOF_BRICK, 0.4),
            Material::Grit,
        );
        m.lathe(
            v(x, top + 0.05, 0.0),
            &[
                (r * 1.15, 0.0),
                (r * 0.85, h * 0.8),
                (r * 1.2, h * 0.82),
                (r * 1.2, h),
                (r * 0.75, h),
                (r * 0.7, h * 0.7),
                (0.0, h * 0.7),
            ],
            9,
            pot,
        );
    }
    m.bend_from(0, |p| {
        let t = p.y / height;
        base + p
            + v(
                wander * (t * 4.2).sin() * t,
                0.0,
                wander * 0.4 * (t * 3.0).sin(),
            )
    });
    m
}

/// What fills a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    /// Sky-blue glass with a painted glint.
    Glass,
    /// Lamp-lit room behind.
    Lit,
}

/// Look of a window.
#[derive(Clone, Copy, Debug)]
pub struct WindowStyle {
    pub frame: Rgb,
    pub pane: Pane,
    /// Panes across and up.
    pub grid: (u32, u32),
    pub shutters: Option<Rgb>,
    pub flower_box: bool,
    pub curtains: Option<Rgb>,
    /// Wall thickness, so that the inside gets a frame as well.
    pub thickness: f32,
}

/// Window in wall space filling `o`: outer and inner frame, bars, two-sided
/// pane, sill, and optional curtains, shutters and flower box.
pub fn window(o: &Opening, style: &WindowStyle, rng: &mut Rng) -> Mesh {
    let mut m = Mesh::new();
    let c = o.center();
    let trim = Surface::paint(style.frame);
    let (hw, hh) = (o.w * 0.5, o.h * 0.5);
    let z = -0.05;
    // Pane: brighter at the top when lit, a pale streak when it is glass.
    let (material, top, low) = match style.pane {
        Pane::Glass => (
            Material::Shiny,
            palette::WINDOW_GLASS.mix(palette::CLOUD, 0.35),
            palette::WINDOW_GLASS.shade(0.72),
        ),
        Pane::Lit => (
            Material::Glow,
            palette::WINDOW_GLOW,
            palette::WINDOW_GLOW.mix(palette::PIPE_COPPER, 0.75),
        ),
    };
    let start = m.vertices.len();
    let sheet = Surface::new(top, material);
    let sides = if o.round { 16 } else { 4 };
    let rim: Vec<Vec3> = if o.round {
        loop_path(c, (hw + 0.02, hh + 0.02), sides)
    } else {
        [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
            .map(|(x, y)| c + v(x * (hw + 0.02), y * (hh + 0.02), 0.0))
            .to_vec()
    };
    for (n, dz) in [(Vec3::Z, z + 0.012), (Vec3::NEG_Z, z - 0.012)] {
        let hub = m.vertex(c + Vec3::Z * dz, n, sheet);
        let ids: Vec<u32> = rim
            .iter()
            .map(|p| m.vertex(*p + Vec3::Z * dz, n, sheet))
            .collect();
        for i in 0..sides {
            let (a, b) = (ids[i], ids[(i + 1) % sides]);
            if n.z > 0.0 {
                m.tri(hub, a, b)
            } else {
                m.tri(hub, b, a)
            }
        }
    }
    m.tint_from(start, |p, _| low.mix(top, (p.y - o.y) / o.h));
    if style.pane == Pane::Glass && !o.round {
        let glint = Surface::new(palette::WINDOW_GLASS.mix(palette::CLOUD, 0.8), material);
        for (x, w) in [(-0.45, 0.2), (-0.1, 0.09)] {
            let p = |x: f32, y: f32| c + v(x * hw, y * hh, z + 0.018);
            m.panel(
                [
                    p(x - 0.25, -0.75),
                    p(x - 0.25 + w * 2.0, -0.75),
                    p(x + 0.25 + w * 2.0, 0.8),
                    p(x + 0.25, 0.8),
                ],
                glint,
            );
        }
    }
    if let Some(cloth) = style.curtains {
        for side in [-1.0f32, 1.0] {
            for i in 0..3 {
                // Cloth in front of a lamp glows a little itself.
                let c0 = cloth.shade(1.0 - 0.12 * i as f32);
                let s = if style.pane == Pane::Lit {
                    Surface::new(
                        c0.mix(palette::WINDOW_GLOW, 0.12).shade(0.8),
                        Material::Glow,
                    )
                } else {
                    Surface::new(c0, Material::Soft)
                };
                let x = |k: f32, y: f32| c.x + side * hw * (1.0 - 0.17 * k * (1.0 + 0.25 * y));
                let (k, y0, y1) = (i as f32, c.y - hh * (0.95 - 0.1 * i as f32), c.y + hh);
                let zc = z + 0.03 - 0.005 * k;
                let mut f = [
                    v(x(k + 1.1, -1.0), y0, zc),
                    v(x(k, -1.0), y0, zc),
                    v(x(k, 1.0), y1, zc),
                    v(x(k + 1.1, 1.0), y1, zc),
                ];
                if side < 0.0 {
                    f = [f[1], f[0], f[3], f[2]];
                }
                m.panel(f, s);
            }
        }
    }
    // Frames outside and inside.
    let t = style.thickness;
    if o.round {
        let ring = loop_path(c, (hw + 0.045, hh + 0.045), sides);
        rail(
            &mut m,
            &ring.iter().map(|p| *p + Vec3::Z * 0.04).collect::<Vec<_>>(),
            Vec3::Z,
            (0.15, 0.13),
            0.035,
            true,
            trim,
        );
        rail(
            &mut m,
            &ring.iter().map(|p| *p - Vec3::Z * t).collect::<Vec<_>>(),
            Vec3::Z,
            (0.12, 0.05),
            0.015,
            true,
            trim,
        );
    } else {
        let j = 0.018;
        let mut bar = |a: Vec3, b: Vec3, w: f32, d: f32, dz: f32| {
            let (a, b) = (
                a + v(rng.range(-j, j), rng.range(-j, j), dz),
                b + v(rng.range(-j, j), rng.range(-j, j), dz),
            );
            timber(
                &mut m,
                a,
                b,
                Vec3::Z,
                (w, d),
                1,
                trim.color(style.frame.shade(rng.range(0.95, 1.03))),
            );
        };
        let (x0, x1, y0, y1) = (c.x - hw, c.x + hw, c.y - hh, c.y + hh);
        for (d, dz, grow) in [(0.14, 0.035, 0.05), (0.05, -t, 0.04)] {
            bar(
                v(x0 - grow, y0 - 0.03, 0.0),
                v(x0 - grow, y1 + 0.02, 0.0),
                0.14,
                d,
                dz,
            );
            bar(
                v(x1 + grow, y0 - 0.03, 0.0),
                v(x1 + grow, y1 + 0.02, 0.0),
                0.14,
                d,
                dz,
            );
            // Lintel and sill stick out past the uprights.
            bar(
                v(x0 - grow - 0.12, y1 + grow, 0.0),
                v(x1 + grow + 0.12, y1 + grow, 0.0),
                0.17,
                d + 0.03,
                dz + 0.004,
            );
            bar(
                v(x0 - grow - 0.14, y0 - grow, 0.0),
                v(x1 + grow + 0.14, y0 - grow, 0.0),
                0.11,
                d + 0.09,
                dz + if dz > 0.0 { 0.035 } else { -0.02 },
            );
        }
    }
    // Bars across the pane.
    let (nx, ny) = style.grid;
    for i in 1..nx {
        let x = c.x - hw + o.w * i as f32 / nx as f32;
        timber(
            &mut m,
            v(x, c.y - hh, z),
            v(x, c.y + hh, z),
            Vec3::Z,
            (0.055, 0.1),
            1,
            trim,
        );
    }
    for i in 1..ny {
        let y = c.y - hh + o.h * i as f32 / ny as f32;
        timber(
            &mut m,
            v(c.x - hw, y, z),
            v(c.x + hw, y, z),
            Vec3::Z,
            (0.05, 0.09),
            1,
            trim,
        );
    }
    if let Some(paint) = style.shutters {
        for side in [-1.0f32, 1.0] {
            let w = hw * 0.82;
            let start = m.vertices.len();
            let s = |k: f32| Surface::wood(paint.shade(k), Grain::Y);
            for i in 0..2 {
                let x = w * (i as f32 * 0.5 - 0.25);
                timber(
                    &mut m,
                    v(x, -hh - 0.03, 0.0),
                    v(x, hh + 0.03, 0.0),
                    Vec3::Z,
                    (w * 0.49, 0.05),
                    1,
                    s(0.94 + 0.1 * i as f32),
                );
            }
            for y in [-0.62, 0.62] {
                timber(
                    &mut m,
                    v(-w * 0.45, y * hh, 0.03),
                    v(w * 0.45, y * hh, 0.03),
                    Vec3::Z,
                    (0.11, 0.05),
                    1,
                    s(1.12),
                );
            }
            let hang = side * rng.range(-0.01, 0.06);
            m.transform_from(
                start,
                Affine3A::from_rotation_translation(
                    Quat::from_rotation_z(hang) * Quat::from_rotation_y(side * -0.12),
                    c + v(side * (hw + 0.14 + w * 0.5), 0.0, 0.1),
                ),
            );
        }
    }
    if style.flower_box {
        let (y, w) = (c.y - hh - 0.3, o.w + 0.2);
        let mut k = box_corners(v(c.x - w * 0.5, y, 0.06), v(c.x + w * 0.5, y + 0.25, 0.36));
        for (i, p) in k.iter_mut().enumerate() {
            if i & 2 == 0 {
                p.x += (c.x - p.x) * 0.1;
                p.z -= 0.03;
            }
        }
        m.hexa(
            k,
            0.03,
            Surface::wood(palette::WOOD_DARK.mix(palette::WOOD_LIGHT, 0.35), Grain::X),
        );
        m.block(
            v(c.x, y + 0.25, 0.21),
            v(w - 0.08, 0.06, 0.22),
            0.02,
            Surface::new(palette::SOIL_TOPSOIL, Material::Grit),
        );
        let n = (w / 0.16) as i32;
        for i in 0..n {
            let x = c.x + w * ((i as f32 + 0.5) / n as f32 - 0.5) * 0.92;
            let at = v(x + rng.range(-0.02, 0.02), y + 0.28, rng.range(0.14, 0.28));
            m.ball(
                at,
                v(0.12, 0.1, 0.11),
                Quat::IDENTITY,
                3,
                Surface::new(
                    palette::HEDGE.mix(palette::GRASS, rng.unit()),
                    Material::Soft,
                ),
            );
            let petals = [
                palette::BLOSSOM,
                palette::WALL_BUTTER,
                palette::CLOUD,
                palette::BLOSSOM,
            ][i as usize % 4];
            let up = v(rng.range(-0.4, 0.4), 0.7, 0.8);
            blossom(
                &mut m,
                at + v(0.0, 0.1, 0.05) + up * 0.05,
                up,
                rng.range(0.075, 0.1),
                Surface::new(petals, Material::Soft),
                Surface::paint(palette::MONEY),
            );
        }
    }
    m
}

/// Front door in wall space filling `o`: frame, planks, straps, knob and an
/// optional round lit window. `ajar` opens it inwards, in radians.
pub fn door(
    o: &Opening,
    color: Rgb,
    frame: Rgb,
    porthole: bool,
    ajar: f32,
    thickness: f32,
    rng: &mut Rng,
) -> Mesh {
    let mut m = Mesh::new();
    let (x0, x1, y1) = (o.x - o.w * 0.5, o.x + o.w * 0.5, o.y + o.h);
    let trim = Surface::paint(frame);
    for (z, d) in [(0.04, 0.16), (-thickness, 0.06)] {
        for x in [x0 - 0.05, x1 + 0.05] {
            timber(
                &mut m,
                v(x, o.y - 0.02, z),
                v(x + rng.range(-0.02, 0.02), y1 + 0.02, z),
                Vec3::Z,
                (0.17, d),
                2,
                trim,
            );
        }
        timber(
            &mut m,
            v(x0 - 0.24, y1 + 0.09, z),
            v(x1 + 0.24, y1 + 0.05, z),
            Vec3::Z,
            (0.2, d + 0.05),
            1,
            trim,
        );
    }
    timber(
        &mut m,
        v(x0 - 0.1, o.y + 0.015, 0.02),
        v(x1 + 0.1, o.y + 0.015, 0.02),
        Vec3::Y,
        (0.24, 0.05),
        1,
        Surface::wood(palette::WOOD_DARK, Grain::X),
    );
    // The leaf hangs from its left edge, in its own space.
    let start = m.vertices.len();
    let (w, h) = (o.w - 0.03, o.h - 0.05);
    let planks = (w / 0.24).round().max(2.0) as i32;
    let pw = w / planks as f32;
    for i in 0..planks {
        let x = (i as f32 + 0.5) * pw;
        let s = Surface::wood(color.shade(rng.range(0.92, 1.08)), Grain::Y);
        timber(
            &mut m,
            v(x, 0.0, 0.0),
            v(x, h, 0.0),
            Vec3::Z,
            (pw - 0.004, 0.07 + 0.01 * (i % 2) as f32),
            2,
            s,
        );
    }
    let dark = Surface::wood(color.shade(0.78), Grain::X);
    let iron = Surface::new(palette::METAL_DARK, Material::Shiny);
    for (y, tilt) in [(0.14, 0.02), (0.86, -0.02)] {
        if porthole && y > 0.5 {
            continue;
        }
        for z in [0.05, -0.05] {
            timber(
                &mut m,
                v(0.05, h * (y - tilt), z),
                v(w - 0.05, h * (y + tilt), z),
                Vec3::Z,
                (0.17, 0.04),
                1,
                dark,
            );
        }
    }
    for y in [0.3, 0.93] {
        timber(
            &mut m,
            v(-0.03, h * y, 0.058),
            v(w * if porthole { 0.32 } else { 0.62 }, h * y, 0.058),
            Vec3::Z,
            (0.07, 0.03),
            1,
            iron,
        );
    }
    if porthole {
        let c = v(w * 0.5, h * 0.68, 0.0);
        let r = w * 0.25;
        let ring = loop_path(c, (r, r), 14);
        for z in [0.05f32, -0.05] {
            let glass = Surface::new(palette::WINDOW_GLOW, Material::Glow);
            let n = Vec3::Z * z.signum();
            let hub = m.vertex(c + n * 0.055, n, glass);
            let ids: Vec<u32> = ring
                .iter()
                .map(|p| {
                    m.vertex(
                        *p + n * 0.055,
                        n,
                        glass.color(palette::WINDOW_GLOW.mix(palette::PIPE_COPPER, 0.6)),
                    )
                })
                .collect();
            for i in 0..14 {
                let (a, b) = (ids[i], ids[(i + 1) % 14]);
                if z > 0.0 {
                    m.tri(hub, a, b)
                } else {
                    m.tri(hub, b, a)
                }
            }
            rail(
                &mut m,
                &ring.iter().map(|p| *p + Vec3::Z * z).collect::<Vec<_>>(),
                Vec3::Z,
                (0.09, 0.08),
                0.02,
                true,
                trim,
            );
            for d in [Vec3::X, Vec3::Y] {
                timber(
                    &mut m,
                    c - d * r + n * 0.055,
                    c + d * r + n * 0.055,
                    Vec3::Z,
                    (0.035, 0.03),
                    1,
                    trim,
                );
            }
        }
    }
    let brass = Surface::new(palette::MONEY, Material::Shiny);
    m.ball(
        v(w - 0.13, h * 0.45, 0.1),
        Vec3::splat(0.055),
        Quat::IDENTITY,
        5,
        brass,
    );
    m.ball(
        v(w - 0.13, h * 0.45, -0.1),
        Vec3::splat(0.055),
        Quat::IDENTITY,
        4,
        brass,
    );
    let place = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(ajar) * Quat::from_rotation_z(rng.range(-0.012, 0.012)),
        v(x0 + 0.015, o.y + 0.045, -0.05),
    );
    m.transform_from(start, place);
    m
}

/// Wall lantern in wall space, hanging from a bracket at `at`.
pub fn porch_lamp(at: Vec3) -> Mesh {
    let mut m = Mesh::new();
    let iron = Surface::new(palette::METAL_DARK, Material::Shiny);
    m.block(at + v(0.0, 0.0, 0.05), v(0.1, 0.22, 0.05), 0.015, iron);
    m.tube(
        &[
            (at + v(0.0, 0.05, 0.06), 0.018),
            (at + v(0.0, 0.16, 0.16), 0.018),
            (at + v(0.0, 0.12, 0.25), 0.018),
        ],
        5,
        iron,
    );
    let c = at + v(0.0, -0.12, 0.25);
    m.lathe(c, &[(0.0, -0.13), (0.07, -0.12), (0.06, -0.1)], 6, iron);
    m.lathe(
        c,
        &[(0.05, -0.1), (0.095, 0.08), (0.0, 0.1)],
        6,
        Surface::new(palette::WINDOW_GLOW, Material::Glow),
    );
    m.lathe(c, &[(0.13, 0.08), (0.05, 0.19), (0.0, 0.25)], 6, iron);
    m.lathe(c, &[(0.0, 0.08), (0.13, 0.08)], 6, iron);
    m
}

/// Bent metal stovepipe with a hat, leaving a wall or roof at `at`.
pub fn stovepipe(at: Vec3, height: f32, r: f32) -> Mesh {
    let mut m = Mesh::new();
    let s = Surface::new(palette::METAL, Material::Shiny);
    let top = at + v(0.1, height, 0.05);
    m.tube(
        &[
            (at, r),
            (at + v(-0.05, height * 0.3, 0.0), r),
            (at + v(0.13, height * 0.62, 0.02), r),
            (top, r),
        ],
        9,
        s,
    );
    for (p, k) in [
        (at + v(-0.05, height * 0.3, 0.0), 1.18),
        (at + v(0.13, height * 0.62, 0.02), 1.18),
    ] {
        m.lathe(
            p - Vec3::Y * 0.04,
            &[(r, 0.0), (r * k, 0.01), (r * k, 0.07), (r, 0.08)],
            9,
            s.color(palette::METAL_DARK),
        );
    }
    let hat = m.vertices.len();
    m.lathe(
        Vec3::ZERO,
        &[(0.0, 0.0), (r * 2.1, 0.0), (r * 1.9, 0.04), (0.0, r * 1.5)],
        9,
        s.color(palette::METAL_DARK),
    );
    m.transform_from(
        hat,
        Affine3A::from_rotation_translation(Quat::from_rotation_z(-0.3), top + Vec3::Y * r * 1.6),
    );
    for a in [0.0, TAU / 3.0, TAU * 2.0 / 3.0] {
        let d = v(a.cos(), 0.0, a.sin()) * r * 0.8;
        m.tube(
            &[(top + d, 0.012), (top + d + Vec3::Y * r * 1.7, 0.012)],
            4,
            s,
        );
    }
    m
}

/// Porch or doorstep: boarded deck on a skirt, with steps down to +Z.
/// `x` and `z` are its extent, `y` the top.
pub fn porch_deck(x: (f32, f32), z: (f32, f32), y: f32, steps: u32, rng: &mut Rng) -> Mesh {
    let mut m = floor(x, z, y, x, palette::WOOD_LIGHT.shade(0.95), 31);
    let c = (x.0 + x.1) * 0.5;
    let dark = Surface::wood(palette::WOOD_DARK, Grain::X);
    m.block(
        v(c, y * 0.5 - 0.1, (z.0 + z.1) * 0.5),
        v(x.1 - x.0 - 0.14, y + 0.06, z.1 - z.0 - 0.14),
        0.03,
        dark,
    );
    for i in 0..steps {
        let top = y * (steps - i) as f32 / (steps + 1) as f32;
        let front = z.1 + 0.32 * (i + 1) as f32;
        let w = 0.8 + 0.09 * i as f32;
        let j = rng.jitter(0.025);
        m.block(
            v(c + j.x, top - 0.04, front - 0.16),
            v(w * 2.0, 0.09, 0.4),
            0.03,
            Surface::wood(palette::WOOD_LIGHT.shade(rng.range(0.9, 1.05)), Grain::X),
        );
        m.block(
            v(c, top * 0.5 - 0.09, front - 0.18),
            v(w * 2.0 - 0.16, top + 0.06, 0.3),
            0.02,
            dark,
        );
    }
    m
}
