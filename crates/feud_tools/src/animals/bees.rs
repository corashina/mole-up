//! The bees follow whoever they see. Inside the swarm nobody has a free hand. People are faster, and
//! a wall between them helps too.

use super::{Doing, Pack, heading};
use crate::{Context, Effect, Moment, Person, STEP};

pub const SPEED: f32 = 5.0;
/// They fly this high above the lawn, in metres.
pub const HEIGHT: f32 = 1.5;
/// Of the swarm, in metres.
pub const RADIUS: f32 = 1.3;
/// Seconds until they have had enough.
const STAY: f32 = 12.0;
/// Slower than any person who runs from them, in metres per second.
const CHASE: f32 = 2.4;
/// They see people from this far away, in metres.
const SIGHT: f32 = 7.0;
/// The arms wave a little longer, in seconds.
const WAVE: f32 = 0.2;

pub fn work(bees: &mut Pack, foe: &Person, cx: &mut Context) {
    if bees.seconds >= STAY {
        return bees.set(Doing::GoingHome);
    }
    let way = foe.eye - bees.at;
    if way.length() <= SIGHT && cx.world.ray(bees.at, foe.eye).is_none() {
        // They stop just in front of the face.
        let left = (way.length() - 0.3).max(0.0);
        bees.at += way.clamp_length_max(left.min(CHASE * STEP));
        bees.yaw = heading(way);
    }
    let around = (foe.eye - bees.at).length() <= RADIUS;
    if around {
        let owner = bees.owner.other();
        cx.effects.push(Effect::Tie {
            owner,
            seconds: WAVE,
        });
        if !bees.around {
            cx.happens(bees.item, Moment::Works, bees.at);
        }
    }
    bees.around = around;
}
