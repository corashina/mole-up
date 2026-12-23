//! The potato cannon, the laser, the mattress and the mirror.

use mole_audio::{BigTool, Sound};
use mole_core::Owner;
use mole_sim::Vector;
use mole_tools::{Event, Item, Laser, Model, Moment, Readiness};

use super::{Cx, Hum, Used, announces, makes, tip};

/// The beam starts this close to the middle of its laser, in metres.
const LENS: f32 = 1.5;

pub fn moment(owner: Owner, item: Item, moment: Moment, at: Vector, cx: &mut Cx) {
    match (item, moment) {
        (Item::Cannon, Moment::Fires) => cx.tell(makes(Sound::CannonShot, at, 1.0)),
        (Item::Cannon, Moment::Works) => cx.tell(makes(Sound::CannonFills, at, 1.0)),
        (Item::Cannon, Moment::Ends) => cx.tell(makes(Sound::CannonReady, at, 1.0)),
        (Item::Laser, Moment::Warns) => {
            if owner == Owner::Neighbour {
                cx.tell(cx.there.warns(BigTool::Other, Laser::WARM));
            }
            cx.tell(announces(Sound::LaserWarms, at, Laser::WARM));
        }
        (Item::Laser, Moment::Ends) => {
            // It ends twice: when the light goes out, and when it is cool.
            let cool = cx.tools.readiness(owner, item) == Readiness::Ready;
            let sound = if cool {
                Sound::LaserReady
            } else {
                Sound::PowerDown
            };
            cx.tell(makes(sound, at, 1.0));
        }
        (Item::Mirror, Moment::Stopped) => cx.tell(makes(Sound::LaserReturns, at, 1.0)),
        // The beam says the rest.
        _ => {}
    }
}

/// Shields that are lifted, put down or broken.
pub fn shields(event: &Event, cx: &mut Cx) {
    match *event {
        Event::TookHold { owner, item } | Event::LetGo { owner, item } => {
            if let (Some(sound), Some(body)) = (moved(item), cx.tools.body(owner, item)) {
                cx.tell(makes(sound, body.middle(), 1.0));
            }
        }
        Event::MachineBroke { owner, at } => {
            let sound = match super::shield_at(cx.tools, owner, at) {
                Some(Item::Mirror) => Sound::MirrorBreaks,
                Some(_) => Sound::MattressTears,
                None => return,
            };
            cx.tell(makes(sound, at, 1.0));
        }
        _ => {}
    }
}

/// What it sounds like when somebody lifts this or puts it down. Nothing for machines, which stay
/// where they are.
pub fn moved(item: Item) -> Option<Sound> {
    match item {
        Item::Mattress => Some(Sound::MattressMoves),
        Item::Mirror => Some(Sound::MirrorMoves),
        _ => None,
    }
}

/// The light hums at the laser and hisses where it ends, also behind a mirror.
pub fn beam(used: &mut Used, owner: Owner, cx: &mut Cx) {
    let Some(laser) = cx.tools.body(owner, Item::Laser).map(|body| body.middle()) else {
        return;
    };
    let beams = || used.parts.iter().filter(|part| part.model == Model::Beam);
    let Some(first) = beams().find(|part| part.at.distance(laser) < LENS) else {
        return;
    };
    let mut end = tip(first);
    if let Some(back) = beams().find(|part| part.at.distance(end) < 0.05) {
        end = tip(back);
    }
    used.run(Hum::Laser, owner, Sound::LaserBurns, laser, 1.0);
    used.run(Hum::Sizzle, owner, Sound::LaserSizzles, end, 1.0);
}
