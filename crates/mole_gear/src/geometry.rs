//! The little vector maths the equipment needs.

/// A point in metres: `[x, y, z]`, `y` up.
pub type Position = [f32; 3];

/// Straight-line distance between two points.
pub fn distance(a: Position, b: Position) -> f32 {
    let [x, y, z] = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (x * x + y * y + z * z).sqrt()
}

/// Whether a point can be used at all. Physics can produce NaN after a crash
/// between bodies, and one such value must not spread.
pub(crate) fn is_real(position: Position) -> bool {
    position.iter().all(|axis| axis.is_finite())
}

/// Direction from `from` to `to` seen from above, relative to where the mole
/// looks. 0 is straight ahead, positive is to the right, within -PI..=PI.
pub fn bearing(from: Position, heading: f32, to: Position) -> f32 {
    use std::f32::consts::{PI, TAU};
    let absolute = (to[0] - from[0]).atan2(from[2] - to[2]);
    (absolute - heading + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn bearing_is_zero_straight_ahead() {
        assert!(close(bearing([0.0; 3], 0.0, [0.0, 2.0, -5.0]), 0.0));
    }

    #[test]
    fn bearing_is_positive_to_the_right() {
        assert!(close(bearing([0.0; 3], 0.0, [5.0, 0.0, 0.0]), FRAC_PI_2));
    }

    #[test]
    fn bearing_follows_the_heading() {
        assert!(close(bearing([0.0; 3], FRAC_PI_2, [5.0, 0.0, 0.0]), 0.0));
    }
}
