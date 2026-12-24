//! The moles dig from the fence to a corner of the house. Their molehills show the way, and a rock
//! beside the newest one sends them home.

use super::{Doing, Pack};
use crate::{Context, Moment, Order, STEP};

/// Seconds from the fence to the corner, however far it is.
pub const TRAVEL: f32 = 20.0;
/// Metres between two molehills.
const APART: f32 = 1.4;
/// Seconds below the corner, and digs in that time.
const DIG: f32 = 8.0;
const DIGS: u32 = 24;
/// They take the ground away along both walls, up to this far from the corner in metres. The room
/// there gives way halfway through, however wide it is, and its creaking sends them home.
const REACH: f32 = 4.0;
/// The last mole looks out for this long before it is gone, in seconds.
pub const LEAVE: f32 = 1.5;

/// Molehills on the way, after the first one at the fence.
fn hills(moles: &Pack) -> f32 {
    ((moles.goal - moles.from).length() / APART).ceil().max(1.0)
}

/// Seconds since the newest molehill appeared.
pub fn since_hill(moles: &Pack) -> f32 {
    moles.seconds % (TRAVEL / hills(moles))
}

pub fn come(moles: &mut Pack, cx: &mut Context) {
    let way = moles.goal - moles.from;
    let share = (moles.seconds / TRAVEL).min(1.0);
    let hills = hills(moles);
    // The last hill is at the corner, when they arrive.
    let due = 1 + (share * hills + 1e-3) as usize;
    if moles.hills.len() < due {
        moles.at = moles.from + way * (moles.hills.len() as f32 / hills).min(1.0);
        moles.hills.push(moles.at);
        cx.happens(moles.item, Moment::Warns, moles.at);
    }
    if moles.seconds >= TRAVEL {
        moles.set(Doing::Working);
    }
}

pub fn work(moles: &mut Pack, cx: &mut Context) {
    let due = ((moles.seconds + STEP / 2.0) / DIG * DIGS as f32) as u32;
    if moles.count < due.min(DIGS) {
        let share = |n: u32| REACH * n as f32 / DIGS as f32;
        cx.orders.push(Order::Undermine {
            side: moles.owner.other(),
            corner: moles.goal,
            from: share(moles.count),
            to: share(moles.count + 1),
        });
        moles.count += 1;
        cx.happens(moles.item, Moment::Works, moles.at);
    }
    if moles.count == DIGS {
        moles.set(Doing::GoingHome);
    }
}
