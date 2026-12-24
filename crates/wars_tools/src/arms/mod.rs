//! Things that shoot straight, and what stops them: the potato cannon and the mattress, the laser
//! and the mirror.

mod cannon;
mod laser;
mod shield;
#[cfg(test)]
mod tests;

use std::f32::consts::TAU;

use glam::Vec3;
use wars_core::Owner;

use crate::{Body, Person, STEP, Solid, World, aim::launch};
pub use cannon::Cannon;
pub use laser::Laser;
pub use shield::Shield;

/// A gun turns this far to each side from looking straight over the fence, and this far down and
/// up, in radians.
const ASIDE: f32 = 1.2;
const UP: [f32; 2] = [-0.25, 0.7];
/// Fastest turn, in radians for each step.
const TURN: f32 = 4.0 * STEP;
/// What somebody looks at is at most this far away, in metres.
const SIGHT: f32 = 45.0;

/// Turns a gun towards a direction, by at most `most` radians.
fn turn(body: &mut Body, pitch: &mut f32, to: [f32; 2], most: f32) {
    let way = libm::remainderf(crate::turned(body.owner, to[0], ASIDE) - body.yaw, TAU);
    body.turn(body.yaw + way.clamp(-most, most), ASIDE);
    *pitch += (to[1].clamp(UP[0], UP[1]) - *pitch).clamp(-most, most);
}

/// The boxes in the way of what this person sends. Everything flies past those of its own side.
fn others(owner: Owner, solids: &[(u32, Solid)]) -> Vec<Solid> {
    let solids = solids.iter().map(|(_, solid)| *solid);
    solids.filter(|solid| solid.owner != owner).collect()
}

/// The place that a person looks at, on a house, the lawn or one of the `others`.
fn at_look(person: &Person, others: &[Solid], world: &dyn World) -> Vec3 {
    let far = person.eye + person.intent.look() * SIGHT;
    let at = world.ray(person.eye, far).unwrap_or(far);
    first_met(others, person.eye, at).map_or(at, |(_, at)| at)
}

/// The first box on a straight way, and where the way enters it.
fn first_met(solids: &[Solid], from: Vec3, to: Vec3) -> Option<(Solid, Vec3)> {
    let met = solids
        .iter()
        .filter_map(|solid| Some((*solid, meet(solid, from, to)?)));
    met.min_by(|a, b| from.distance(a.1).total_cmp(&from.distance(b.1)))
}

/// Where a line enters a box.
fn meet(solid: &Solid, from: Vec3, to: Vec3) -> Option<Vec3> {
    let front = launch(solid.yaw, 0.0, 1.0);
    let sides = [Vec3::new(-front.z, 0.0, front.x), Vec3::Y, front];
    let (start, way) = (from - solid.at, to - from);
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    for (side, half) in sides.into_iter().zip(solid.half.to_array()) {
        let (at, speed) = (start.dot(side), way.dot(side));
        if speed.abs() < 1e-6 {
            if at.abs() > half {
                return None;
            }
            continue;
        }
        let (one, other) = ((-half - at) / speed, (half - at) / speed);
        enter = enter.max(one.min(other));
        leave = leave.min(one.max(other));
    }
    (enter < leave).then(|| from + way * enter)
}
