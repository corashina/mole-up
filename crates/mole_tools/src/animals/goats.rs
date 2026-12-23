//! Two goats eat a wooden wall, one piece after the other. Brick is safe.

use glam::Vec3;
use mole_core::Owner;

use super::{AnimalDoing, Animals, Moment, Turn, heading};
use crate::{Order, STEP, tools::World};

pub const SPEED: f32 = 2.6;
/// They stand this far from the wall, in metres.
const ARM: f32 = 0.9;
/// Seconds between two bites, and bites until they are full.
const CHEW: f32 = 1.5;
const FULL: u32 = 10;
/// They walk along the wall for the next piece, but not farther than this in metres.
const STROLL: f32 = 1.8;

/// Where they stand to eat the wall that is closest to the mark.
pub fn place(world: &impl World, side: Owner, mark: Vec3) -> Option<Vec3> {
    let wall = world.wood(side, mark)?;
    Some((wall.at + wall.out * ARM).with_y(0.0))
}

pub fn work<W: World>(goats: &mut Animals, turn: &mut Turn<W>) {
    if goats.seconds + STEP / 2.0 < (goats.count + 1) as f32 * CHEW {
        let near = goats.goal - goats.at;
        goats.at += near.clamp_length_max(SPEED * 0.4 * STEP);
        return;
    }
    let mouth = goats.goal.with_y(0.8);
    let near = |at: Vec3| (at - mouth).with_y(0.0).length() <= ARM + STROLL;
    let wall = turn.world.wood(goats.owner.other(), mouth);
    let Some(wall) = wall.filter(|w| near(w.at)) else {
        return goats.set(AnimalDoing::GoingHome);
    };
    goats.goal = (wall.at + wall.out * ARM).with_y(0.0);
    goats.yaw = heading(-wall.out);
    goats.count += 1;
    turn.orders.push(Order::Bite {
        at: wall.at,
        direction: -wall.out,
    });
    turn.report(goats, Moment::Bites);
    if goats.count == FULL {
        goats.set(AnimalDoing::GoingHome);
    }
}
