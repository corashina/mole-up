//! Cheap chunky shapes. They cost fewer triangles than the ones for close-ups in `mole_art`,
//! because a level holds dozens of them.

use glam::{Affine3A, EulerRot, Quat, Vec3};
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

    /// A profile of radius and height, turned around the upright axis at `at`.
    pub fn turned(mut self, at: Vec3, profile: &[(f32, f32)], sides: u32, s: Surface) -> Self {
        self.0.lathe(at, profile, sides, s);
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
        }
        let box_of = volume(Shape::new().slab(v(1.0, 2.0, 3.0), v(1.0, 0.5, 2.0), s));
        assert!(near(box_of, 1.0), "{box_of}");
    }
}
