//! Blades of grass that stand on the lawn near the eye: one square of them, drawn many times, and a
//! map that tells each blade its colour and height.

use crate::garden::Turf;
use crate::mesh::{Grow, Material, Mesh, Rng, Surface};
use crate::palette::Rgb;
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;
use std::ops::Range;

/// Texels of the map along x and z.
pub const SIZE: (usize, usize) = (160, 256);
/// Side of one square of grass in metres.
pub const SQUARE: f32 = 2.5;
/// Blades stand in full up to the first distance and are gone at the second, in metres.
pub const REACH: [f32; 2] = [4.5, 8.0];
/// The tallest blade in metres. The map makes most of them shorter.
const TALL: f32 = 0.19;
/// Blades in a square far away, and in one near the eye.
const BLADES: [u32; 2] = [380, 1150];
const TRIANGLES: u32 = 3;

/// The height of mown grass and of what grows where no mower gets to, as parts of [`TALL`].
const MOWN: f32 = 0.46;
const WILD: f32 = 1.0;

/// How many triangles of [`square`] to draw from afar and from near by.
pub const fn triangles(near: bool) -> u32 {
    BLADES[near as usize] * TRIANGLES
}

/// One square with its middle at the origin. The first blades are enough from afar. Red is how far
/// up the blade a vertex is, and green how light the blade is.
pub fn square() -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::new(907);
    let mut middle = Vec2::ZERO;
    for i in 0..BLADES[1] {
        // They stand in small groups.
        if i % 3 == 0 {
            middle = Vec2::new(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5)) * SQUARE;
        }
        let near = Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(0.0, 0.07);
        let foot = middle + near;
        let lean = Vec2::from_angle(rng.range(0.0, TAU));
        let tall = TALL * rng.range(0.6, 1.0);
        blade(&mut m, foot, lean, tall, rng.unit());
    }
    m
}

/// A bent blade of three triangles. One sees it from both sides.
fn blade(m: &mut Mesh, foot: Vec2, lean: Vec2, tall: f32, tone: f32) {
    let side = lean.perp();
    let width = 0.0075 + 0.0045 * tone;
    let mut at = |up: f32, wide: f32| {
        let bow = 0.75 * tall * up * up;
        let p = foot + lean * bow + side * (width * wide);
        let look = Surface::new(
            Rgb((up * 255.0) as u8, (tone * 255.0) as u8, 0),
            Material::Grass,
        );
        // Lit like the lawn, so that both have the same colour from afar.
        let n = Vec3::new(lean.x * 0.35, 1.0, lean.y * 0.35);
        let i = m.vertex(Vec3::new(p.x, tall * up, p.y), n, look);
        let v = &mut m.vertices[i as usize];
        v.grow(Grow::Up, tall * up + 0.02);
        v.color[3] = (205.0 + 50.0 * up) as u8;
        i
    };
    let [a, b, c, d, tip] = [
        at(0.0, -1.0),
        at(0.0, 1.0),
        at(0.55, 0.85),
        at(0.55, -0.85),
        at(1.0, 0.0),
    ];
    m.quad(a, b, c, d);
    m.tri(d, c, tip);
}

/// The colour and the height of the grass all over the plot.
pub struct Sward {
    half: Vec2,
    /// RGBA8, row by row along x. Alpha is the height, 0 where nothing grows.
    texels: Vec<u8>,
    /// The heights before anybody dug.
    whole: Vec<u8>,
    changed: Range<usize>,
}

impl Sward {
    /// `half` is half the size of the plot, and each house has its middle on z and half its size.
    pub fn new(half: Vec2, turf: &Turf, garden: &Mesh, houses: &[(f32, Vec2)]) -> Self {
        let (w, h) = SIZE;
        let mut new = Self {
            half,
            texels: Vec::with_capacity(w * h * 4),
            whole: Vec::new(),
            changed: 0..h,
        };
        for i in 0..w * h {
            let p = new.place(i % w, i / w);
            let look = turf.look(p.x, p.y);
            let away = |(middle, size): &(f32, Vec2)| {
                let d = (p - Vec2::Y * *middle).abs() - *size;
                d.max_element()
            };
            let wall = houses.iter().map(away).fold(f32::MAX, f32::min);
            let edge = (half - p.abs()).min_element().min(p.y.abs());
            let wild = 1.0 - ((wall.min(edge) - 0.12) / 0.3).clamp(0.0, 1.0);
            let height = if wall < 0.05 || look.material != Material::Grass {
                0.0
            } else {
                MOWN + (WILD - MOWN) * wild
            };
            let Rgb(r, g, b) = look.color;
            new.texels.extend([r, g, b, (height * 255.0) as u8]);
        }
        new.cover(garden);
        new.whole = new.texels.iter().skip(3).step_by(4).copied().collect();
        new
    }

    /// The middle of a texel on the plot.
    fn place(&self, column: usize, row: usize) -> Vec2 {
        let cell = 2.0 * self.half / Vec2::new(SIZE.0 as f32, SIZE.1 as f32);
        (Vec2::new(column as f32, row as f32) + 0.5) * cell - self.half
    }

    /// Nothing grows through what lies on the lawn, such as a stone of the path.
    fn cover(&mut self, garden: &Mesh) {
        let cell = 2.0 * self.half / Vec2::new(SIZE.0 as f32, SIZE.1 as f32);
        for t in garden.indices.chunks_exact(3) {
            let corners = [0, 1, 2].map(|i| &garden.vertices[t[i] as usize]);
            let plant = [Material::Soft, Material::Leaves, Material::Grass]
                .iter()
                .any(|m| *m as u8 == corners[0].info[0]);
            let p = corners.map(|v| v.position());
            let low = p.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            let level = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero().y > 0.5;
            if plant || low > 0.2 || !level {
                continue;
            }
            let flat = p.map(|p| (Vec2::new(p.x, p.z) + self.half) / cell);
            let lo = flat[0].min(flat[1]).min(flat[2]).floor().max(Vec2::ZERO);
            let hi = flat[0].max(flat[1]).max(flat[2]);
            let hi = hi.min(Vec2::new(SIZE.0 as f32 - 1.0, SIZE.1 as f32 - 1.0));
            for row in lo.y as usize..=hi.y.max(0.0) as usize {
                for column in lo.x as usize..=hi.x.max(0.0) as usize {
                    let at = Vec2::new(column as f32, row as f32) + 0.5;
                    let side = |i: usize| {
                        let (a, b) = (flat[i], flat[(i + 1) % 3]);
                        (b - a).perp_dot(at - a) / (b - a).length().max(1e-4)
                    };
                    let sides = [side(0), side(1), side(2)];
                    // Half a texel more on each side.
                    if sides.iter().all(|s| *s < 0.5) || sides.iter().all(|s| *s > -0.5) {
                        self.texels[(row * SIZE.0 + column) * 4 + 3] = 0;
                    }
                }
            }
        }
    }

    /// Takes the shape of a part of the soil. Where it is lower than the lawn, the grass is gone.
    pub fn soil(&mut self, corners: impl Iterator<Item = Vec3> + Clone) {
        let (w, h) = SIZE;
        let cell = 2.0 * self.half / Vec2::new(w as f32, h as f32);
        let texel = |p: Vec2| {
            let at = ((p + self.half) / cell).max(Vec2::ZERO);
            ((at.x as usize).min(w - 1), (at.y as usize).min(h - 1))
        };
        let flat = |p: Vec3| Vec2::new(p.x, p.z);
        let bounds = corners.clone().map(|p| (flat(p), flat(p)));
        let Some((lo, hi)) = bounds.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else {
            return;
        };
        let mut set = |from: (usize, usize), to: (usize, usize), height: Option<u8>| {
            for row in from.1..=to.1 {
                for i in row * w + from.0..=row * w + to.0 {
                    let new = height.unwrap_or(self.whole[i]);
                    if self.texels[i * 4 + 3] != new {
                        self.texels[i * 4 + 3] = new;
                        let old = &mut self.changed;
                        *old = if old.start == old.end {
                            row..row + 1
                        } else {
                            old.start.min(row)..old.end.max(row + 1)
                        };
                    }
                }
            }
        };
        set(texel(lo), texel(hi), None);
        // Half the way to the next corner of the soil.
        let around = Vec2::splat(0.2);
        for p in corners.filter(|p| (-0.6..-0.03).contains(&p.y)) {
            set(texel(flat(p) - around), texel(flat(p) + around), Some(0));
        }
    }

    /// The rows that changed since the last call, and their texels.
    pub fn changes(&mut self) -> Option<(Range<usize>, &[u8])> {
        let rows = std::mem::take(&mut self.changed);
        let row = SIZE.0 * 4;
        (rows.start < rows.end)
            .then(|| (rows.clone(), &self.texels[rows.start * row..rows.end * row]))
    }
}
