//! The dog steals. It barks at the fence, pulls for a moment, and is slower with something in its
//! mouth. A rock beside it makes it drop that.

use glam::Vec3;
use wars_core::Owner;

use super::{Doing, Pack};
use crate::{Context, Effect, Loot, Moment};

pub const SPEED: f32 = 4.5;
/// Speed with something in the mouth.
pub const LADEN: f32 = 3.0;
/// Seconds of pulling before it has it.
const PULL: f32 = 1.5;

/// What the dog goes for: the thing on this side that is closest to the mark.
pub fn nearest(loot: &[Loot], side: Owner, mark: Vec3) -> Option<Loot> {
    let far = |one: &Loot| (one.at - mark).with_y(0.0).length();
    let there = loot.iter().filter(|one| one.owner == side);
    there.min_by(|a, b| far(a).total_cmp(&far(b))).copied()
}

pub fn work(dog: &mut Pack, there: &[Loot], cx: &mut Context) {
    if dog.seconds < PULL {
        return;
    }
    // It may have broken in the meantime, and then the dog goes home with nothing.
    dog.carries = dog.loot.filter(|loot| there.contains(loot));
    if let Some(loot) = dog.carries {
        cx.effects.push(Effect::Steal(loot));
        cx.happens(dog.item, Moment::Works, dog.at);
    }
    dog.set(Doing::GoingHome);
}

/// What it has goes back to its place.
pub fn drop(dog: &mut Pack, cx: &mut Context) {
    if let Some(loot) = dog.carries.take() {
        cx.effects.push(Effect::GiveBack(loot));
    }
}
