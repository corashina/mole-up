//! Vertex format and the shape builder that gives every model the same
//! chunky, slightly crooked look.
//!
//! Shape functions are `inline(never)`: they run once at load, and copying them
//! into every model makes the download larger and the build much slower.

use crate::palette::Rgb;
use glam::{Affine3A, Mat3, Vec3};

/// What a surface is made of. The shader picks its pattern from this.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Material {
    /// Smooth paint, skin, plastic.
    #[default]
    Paint = 0,
    /// Streaky grain along the vertex's grain axis.
    Wood = 1,
    /// Speckled soil, sand and concrete.
    Grit = 2,
    /// Mottled cloth, fur and grass.
    Soft = 3,
    /// Tight highlight: metal, glass, eyes.
    Shiny = 4,
    /// Ignores light: lamps, lit windows, sonar.
    Glow = 5,
    /// Boards, bricks and tiles are drawn by the shader from the resting
    /// position, so a wall that cracks anywhere still lines up.
    Boards = 6,
    Bricks = 7,
    Tiles = 8,
    /// Wallpaper: stripes with small flowers in a lighter tone.
    Paper = 9,
    Plaster = 10,
    /// Woven cloth: clothes, curtains, sofas, rugs.
    Cloth = 11,
    /// Hair that hangs down along the grain axis.
    Fur = 12,
    /// Trees, hedges and bushes.
    Leaves = 13,
    /// The lawn.
    Grass = 14,
    /// Round field stones in mortar.
    Stone = 15,
}

impl Material {
    pub const ALL: [Self; 16] = [
        Self::Paint,
        Self::Wood,
        Self::Grit,
        Self::Soft,
        Self::Shiny,
        Self::Glow,
        Self::Boards,
        Self::Bricks,
        Self::Tiles,
        Self::Paper,
        Self::Plaster,
        Self::Cloth,
        Self::Fur,
        Self::Leaves,
        Self::Grass,
        Self::Stone,
    ];
}

/// Direction that wood grain runs in.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Grain {
    X = 0,
    #[default]
    Y = 1,
    Z = 2,
}

/// 24 bytes. Bind as: position `f32x3`, normal `i8x4` normalised, colour `u8x4`
/// normalised, info `u8x4` as plain numbers.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 3],
    /// XYZ normal; W is unused.
    pub normal: [i8; 4],
    /// sRGB colour; A is ambient occlusion (255 = open).
    pub color: [u8; 4],
    /// Material, joint index, grain axis, high byte of a piece index.
    pub info: [u8; 4],
}

impl Vertex {
    pub const STRIDE: usize = size_of::<Self>();

    pub fn position(&self) -> Vec3 {
        Vec3::from(self.pos)
    }

    pub fn normal_vec(&self) -> Vec3 {
        Vec3::new(
            self.normal[0] as f32,
            self.normal[1] as f32,
            self.normal[2] as f32,
        ) / 127.0
    }

    /// Moves it to a new place, where `slope` says how a step along each axis changes.
    pub(crate) fn bend(&mut self, to: Vec3, slope: Mat3) {
        if slope.determinant().abs() > 1e-6 {
            self.set_normal(slope.inverse().transpose() * self.normal_vec());
        }
        self.pos = to.to_array();
    }

    fn set_normal(&mut self, n: Vec3) {
        let n = (n.normalize_or(Vec3::Y) * 127.0).round();
        self.normal = [n.x as i8, n.y as i8, n.z as i8, 0];
    }
}

/// Surface settings used by the shape functions.
#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub color: Rgb,
    pub material: Material,
    pub grain: Grain,
    pub joint: u8,
}

impl Surface {
    pub const fn new(color: Rgb, material: Material) -> Self {
        Self {
            color,
            material,
            grain: Grain::Y,
            joint: 0,
        }
    }
    pub const fn paint(color: Rgb) -> Self {
        Self::new(color, Material::Paint)
    }
    pub const fn wood(color: Rgb, grain: Grain) -> Self {
        Self {
            color,
            material: Material::Wood,
            grain,
            joint: 0,
        }
    }
    pub const fn joint(self, joint: u8) -> Self {
        Self { joint, ..self }
    }
    pub const fn color(self, color: Rgb) -> Self {
        Self { color, ..self }
    }
}

/// Triangles with 32-bit indices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// Corner order for [`Mesh::hexa`]: bit 0 is +X, bit 1 is +Y, bit 2 is +Z.
pub type Corners = [Vec3; 8];

/// Axis-aligned corners between two points.
pub fn box_corners(min: Vec3, max: Vec3) -> Corners {
    std::array::from_fn(|i| {
        Vec3::new(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        )
    })
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Bounding box, or `None` when empty.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let first = self.vertices.first()?.position();
        Some(self.vertices.iter().fold((first, first), |(lo, hi), v| {
            (lo.min(v.position()), hi.max(v.position()))
        }))
    }

    /// Adds one vertex and returns its index.
    #[inline(never)]
    pub fn vertex(&mut self, pos: Vec3, normal: Vec3, s: Surface) -> u32 {
        let mut v = Vertex {
            pos: pos.to_array(),
            normal: [0; 4],
            color: [s.color.0, s.color.1, s.color.2, 255],
            info: [s.material as u8, s.joint, s.grain as u8, 0],
        };
        v.set_normal(normal);
        self.vertices.push(v);
        self.vertices.len() as u32 - 1
    }

    /// Appends another mesh.
    #[inline(never)]
    pub fn append(&mut self, other: &Mesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// Appends another mesh moved by `t`.
    #[inline(never)]
    pub fn append_at(&mut self, other: &Mesh, t: Affine3A) {
        let start = self.vertices.len();
        self.append(other);
        self.transform_from(start, t);
    }

    /// Moves every vertex from index `start` onward. Mirroring flips winding.
    #[inline(never)]
    pub fn transform_from(&mut self, start: usize, t: Affine3A) {
        let m = Mat3::from(t.matrix3);
        let normal = m.inverse().transpose();
        for v in &mut self.vertices[start..] {
            v.pos = t.transform_point3(v.position()).to_array();
            v.set_normal(normal * v.normal_vec());
        }
        if m.determinant() < 0.0 {
            for t in self.indices.chunks_exact_mut(3) {
                if t[0] as usize >= start {
                    t.swap(1, 2);
                }
            }
        }
    }

    /// Bends every vertex from `start` onward with an arbitrary smooth function,
    /// fixing normals to match. This is how straight parts become crooked.
    #[inline(never)]
    pub fn bend_from(&mut self, start: usize, f: impl Fn(Vec3) -> Vec3) {
        const E: f32 = 1e-2;
        for v in &mut self.vertices[start..] {
            let p = v.position();
            let j = Mat3::from_cols(
                (f(p + Vec3::X * E) - f(p - Vec3::X * E)) / (2.0 * E),
                (f(p + Vec3::Y * E) - f(p - Vec3::Y * E)) / (2.0 * E),
                (f(p + Vec3::Z * E) - f(p - Vec3::Z * E)) / (2.0 * E),
            );
            v.bend(f(p), j);
        }
    }

    /// Darkens or tints vertices from `start` onward by position.
    pub fn tint_from(&mut self, start: usize, f: impl Fn(Vec3, Rgb) -> Rgb) {
        for v in &mut self.vertices[start..] {
            let c = f(v.position(), Rgb(v.color[0], v.color[1], v.color[2]));
            v.color[..3].copy_from_slice(&[c.0, c.1, c.2]);
        }
    }

    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend([a, b, c]);
    }

    /// A quad, counter-clockwise from the front.
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.indices.extend([a, b, c, a, c, d]);
    }

    /// Flat four-cornered panel, counter-clockwise from the front. Two corners may be the same.
    #[inline(never)]
    pub fn panel(&mut self, p: [Vec3; 4], s: Surface) {
        let n = (p[2] - p[0]).cross(p[3] - p[1]);
        let [a, b, c, d] = p.map(|p| self.vertex(p, n, s));
        self.quad(a, b, c, d);
    }

    /// Box with soft edges and any eight corners (44 triangles). Skewed and
    /// tapered corners give the crooked look; keep `bevel` generous.
    #[inline(never)]
    pub fn hexa(&mut self, corners: Corners, bevel: f32, s: Surface) {
        let mut id = [[0u32; 3]; 8];
        let toward = |i: usize, axis: usize| {
            let d = corners[i ^ (1 << axis)] - corners[i];
            d.normalize_or_zero() * bevel.min(d.length() * 0.45)
        };
        let mut face_n = [[Vec3::ZERO; 2]; 3];
        for (axis, sides) in face_n.iter_mut().enumerate() {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for (side, n) in sides.iter_mut().enumerate() {
                let o = side << axis;
                let c = |a: usize, b: usize| corners[o | (a << u) | (b << v)];
                let out = (c(1, 1) - c(0, 0)).cross(c(0, 1) - c(1, 0));
                *n = if side == 1 { out } else { -out }.normalize_or_zero();
            }
        }
        for i in 0..8 {
            for axis in 0..3 {
                let p = corners[i] + toward(i, (axis + 1) % 3) + toward(i, (axis + 2) % 3);
                id[i][axis] = self.vertex(p, face_n[axis][(i >> axis) & 1], s);
            }
        }
        for axis in 0..3 {
            let (u, v) = (1 << ((axis + 1) % 3), 1 << ((axis + 2) % 3));
            for side in 0..2 {
                let o = side << axis;
                let q = [o, o | u, o | u | v, o | v].map(|i| id[i][axis]);
                if side == 1 {
                    self.quad(q[0], q[1], q[2], q[3]);
                } else {
                    self.quad(q[3], q[2], q[1], q[0]);
                }
            }
            // Edges running along `axis`, joining the two faces beside them.
            let (fa, fb) = ((axis + 1) % 3, (axis + 2) % 3);
            for k in 0..4 {
                let i = ((k & 1) << fa) | ((k >> 1) << fb);
                let j = i | (1 << axis);
                let q = [id[i][fa], id[j][fa], id[j][fb], id[i][fb]];
                if (k & 1) ^ (k >> 1) == 0 {
                    self.quad(q[3], q[2], q[1], q[0]);
                } else {
                    self.quad(q[0], q[1], q[2], q[3]);
                }
            }
        }
        for (i, c) in id.iter().enumerate() {
            if i.count_ones() % 2 == 1 {
                self.tri(c[0], c[1], c[2]);
            } else {
                self.tri(c[0], c[2], c[1]);
            }
        }
    }

    /// Axis-aligned soft box from its centre and full size.
    #[inline(never)]
    pub fn block(&mut self, center: Vec3, size: Vec3, bevel: f32, s: Surface) {
        self.hexa(
            box_corners(center - size * 0.5, center + size * 0.5),
            bevel,
            s,
        );
    }

    /// Soft box between two points, for beams, handles and planks. `size` is
    /// width by depth; `taper` scales the far end.
    #[inline(never)]
    pub fn beam(&mut self, a: Vec3, b: Vec3, size: (f32, f32), taper: f32, bevel: f32, s: Surface) {
        let (x, _, z) = frame(b - a);
        let c = std::array::from_fn(|i| {
            let (o, k) = if i & 2 == 0 { (a, 1.0) } else { (b, taper) };
            let sx = if i & 1 == 0 { -0.5 } else { 0.5 };
            let sz = if i & 4 == 0 { -0.5 } else { 0.5 };
            o + x * (sx * size.0 * k) + z * (sz * size.1 * k)
        });
        self.hexa(c, bevel, s);
    }

    /// Stretched ball, optionally turned by `rot`.
    #[inline(never)]
    pub fn ball(&mut self, center: Vec3, radii: Vec3, rot: glam::Quat, detail: u32, s: Surface) {
        let (rings, segs) = (detail.max(3), detail.max(3) * 2);
        let base = self.vertices.len() as u32;
        for r in 0..=rings {
            let (sp, cp) = (std::f32::consts::PI * r as f32 / rings as f32).sin_cos();
            for q in 0..=segs {
                let (st, ct) = (std::f32::consts::TAU * q as f32 / segs as f32).sin_cos();
                let n = Vec3::new(sp * ct, cp, sp * st);
                self.vertex(
                    center + rot * (n * radii),
                    rot * (n / radii.max(Vec3::splat(1e-4))),
                    s,
                );
            }
        }
        self.grid(base, rings, segs, false);
    }

    /// Spins a profile of `(radius, height)` points, listed bottom to top,
    /// around the Y axis at `origin`. Used for pots, bodies, hats, pipes.
    #[inline(never)]
    pub fn lathe(&mut self, origin: Vec3, profile: &[(f32, f32)], segs: u32, s: Surface) {
        let base = self.vertices.len() as u32;
        let last = profile.len() - 1;
        for i in 0..=last {
            let (a, b) = (profile[i.saturating_sub(1)], profile[(i + 1).min(last)]);
            let (dr, dy) = (b.0 - a.0, b.1 - a.1);
            for q in 0..=segs {
                let (st, ct) = (std::f32::consts::TAU * q as f32 / segs as f32).sin_cos();
                let p = Vec3::new(profile[i].0 * ct, profile[i].1, profile[i].0 * st);
                self.vertex(origin + p, Vec3::new(dy * ct, -dr, dy * st), s);
            }
        }
        self.grid(base, last as u32, segs, true);
    }

    /// Round tube through `(point, radius)` stops with rounded ends. Used for
    /// limbs, pipes, roots, cables and tails.
    #[inline(never)]
    pub fn tube(&mut self, path: &[(Vec3, f32)], segs: u32, s: Surface) {
        if path.len() < 2 {
            return;
        }
        let last = path.len() - 1;
        let dir = |i: usize| {
            (path[(i + 1).min(last)].0 - path[i.saturating_sub(1)].0).normalize_or(Vec3::Y)
        };
        let base = self.vertices.len() as u32;
        let (mut x, _, _) = frame(dir(0));
        let mut rings = 0;
        let mut ring = |m: &mut Mesh, c: Vec3, r: f32, d: Vec3, tilt: f32, x: Vec3| {
            let z = x.cross(d);
            for q in 0..=segs {
                let (st, ct) = (std::f32::consts::TAU * q as f32 / segs as f32).sin_cos();
                let out = x * ct + z * st;
                m.vertex(c + out * r, out * tilt.cos() + d * tilt.sin(), s);
            }
            rings += 1;
        };
        const CAP: [f32; 3] = [std::f32::consts::FRAC_PI_2, 1.0, 0.5];
        for (i, &(p, r)) in path.iter().enumerate() {
            let d = dir(i);
            x = (x - d * x.dot(d)).normalize_or(frame(d).0);
            if i == 0 {
                for t in CAP {
                    ring(self, p - d * (r * t.sin()), r * t.cos(), d, -t, x);
                }
            }
            ring(self, p, r, d, 0.0, x);
            if i == last {
                for t in CAP.iter().rev() {
                    ring(self, p + d * (r * t.sin()), r * t.cos(), d, *t, x);
                }
            }
        }
        self.grid(base, rings - 1, segs, true);
    }

    /// Joins rows of `segs + 1` vertices. `up` says rows run bottom to top.
    fn grid(&mut self, base: u32, rows: u32, segs: u32, up: bool) {
        let w = segs + 1;
        for r in 0..rows {
            for q in 0..segs {
                let (a, b) = (base + r * w + q, base + (r + 1) * w + q);
                let q = if up {
                    [a, b, b + 1, a + 1]
                } else {
                    [a, a + 1, b + 1, b]
                };
                for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                    let p = t.map(|i| self.vertices[i as usize].position());
                    // Poles collapse to a point; skip the empty triangles.
                    if (p[1] - p[0]).cross(p[2] - p[0]).length_squared() > 1e-16 {
                        self.tri(t[0], t[1], t[2]);
                    }
                }
            }
        }
    }
}

/// Right-handed axes whose Y points along `d`.
#[inline(never)]
pub fn frame(d: Vec3) -> (Vec3, Vec3, Vec3) {
    let y = d.normalize_or(Vec3::Y);
    let hint = if y.x.abs() < 0.9 { Vec3::X } else { Vec3::Z };
    let x = (hint - y * hint.dot(y)).normalize();
    (x, y, x.cross(y))
}

/// Small repeatable random numbers, so every build makes the same models.
#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }
    /// 0 to 1.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
    /// -`k` to `k` on each axis.
    pub fn jitter(&mut self, k: f32) -> Vec3 {
        Vec3::new(self.range(-k, k), self.range(-k, k), self.range(-k, k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    /// Signed volume is positive only if faces point outwards.
    fn volume(m: &Mesh) -> f32 {
        let p = |i: u32| m.vertices[i as usize].position();
        m.indices
            .chunks_exact(3)
            .map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0)
            .sum()
    }

    /// Triangle winding agrees with the stored vertex normals.
    fn facing(m: &Mesh) -> bool {
        m.indices.chunks_exact(3).all(|t| {
            let v = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
            let [a, b, c] = v.map(|v| v.position());
            let n = v.iter().map(Vertex::normal_vec).sum::<Vec3>();
            (b - a).cross(c - a).dot(n) > -1e-6
        })
    }

    #[test]
    fn shapes_face_outwards() {
        let s = Surface::paint(Rgb::hex(0xffffff));
        type Build = fn(&mut Mesh, Surface);
        let shapes: [(&str, Build, f32); 5] = [
            (
                "block",
                |m, s| m.block(Vec3::ZERO, Vec3::splat(2.0), 0.1, s),
                8.0,
            ),
            (
                "beam",
                |m, s| {
                    m.beam(
                        Vec3::ZERO,
                        Vec3::new(0.0, 3.0, 1.0),
                        (1.0, 1.0),
                        1.0,
                        0.05,
                        s,
                    )
                },
                3.16,
            ),
            (
                "ball",
                |m, s| m.ball(Vec3::ZERO, Vec3::ONE, Quat::IDENTITY, 12, s),
                4.19,
            ),
            (
                "lathe",
                |m, s| {
                    m.lathe(
                        Vec3::ZERO,
                        &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
                        24,
                        s,
                    )
                },
                3.15,
            ),
            (
                "tube",
                |m, s| m.tube(&[(Vec3::ZERO, 0.5), (Vec3::X * 4.0, 0.5)], 24, s),
                3.67,
            ),
        ];
        for (name, build, expect) in shapes {
            let mut m = Mesh::new();
            build(&mut m, s);
            let v = volume(&m);
            assert!(
                (v - expect).abs() < expect * 0.06,
                "{name}: {v} vs {expect}"
            );
            assert!(facing(&m), "{name} has inverted faces");
            let mirror = Affine3A::from_scale(Vec3::new(-1.0, 1.0, 1.0));
            m.transform_from(0, mirror);
            assert!(volume(&m) > 0.0 && facing(&m), "{name} mirrored");
        }
    }
}
