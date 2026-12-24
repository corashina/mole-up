//! What a limp body runs into.

use rapier3d::dynamics::RigidBodyHandle;
use rapier3d::math::{Pose, Vector};

/// A box, whose upright edges can be round.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Obstacle {
    pub pose: Pose,
    pub half: Vector,
    /// Radius of the upright edges.
    pub edge: f32,
    /// How it moves, for falling rubble.
    pub velocity: Vector,
    /// Something light that the body pushes away.
    pub gives: Option<RigidBodyHandle>,
}

/// A push that a body gives to something light.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shove {
    pub body: RigidBodyHandle,
    pub at: Vector,
    /// In newton-seconds.
    pub push: Vector,
}

impl Obstacle {
    /// How far a point is outside, and the way out. The distance is negative inside. The box has
    /// moved on by `seconds`.
    pub fn nearest(&self, point: Vector, seconds: f32) -> (f32, Vector) {
        let middle = self.pose.translation + self.velocity * seconds;
        let at = self.pose.rotation.inverse() * (point - middle);
        let (far, out) = if self.edge > 0.0 {
            self.nearest_round(at)
        } else {
            self.nearest_sharp(at)
        };
        (far, self.pose.rotation * out)
    }

    fn nearest_sharp(&self, at: Vector) -> (f32, Vector) {
        let beside = at - at.clamp(-self.half, self.half);
        let far = beside.length();
        if far > 1e-6 {
            return (far, beside / far);
        }
        let deep = self.half - at.abs();
        if deep.x < deep.y && deep.x < deep.z {
            (-deep.x, Vector::X.copysign(at))
        } else if deep.y < deep.z {
            (-deep.y, Vector::Y.copysign(at).with_x(0.0).with_z(0.0))
        } else {
            (-deep.z, Vector::Z.copysign(at).with_x(0.0).with_y(0.0))
        }
    }

    fn nearest_round(&self, at: Vector) -> (f32, Vector) {
        let round = Vector::new(self.edge, 0.0, self.edge);
        let core = (self.half - round).max(Vector::ZERO);
        let flat = at.with_y(0.0);
        let beside = flat - flat.clamp(-core, core);
        let away = beside.length();
        let (side, out) = if away > 1e-6 {
            (away - self.edge, beside / away)
        } else {
            let deep = core - at.abs();
            let out = if deep.x < deep.z {
                Vector::new(1.0f32.copysign(at.x), 0.0, 0.0)
            } else {
                Vector::new(0.0, 0.0, 1.0f32.copysign(at.z))
            };
            (-self.edge - deep.x.min(deep.z), out)
        };
        let high = at.y.abs() - self.half.y;
        let up = Vector::new(0.0, 1.0f32.copysign(at.y), 0.0);
        if side > 0.0 && high > 0.0 {
            let way = out * side + up * high;
            let far = way.length();
            (far, way / far)
        } else if side > high {
            (side, out)
        } else {
            (high, up)
        }
    }
}

#[cfg(test)]
mod tests {
    use rapier3d::math::Rotation;

    use super::*;

    fn block(edge: f32) -> Obstacle {
        Obstacle {
            pose: Pose::from_parts(Vector::new(1.0, 0.5, 0.0), Rotation::from_rotation_y(0.4)),
            half: Vector::new(0.6, 0.5, 0.3),
            edge,
            velocity: Vector::ZERO,
            gives: None,
        }
    }

    #[test]
    fn the_way_out_leads_to_the_surface() {
        for edge in [0.0, 0.2] {
            let block = block(edge);
            for i in 0..400 {
                let share = |step: usize| (i * step % 97) as f32 / 96.0 * 2.0 - 1.0;
                let at = Vector::new(1.0 + share(31), 0.5 + share(17), share(53) * 0.8);
                let (far, out) = block.nearest(at, 0.0);
                assert!((out.length() - 1.0).abs() < 1e-4, "{at}: {out}");
                let (left, _) = block.nearest(at - out * far, 0.0);
                assert!(left.abs() < 1e-3, "{at}: {far} m along {out} leaves {left}");
            }
        }
    }

    #[test]
    fn a_falling_block_is_further_on_later() {
        let falling = Obstacle {
            velocity: -Vector::Y * 4.0,
            ..block(0.0)
        };
        let above = falling.pose.translation + Vector::Y;
        assert!((falling.nearest(above, 0.0).0 - 0.5).abs() < 1e-5);
        assert!((falling.nearest(above, 0.1).0 - 0.9).abs() < 1e-5);
    }
}
