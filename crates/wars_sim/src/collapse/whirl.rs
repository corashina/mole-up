//! A tornado takes loose things along. It breaks nothing by itself: pieces of a house fly only after
//! something else has torn them out.

use rapier3d::prelude::*;

use super::{Before, Collapse, KICK, MOST_SPEED, index, loosen};
use crate::STEP;

/// More bodies than this don't fly at once, because each one that moves costs time. The nearest go
/// first.
const MOST: usize = 14;
/// Share of the speed of the wind that things have after a second in it, and how fast it pulls them
/// in and up against how fast it turns them.
const CATCHES: f32 = 3.0;
const INWARD: f32 = 0.45;
const UPWARD: f32 = 0.75;
/// Things of this weight get half that speed, in kilograms.
const HEAVY: f32 = 180.0;
/// How fast they tumble, in radians per second.
const TUMBLE: f32 = 4.0;

/// A column of wind that turns to the left, seen from above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whirl {
    /// Its foot on the lawn.
    pub at: Vector,
    pub radius: f32,
    pub height: f32,
    /// In metres per second.
    pub speed: f32,
}

impl Collapse {
    /// Moves loose pieces and loose furniture for one step.
    pub(crate) fn whirl(&mut self, whirl: &Whirl) {
        let mut caught: Vec<(f32, RigidBodyHandle)> = Vec::new();
        for (handle, body) in self.world.bodies.iter() {
            if handle == self.base || !body.is_enabled() || body.colliders().is_empty() {
                continue;
            }
            let way = body.center_of_mass() - whirl.at;
            let away = libm::hypotf(way.x, way.z);
            let inside = away < whirl.radius && way.y < whirl.height;
            if inside && !self.is_standing_furniture(handle) {
                caught.push((away, handle));
            }
        }
        caught.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (away, handle) in caught.into_iter().take(MOST) {
            let body = &mut self.world.bodies[handle];
            loosen(body);
            let way = body.center_of_mass() - whirl.at;
            let out = Vector::new(way.x, 0.0, way.z) / away.max(0.1);
            // Wide at the top: they are pulled in near the ground and thrown out above.
            let high = (way.y / whirl.height).clamp(0.0, 1.0);
            let wind = out.cross(-Vector::Y)
                + out * INWARD * (2.0 * high - 1.0)
                + Vector::Y * UPWARD * (1.0 - high * high);
            let weight = 1.0 / (1.0 + body.mass() / HEAVY);
            let goal = wind * whirl.speed * weight;
            let velocity = body.linvel();
            let velocity = velocity + (goal - velocity) * (CATCHES * STEP).min(1.0);
            body.set_linvel(velocity.clamp_length_max(MOST_SPEED), true);
            let spin = body.angvel();
            let tumble = (Vector::Y + out) * TUMBLE * weight;
            body.set_angvel(spin + (tumble - spin) * CATCHES * STEP, true);
            let before = &mut self.before[index(handle)];
            *before = Before {
                kick: before.kick.max(KICK + whirl.speed),
                still: 0,
                ..*before
            };
        }
    }
}
