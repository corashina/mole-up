//! Cheap chunky shapes. They cost fewer triangles than the ones for close-ups in `mole_art`,
//! because a level holds dozens of them.

use glam::{Affine3A, EulerRot, Quat, Vec2, Vec3};
use mole_art::house::kit::slab;
use mole_art::mesh::{Grain, Material, Mesh, Surface, frame};
use mole_art::palette::Rgb;

pub const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn paint(c: Rgb) -> Surface {
    Surface::paint(c)
}
pub fn wood(c: Rgb) -> Surface {
    Surface::wood(c, Grain::X)
}
/// Wood with upright grain.
pub fn pole(c: Rgb) -> Surface {
    Surface::wood(c, Grain::Y)
}
pub fn cloth(c: Rgb) -> Surface {
    Surface::new(c, Material::Cloth)
}
pub fn leaves(c: Rgb) -> Surface {
    Surface::new(c, Material::Leaves)
}
pub fn grit(c: Rgb) -> Surface {
    Surface::new(c, Material::Grit)
}
pub fn shiny(c: Rgb) -> Surface {
    Surface::new(c, Material::Shiny)
}
pub fn glow(c: Rgb) -> Surface {
    Surface::new(c, Material::Glow)
}

/// Builds one thing out of simple parts.
#[derive(Clone, Debug, Default)]
pub struct Shape(pub Mesh);

impl Shape {
    pub fn new() -> Self {
        Self::default()
    }

    /// Box with a soft upper rim and no underside, standing on `foot` (18 triangles). `taper`
    /// scales the top.
    #[inline(never)]
    pub fn tub(mut self, foot: Vec3, size: Vec3, taper: f32, s: Surface) -> Self {
        let m = &mut self.0;
        let b = (size.min_element() * 0.22).min(0.05);
        let ring = |y: f32, k: f32, inset: f32| {
            let (x, z) = (size.x * 0.5 * k - inset, size.z * 0.5 * k - inset);
            [v(-x, y, z), v(x, y, z), v(x, y, -z), v(-x, y, -z)].map(|p| foot + p)
        };
        let low = ring(0.0, 1.0, 0.0);
        let rim = ring(size.y - b, taper, 0.0);
        let top = ring(size.y, taper, b);
        for i in 0..4 {
            let j = (i + 1) % 4;
            m.panel([low[i], low[j], rim[j], rim[i]], s);
            m.panel([rim[i], rim[j], top[j], top[i]], s);
        }
        m.panel(top, s);
        self
    }

    pub fn on(self, foot: Vec3, size: Vec3, s: Surface) -> Self {
        self.tub(foot, size, 1.0, s)
    }

    /// Box with round edges and no underside, standing on `foot` (30 triangles). `r` is the radius
    /// of the edges.
    #[inline(never)]
    pub fn soft(mut self, foot: Vec3, size: Vec3, r: f32, s: Surface) -> Self {
        let r = r.min(size.min_element() * 0.49);
        let (x, z) = (size.x * 0.5, size.z * 0.5);
        // Counter-clockwise from above, two points for each upright edge.
        let ring = [
            (-x + r, z, Vec3::Z),
            (x - r, z, Vec3::Z),
            (x, z - r, Vec3::X),
            (x, -z + r, Vec3::X),
            (x - r, -z, Vec3::NEG_Z),
            (-x + r, -z, Vec3::NEG_Z),
            (-x, -z + r, Vec3::NEG_X),
            (-x, z - r, Vec3::NEG_X),
        ];
        let m = &mut self.0;
        let low = ring.map(|(x, z, n)| m.vertex(foot + v(x, 0.0, z), n, s));
        let high = ring.map(|(x, z, n)| m.vertex(foot + v(x, size.y - r, z), n, s));
        let (x, z) = (x - r, z - r);
        let top = [(-x, z), (x, z), (x, -z), (-x, -z)]
            .map(|(x, z)| m.vertex(foot + v(x, size.y, z), Vec3::Y, s));
        for i in 0..8 {
            let j = (i + 1) % 8;
            m.quad(low[i], low[j], high[j], high[i]);
        }
        for i in 0..4 {
            let j = (i + 1) % 4;
            let (a, b, c) = (high[2 * i], high[2 * i + 1], high[2 * j]);
            m.quad(a, b, top[j], top[i]);
            m.tri(b, c, top[j]);
        }
        m.quad(top[0], top[1], top[2], top[3]);
        self
    }

    /// Stuffed cushion around its middle: flat like a box, round like a ball (84 triangles).
    #[inline(never)]
    pub fn cushion(mut self, middle: Vec3, half: Vec3, s: Surface) -> Self {
        const SIDES: u32 = 10;
        const RINGS: u32 = 5;
        let square = |a: f32, k: f32| a.signum() * a.abs().powf(k);
        let m = &mut self.0;
        let at = |m: &mut Mesh, ring: u32, side: u32| {
            let up = std::f32::consts::PI * (0.5 - ring as f32 / RINGS as f32);
            let turn = std::f32::consts::TAU * (side % SIDES) as f32 / SIDES as f32;
            let (sy, cy) = up.sin_cos();
            let (sx, cx) = turn.sin_cos();
            let p = v(
                cy.max(0.0).powf(0.7) * square(cx, 0.45),
                square(sy, 1.0),
                cy.max(0.0).powf(0.7) * square(sx, 0.45),
            );
            let n = v(cy * square(cx, 1.4), sy * 1.2, cy * square(sx, 1.4)) / half;
            m.vertex(middle + p * half, n, s)
        };
        let rows: Vec<Vec<u32>> = (0..=RINGS)
            .map(|r| (0..SIDES).map(|q| at(m, r, q)).collect())
            .collect();
        for r in 0..RINGS as usize {
            for q in 0..SIDES as usize {
                let t = (q + 1) % SIDES as usize;
                if r > 0 {
                    m.tri(rows[r][q], rows[r][t], rows[r + 1][q]);
                }
                if r + 1 < RINGS as usize {
                    m.tri(rows[r][t], rows[r + 1][t], rows[r + 1][q]);
                }
            }
        }
        self
    }

    /// Smooth round bar between two points, without ends (`2 * sides` triangles).
    pub fn rod(self, a: Vec3, b: Vec3, r: (f32, f32), sides: u32, s: Surface) -> Self {
        self.pipe(&[(a, r.0), (b, r.1)], sides, s)
    }

    /// Smooth bent bar through points with a radius each, without ends.
    #[inline(never)]
    pub fn pipe(mut self, path: &[(Vec3, f32)], sides: u32, s: Surface) -> Self {
        let last = path.len() - 1;
        let m = &mut self.0;
        let mut before = (path[1].0 - path[0].0).normalize_or(Vec3::Y);
        let mut across = frame(before).0;
        let rings: Vec<Vec<u32>> = (0..=last)
            .map(|i| {
                let along = path[(i + 1).min(last)].0 - path[i.saturating_sub(1)].0;
                let along = along.normalize_or(before);
                // Turns with the bend, so that the bar never twists.
                across = Quat::from_rotation_arc(before, along) * across;
                before = along;
                let side = across.cross(along);
                let (at, r) = path[i];
                let turn = |q: u32| (std::f32::consts::TAU * q as f32 / sides as f32).sin_cos();
                (0..sides)
                    .map(|q| across * turn(q).1 + side * turn(q).0)
                    .map(|n| m.vertex(at + n * r, n, s))
                    .collect()
            })
            .collect();
        for pair in rings.windows(2) {
            for i in 0..sides as usize {
                let j = (i + 1) % sides as usize;
                m.quad(pair[0][j], pair[0][i], pair[1][i], pair[1][j]);
            }
        }
        self
    }

    /// Cloth: a smooth surface of `nu` by `nv` cells, seen from the side that `u` cross `v` points
    /// to. `at` takes both from 0 to 1, and `look` takes the numbers of a cell.
    #[inline(never)]
    pub fn drape(
        mut self,
        (nu, nv): (u32, u32),
        at: impl Fn(f32, f32) -> Vec3,
        look: impl Fn(u32, u32) -> Surface,
    ) -> Self {
        const E: f32 = 0.01;
        let point = |i: u32, j: u32| {
            let (a, b) = (i as f32 / nu as f32, j as f32 / nv as f32);
            let (a0, a1) = ((a - E).max(0.0), (a + E).min(1.0));
            let (b0, b1) = ((b - E).max(0.0), (b + E).min(1.0));
            let n = (at(a1, b) - at(a0, b)).cross(at(a, b1) - at(a, b0));
            (at(a, b), n.normalize_or(Vec3::Y))
        };
        for i in 0..nu {
            for j in 0..nv {
                let s = look(i, j);
                let q = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| {
                    let (p, n) = point(i, j);
                    self.0.vertex(p, n, s)
                });
                self.0.quad(q[0], q[1], q[2], q[3]);
            }
        }
        self
    }

    /// Panel that stands out from an upright face, for doors and drawers (10 triangles).
    #[inline(never)]
    pub fn raised(mut self, middle: Vec3, w: f32, h: f32, out: f32, s: Surface) -> Self {
        let ring = |inset: f32, z: f32| {
            let (x, y) = (w * 0.5 - inset, h * 0.5 - inset);
            [v(-x, -y, z), v(x, -y, z), v(x, y, z), v(-x, y, z)].map(|p| p + middle)
        };
        let (low, high) = (ring(0.0, 0.0), ring(out, out));
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.0.panel([low[i], low[j], high[j], high[i]], s);
        }
        self.0.panel(high, s);
        self
    }

    /// Picture frame around an opening of `w` by `h` that faces +Z (24 triangles).
    #[inline(never)]
    pub fn border(mut self, middle: Vec3, (w, h): (f32, f32), band: f32, s: Surface) -> Self {
        let ring = |out: f32, z: f32| {
            let (x, y) = (w * 0.5 + out, h * 0.5 + out);
            [v(-x, -y, z), v(x, -y, z), v(x, y, z), v(-x, y, z)].map(|p| p + middle)
        };
        let rings = [
            ring(band, 0.0),
            ring(band * 0.8, band * 0.55),
            ring(band * 0.3, band * 0.45),
            ring(0.0, 0.0),
        ];
        for pair in rings.windows(2) {
            for i in 0..4 {
                let j = (i + 1) % 4;
                self.0
                    .panel([pair[0][i], pair[0][j], pair[1][j], pair[1][i]], s);
            }
        }
        self
    }

    /// Flat round plate that looks up.
    pub fn disc(self, at: Vec3, r: f32, sides: u32, s: Surface) -> Self {
        self.turned(at, &[(r, 0.0), (0.0, 0.001)], sides, s)
    }

    /// Hands the shape to a function that adds more to it.
    pub fn then(self, f: impl FnOnce(Self) -> Self) -> Self {
        f(self)
    }

    /// Closed box with sharp edges around its middle (12 triangles).
    #[inline(never)]
    pub fn slab(mut self, middle: Vec3, size: Vec3, s: Surface) -> Self {
        let h = size * 0.5;
        let side = |z: f32| {
            [
                v(-h.x, -h.y, z),
                v(h.x, -h.y, z),
                v(h.x, h.y, z),
                v(-h.x, h.y, z),
            ]
            .map(|p| p + middle)
        };
        slab(&mut self.0, side(h.z), side(-h.z), s, s, s);
        self
    }

    /// Four-sided stick between two points (12 triangles, or 8 for a thin one, whose ends nobody
    /// sees). `end` scales the far end.
    #[inline(never)]
    pub fn stick(mut self, a: Vec3, b: Vec3, w: f32, end: f32, s: Surface) -> Self {
        let (x, _, z) = frame(b - a);
        let at = |p: Vec3, w: f32| [x + z, x - z, -x - z, z - x].map(|d| p + d * (w * 0.5));
        let (low, top) = (at(a, w), at(b, w * end));
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.0.panel([low[i], low[j], top[j], top[i]], s);
        }
        if w > 0.07 {
            self.0.panel(top, s);
            self.0.panel([low[3], low[2], low[1], low[0]], s);
        }
        self
    }

    /// Four legs, `x` and `z` from the middle, without ends (32 triangles).
    #[inline(never)]
    pub fn legs(mut self, x: f32, z: f32, top: f32, w: f32, s: Surface) -> Self {
        let w = w * 0.5;
        for (i, k) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let ring = |y: f32, k1: f32| {
                [(-w, w), (w, w), (w, -w), (-w, -w)]
                    .map(|(a, b)| v(i * x * k1 + a, y, k * z * k1 + b))
            };
            let (low, high) = (ring(0.0, 1.08), ring(top, 1.0));
            for a in 0..4 {
                let b = (a + 1) % 4;
                self.0.panel([low[a], low[b], high[b], high[a]], s);
            }
        }
        self
    }

    /// Box with sharp edges and only the sides that show on a shelf: front, top and both ends
    /// (8 triangles).
    #[inline(never)]
    pub fn brick(mut self, foot: Vec3, size: Vec3, s: Surface) -> Self {
        let (x, y, z) = (size.x * 0.5, size.y, size.z * 0.5);
        for q in [
            [v(-x, 0.0, z), v(x, 0.0, z), v(x, y, z), v(-x, y, z)],
            [v(-x, y, z), v(x, y, z), v(x, y, -z), v(-x, y, -z)],
            [v(x, 0.0, z), v(x, 0.0, -z), v(x, y, -z), v(x, y, z)],
            [v(-x, 0.0, -z), v(-x, 0.0, z), v(-x, y, z), v(-x, y, -z)],
        ] {
            self.0.panel(q.map(|p| p + foot), s);
        }
        self
    }

    /// A profile of radius and height, turned around the upright axis at `at`. Where the profile
    /// folds back, as on the rim of a plate, the edge is sharp.
    #[inline(never)]
    pub fn turned(mut self, at: Vec3, profile: &[(f32, f32)], sides: u32, s: Surface) -> Self {
        let way = |i: usize| {
            let (a, b) = (profile[i], profile[i + 1]);
            Vec2::new(b.0 - a.0, b.1 - a.1).normalize_or_zero()
        };
        let mut from = 0;
        for i in 1..profile.len() - 1 {
            if way(i - 1).dot(way(i)) < -0.2 {
                self.0.lathe(at, &profile[from..=i], sides, s);
                from = i;
            }
        }
        self.0.lathe(at, &profile[from..], sides, s);
        self
    }

    /// Upright drum.
    pub fn drum(self, at: Vec3, r: f32, h: f32, sides: u32, s: Surface) -> Self {
        let b = (r.min(h) * 0.2).min(0.05);
        self.turned(at, &[(r, 0.0), (r, h - b), (r - b, h), (0.0, h)], sides, s)
    }

    pub fn ball(self, at: Vec3, r: f32, s: Surface) -> Self {
        self.blob(at, Vec3::splat(r), s)
    }

    pub fn blob(mut self, at: Vec3, r: Vec3, s: Surface) -> Self {
        let detail = if r.max_element() > 0.3 { 5 } else { 3 };
        self.0.ball(at, r, Quat::IDENTITY, detail, s);
        self
    }

    /// Flat shape seen from both sides, counter-clockwise from the front.
    pub fn sheet(mut self, p: [Vec3; 4], s: Surface) -> Self {
        self.0.panel(p, s);
        self.0.panel([p[3], p[2], p[1], p[0]], s);
        self
    }

    /// Panel seen from the front only.
    pub fn panel(mut self, p: [Vec3; 4], s: Surface) -> Self {
        self.0.panel(p, s);
        self
    }

    /// Upright panel facing +Z.
    pub fn face(self, middle: Vec3, w: f32, h: f32, s: Surface) -> Self {
        let (w, h) = (w * 0.5, h * 0.5);
        self.panel(
            [v(-w, -h, 0.0), v(w, -h, 0.0), v(w, h, 0.0), v(-w, h, 0.0)].map(|p| p + middle),
            s,
        )
    }

    pub fn with(mut self, other: &Mesh, at: Vec3, yaw: f32) -> Self {
        self.0.append_at(
            other,
            Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), at),
        );
        self
    }

    /// Turns everything so far: around X, then Y, then Z.
    pub fn tilt(mut self, x: f32, y: f32, z: f32) -> Self {
        self.0.transform_from(
            0,
            Affine3A::from_quat(Quat::from_euler(EulerRot::ZYX, z, y, x)),
        );
        self
    }

    pub fn shift(mut self, by: Vec3) -> Self {
        self.0.transform_from(0, Affine3A::from_translation(by));
        self
    }

    pub fn scale(mut self, k: f32) -> Self {
        self.0
            .transform_from(0, Affine3A::from_scale(Vec3::splat(k)));
        self
    }

    pub fn bend(mut self, f: impl Fn(Vec3) -> Vec3) -> Self {
        self.0.bend_from(0, f);
        self
    }

    pub fn done(self) -> Mesh {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_shapes_face_outward() {
        let s = wood(Rgb::hex(0x808080));
        let volume = |shape: Shape| -> f32 {
            let m = shape.done();
            let at = |i: u32| m.vertices[i as usize].position();
            let one = |t: &[u32]| at(t[0]).dot(at(t[1]).cross(at(t[2]))) / 6.0;
            m.indices.chunks(3).map(one).sum()
        };
        let near = |a: f32, b: f32| (a - b).abs() < 0.02 * b;
        for i in 0..26 {
            let d = |k: i32| ((i + 1) / 3i32.pow(k as u32) % 3 - 1) as f32;
            let to = v(d(0), d(1), d(2)) + v(0.1, 0.0, 0.0);
            let got = volume(Shape::new().stick(Vec3::ZERO, to, 0.2, 1.0, s));
            assert!(near(got, 0.04 * to.length()), "stick to {to}: {got}");
            let ends = |shape: Shape| shape.done().indices.len();
            assert_eq!(ends(Shape::new().rod(Vec3::ZERO, to, (0.1, 0.1), 6, s)), 36);
        }
        let box_of = volume(Shape::new().slab(v(1.0, 2.0, 3.0), v(1.0, 0.5, 2.0), s));
        assert!(near(box_of, 1.0), "{box_of}");
        let cushion = volume(Shape::new().cushion(v(0.0, 2.0, 1.0), Vec3::splat(0.5), s));
        assert!((0.5..1.0).contains(&cushion), "{cushion}");
        let square = Shape::new().drape((2, 3), |a, b| v(a, 0.0, -b), |_, _| s);
        let normal = square.0.vertices[5].normal_vec();
        assert!(normal.y > 0.99, "cloth looks to {normal}");
        // The open underside lies at zero height, so it adds nothing.
        let soft = volume(Shape::new().soft(Vec3::ZERO, v(1.0, 1.0, 1.0), 0.05, s));
        assert!((0.96..1.0).contains(&soft), "{soft}");
    }
}
