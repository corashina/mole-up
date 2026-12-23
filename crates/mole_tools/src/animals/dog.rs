//! The dog steals. It barks at the fence, pulls for a moment, and is slower with something in its
//! mouth. A rock beside it makes it drop that.

use glam::Vec3;

use super::{AnimalDoing, Animals, Loot, Moment, Turn};
use crate::tools::World;

pub const SPEED: f32 = 4.5;
/// Speed with something in the mouth.
pub const LADEN: f32 = 3.0;
/// Seconds of pulling before it has it.
const PULL: f32 = 1.5;

/// What the dog goes for: the thing closest to the mark.
pub fn nearest(loot: &[(Loot, Vec3)], mark: Vec3) -> Option<(Loot, Vec3)> {
    let far = |one: &(Loot, Vec3)| (one.1 - mark).with_y(0.0).length();
    let near = loot.iter().min_by(|a, b| far(a).total_cmp(&far(b)))?;
    Some((near.0, near.1.with_y(0.0)))
}

pub fn work<W: World>(dog: &mut Animals, turn: &mut Turn<W>) {
    if dog.seconds < PULL {
        return;
    }
    dog.carries = dog.loot;
    if let Some(loot) = dog.loot {
        turn.report(dog, Moment::Takes(loot));
    }
    dog.set(AnimalDoing::GoingHome);
}
