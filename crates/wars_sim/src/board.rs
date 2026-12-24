//! Things that stand in the gardens in the way of what flies: shields, machines and cars.

use rapier3d::math::{Rotation, Vector};
use wars_core::Owner;

/// An upright box in the way of everything that the other side sends. Things of its own side fly
/// past it, so that nobody has to choose between a shield and a clear shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    /// Comes back in [`crate::Event::Stopped`].
    pub id: u32,
    pub owner: Owner,
    /// The middle of the box.
    pub at: Vector,
    /// Turn to the right, in radians. At 0 the front looks along -Z.
    pub yaw: f32,
    /// Half the width, height and thickness.
    pub half: Vector,
}

impl Board {
    /// Share of a short way that a ball flies until it touches the board, and the direction out of
    /// the board there. `None` for a ball that misses, or that touches it already and leaves.
    pub(crate) fn meet(&self, from: Vector, way: Vector, radius: f32) -> Option<(f32, Vector)> {
        let turn = Rotation::from_rotation_y(self.yaw);
        let (from, way) = (turn * (from - self.at), turn * way);
        let half = self.half + Vector::splat(radius);
        let (mut enter, mut leave) = (f32::NEG_INFINITY, f32::INFINITY);
        let mut out = Vector::Z;
        for (axis, side) in Vector::AXES.into_iter().enumerate() {
            let (from, way, half) = (from[axis], way[axis], half[axis]);
            if way.abs() < 1e-9 {
                if from.abs() > half {
                    return None;
                }
                continue;
            }
            let near = (-half * way.signum() - from) / way;
            if near > enter {
                enter = near;
                out = -side * way.signum();
            }
            leave = leave.min((half * way.signum() - from) / way);
        }
        ((0.0..=1.0).contains(&enter) && enter < leave).then(|| (enter, turn.inverse() * out))
    }
}
