//! Two goats eat a wooden wall, one piece after the other. Brick is safe, so at a brick house they
//! eat the pile of planks instead. Scared away in time, they leave the pile as it was.

use feud_core::Owner;
use glam::Vec3;

use super::{Doing, Pack, heading};
use crate::{Context, Effect, Loot, Moment, Order, STEP, World};

pub const SPEED: f32 = 2.6;
/// They stand this far from the wall, in metres.
const ARM: f32 = 0.9;
/// Seconds between two bites, and bites until they are full.
const CHEW: f32 = 1.5;
const FULL: u32 = 10;
/// They walk along the wall for the next piece, but not farther than this in metres.
const STROLL: f32 = 1.8;
/// Bites until the pile of planks is gone.
const PILE: u32 = 6;

/// Where they stand to eat the wall that is closest to the mark.
pub fn place(world: &dyn World, side: Owner, mark: Vec3) -> Option<Vec3> {
    let wall = world.wood(side, mark)?;
    Some((wall.at + wall.out * ARM).with_y(0.0))
}

/// The pile of planks on this side, while there is one.
pub fn pile(loot: &[Loot], side: Owner) -> Option<Loot> {
    let mut there = loot.iter().filter(|one| one.owner == side);
    there.find(|one| one.item.is_none()).copied()
}

/// Where they stand to eat the pile: on the side of the fence.
pub fn place_at(pile: &Loot) -> Vec3 {
    (pile.at - Vec3::Z * (pile.owner.sign() * ARM)).with_y(0.0)
}

fn eat_pile(goats: &mut Pack, pile: Loot, there: &[Loot], cx: &mut Context) {
    if !there.contains(&pile) {
        return goats.set(Doing::GoingHome);
    }
    goats.yaw = heading(pile.at - goats.at);
    goats.count += 1;
    cx.happens(goats.item, Moment::Works, pile.at);
    if goats.count == PILE {
        cx.effects.push(Effect::Steal(pile));
        goats.set(Doing::GoingHome);
    }
}

pub fn work(goats: &mut Pack, there: &[Loot], cx: &mut Context) {
    if goats.seconds + STEP / 2.0 < (goats.count + 1) as f32 * CHEW {
        let near = goats.goal - goats.at;
        goats.at += near.clamp_length_max(SPEED * 0.4 * STEP);
        return;
    }
    if let Some(pile) = goats.loot {
        return eat_pile(goats, pile, there, cx);
    }
    let mouth = goats.goal.with_y(0.8);
    let near = |at: Vec3| (at - mouth).with_y(0.0).length() <= ARM + STROLL;
    let wall = cx.world.wood(goats.owner.other(), mouth);
    let Some(wall) = wall.filter(|wall| near(wall.at)) else {
        return goats.set(Doing::GoingHome);
    };
    goats.goal = (wall.at + wall.out * ARM).with_y(0.0);
    goats.yaw = heading(-wall.out);
    goats.count += 1;
    cx.orders.push(Order::Bite {
        at: wall.at,
        direction: -wall.out,
    });
    cx.happens(goats.item, Moment::Works, wall.at);
    if goats.count == FULL + cx.tuning.amount {
        goats.set(Doing::GoingHome);
    }
}
