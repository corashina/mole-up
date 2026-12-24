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

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    const BOARD: Board = Board {
        id: 1,
        owner: Owner::You,
        at: Vector::new(2.0, 1.0, 3.0),
        yaw: 0.0,
        half: Vector::new(0.8, 1.0, 0.1),
    };

    #[test]
    fn a_ball_stops_at_the_front_and_flies_past_the_edge() {
        let way = -Vector::Z * 4.0;
        let (share, out) = BOARD
            .meet(Vector::new(2.5, 1.5, 5.0), way, 0.1)
            .expect("in the way");
        assert!((share * 4.0 - 1.8).abs() < 1e-4, "{share}");
        assert_eq!(out, Vector::Z);
        assert_eq!(BOARD.meet(Vector::new(3.0, 1.5, 5.0), way, 0.1), None);
        assert_eq!(BOARD.meet(Vector::new(2.5, 2.2, 5.0), way, 0.1), None);
        assert_eq!(BOARD.meet(Vector::new(2.5, 1.5, 9.0), way, 0.1), None);
    }

    #[test]
    fn a_turned_board_looks_where_a_person_looks() {
        // A quarter to the right, so the front looks along x.
        let turned = Board {
            yaw: FRAC_PI_2,
            ..BOARD
        };
        let from = Vector::new(4.0, 1.0, 3.7);
        let (_, out) = turned
            .meet(from, -Vector::X * 4.0, 0.0)
            .expect("it is wide");
        assert!(out.distance(Vector::X) < 1e-5, "{out}");
        assert_eq!(turned.meet(from, -Vector::Z, 0.0), None);
    }

    #[test]
    fn a_ball_that_bounced_off_gets_away() {
        let (share, out) = BOARD
            .meet(Vector::new(2.0, 1.0, 5.0), -Vector::Z * 4.0, 0.1)
            .expect("in the way");
        let at = Vector::new(2.0, 1.0, 5.0 - 4.0 * share);
        assert_eq!(BOARD.meet(at + out * 1e-3, out, 0.1), None);
    }
}
