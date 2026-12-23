//! The moles dig from the fence to a corner of the house. Their molehills show the way, and a rock
//! beside the newest one sends them home.

use super::{AnimalDoing, Animals, Moment, Turn};
use crate::{Order, STEP, tools::World};

/// Seconds from the fence to the corner, however far it is.
pub const TRAVEL: f32 = 20.0;
/// Metres between two molehills.
const APART: f32 = 1.4;
/// Seconds below the corner, and digs in that time.
const DIG: f32 = 8.0;
const DIGS: u32 = 24;
/// They take the ground away along both walls, up to this far from the corner in metres. With less,
/// the walls beside it carry the corner.
const REACH: f32 = 4.0;
/// The last mole looks out for this long before it is gone, in seconds.
pub const LEAVE: f32 = 1.5;

pub fn come<W: World>(moles: &mut Animals, turn: &mut Turn<W>) {
    let way = moles.goal - moles.from;
    let share = (moles.seconds / TRAVEL).min(1.0);
    let hills = (way.length() / APART).ceil().max(1.0);
    // The last hill is at the corner, when they arrive.
    let due = 1 + (share * hills + 1e-3) as usize;
    if moles.hills.len() < due {
        moles.at = moles.from + way * (moles.hills.len() as f32 / hills).min(1.0);
        moles.hills.push(moles.at);
        turn.report(moles, Moment::Hill);
    }
    if moles.seconds >= TRAVEL {
        moles.set(AnimalDoing::Working);
        turn.report(moles, Moment::Arrives);
    }
}

pub fn work<W: World>(moles: &mut Animals, turn: &mut Turn<W>) {
    let due = ((moles.seconds + STEP / 2.0) / DIG * DIGS as f32) as u32;
    if moles.count < due.min(DIGS) {
        let share = |n: u32| REACH * n as f32 / DIGS as f32;
        turn.orders.push(Order::Undermine {
            side: moles.owner.other(),
            corner: moles.goal,
            from: share(moles.count),
            to: share(moles.count + 1),
        });
        moles.count += 1;
        turn.report(moles, Moment::Digs);
    }
    if moles.count == DIGS {
        moles.set(AnimalDoing::GoingHome);
    }
}
