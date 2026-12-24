//! What the houses are drawn with: small solid shapes, and the bend that makes a building crooked.

use crate::mesh::Mesh;
use glam::{Mat3, Vec3};

pub mod kit;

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
        Vec3::new(
            x + lean.0 * up + self.sway,
            p.y - dip - tilt,
            z + lean.1 * up,
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::mesh::{Mesh, Vertex};

    /// Finite, not empty, and every triangle faces the way its normals say.
    pub(crate) fn sound(name: &str, m: &Mesh) {
        assert!(m.triangle_count() > 0, "{name} is empty");
        assert!(
            m.vertices.iter().all(|v| v.position().is_finite()),
            "{name} has broken positions"
        );
        let bad = m.indices.chunks_exact(3).filter(|t| {
            let v = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
            let [a, b, c] = v.map(|v| v.position());
            let face = (b - a).cross(c - a);
            // Slivers at the poles of a ball have no direction of their own.
            face.length() > 1e-4 && face.dot(v.iter().map(Vertex::normal_vec).sum()) < 0.0
        });
        assert_eq!(bad.count(), 0, "{name} has inverted faces");
    }
}
