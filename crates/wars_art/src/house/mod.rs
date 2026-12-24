//! What the houses are drawn with: small solid shapes, and the bend that makes a building crooked.

use crate::mesh::Mesh;
use glam::Vec3;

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
        let h = p.y.max(0.0);
        // Ease in, so foundations sit flat on the lawn.
        let up = h * h / (h + 0.4);
        let ease = |a: f32, b: f32| {
            let t = ((p.y - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let (s, c) = (self.twist * up).sin_cos();
        let k = 1.0 + self.flare * up;
        let (x, z) = (k * (p.x * c + p.z * s), k * (p.z * c - p.x * s));
        let (hx, hz) = self.half;
        let t = if self.sag_along_x { p.x / hx } else { p.z / hz };
        let dip = self.sag * ease(self.sag_from, self.sag_to) * (1.0 - t * t);
        // Floors and sills tilt with the lean instead of staying level.
        let tilt = (self.lean.0 * p.x + self.lean.1 * p.z) * ease(0.0, 2.0);
        Vec3::new(
            x + self.lean.0 * up + 0.02 * (p.y * 1.7).sin(),
            p.y - dip - tilt,
            z + self.lean.1 * up,
        )
    }

    pub fn bend(&self, m: &mut Mesh) {
        m.bend_from(0, |p| self.apply(p));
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
