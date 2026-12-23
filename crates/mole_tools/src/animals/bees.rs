//! The bees follow whoever they see. Inside the swarm nobody has a free hand. People are faster, and
//! a wall between them helps too.

use super::{AnimalDoing, Animals, Moment, Turn, heading};
use crate::{STEP, tools::World};

pub const SPEED: f32 = 5.0;
/// They fly this high above the lawn, in metres.
pub const HEIGHT: f32 = 1.5;
/// Of the swarm, in metres.
pub const RADIUS: f32 = 1.3;
/// Seconds until they have had enough.
pub const STAY: f32 = 12.0;
/// Slower than any person who runs from them, in metres per second.
const CHASE: f32 = 2.4;
/// They see people from this far away, in metres.
const SIGHT: f32 = 7.0;

pub fn work<W: World>(bees: &mut Animals, turn: &mut Turn<W>) {
    if bees.seconds >= STAY {
        return bees.set(AnimalDoing::GoingHome);
    }
    let eye = turn.people[bees.owner.other().index()].eye;
    let way = eye - bees.at;
    if way.length() <= SIGHT && turn.world.ray(bees.at, eye).is_none() {
        // They stop just in front of the face.
        let left = (way.length() - 0.3).max(0.0);
        bees.at += way.clamp_length_max(left.min(CHASE * STEP));
        bees.yaw = heading(way);
    }
    let around = bees.stings(eye);
    if around && !bees.around {
        turn.report(bees, Moment::Swarms);
    }
    bees.around = around;
}
