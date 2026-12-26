//! Tools that stop an attack at the right moment, the sign for that moment, and what a block pays.

use wars_audio::{Fight, Sound};
use wars_core::Owner;
use wars_sim::Vector;
use wars_tools::{Event, Item, Moment};

use super::{Cx, makes, support};

pub fn moment(item: Item, moment: Moment, at: Vector, cx: &mut Cx) {
    let sound = match (item, moment) {
        (Item::Trampoline, Moment::Fires) => Sound::SpringsShoot,
        (Item::Trampoline, Moment::Works) => Sound::BoingBig,
        (Item::Trampoline, Moment::Stopped) => Sound::BoingDull,

        (Item::ButterflyNet, Moment::Warns) => Sound::NetSwings,
        (Item::ButterflyNet, Moment::Works) => Sound::NetCatches,
        (Item::ButterflyNet, Moment::Stopped) => Sound::NetFlaps,
        (Item::ButterflyNet, Moment::Fires) => Sound::NetThrows,

        (Item::Rug, Moment::Warns) => Sound::RugRolls,
        (Item::Rug, Moment::Works) => Sound::RugFlips,
        (Item::Rug, Moment::Stopped) => Sound::RugTrips,
        (Item::Rug, Moment::Fires) => Sound::RugCracks,

        (Item::CardboardHouse, Moment::Fires) => Sound::CardboardOpens,
        (Item::CardboardHouse, Moment::Stopped) => Sound::CardboardKnock,
        (Item::CardboardHouse, Moment::Ends) => Sound::CardboardFalls,
        _ => return,
    };
    cx.tell(makes(sound, at, 1.0));
}

/// The same for every tool of the player, because the tools say when a click is right. A sausage and
/// a song can be heard anyway.
pub fn blocks(cx: &mut Cx) {
    let cue = cx.tools.cue(Owner::You);
    cx.tell(match cue.filter(|_| !support::has_own_sign(cx.tools)) {
        Some(cue) => Fight::Cue {
            close: cue.close,
            perfect: cue.perfect,
        },
        None => Fight::CueEnds,
    });
    let paid = cx.tools.events().iter().filter_map(|event| match *event {
        Event::Blocked {
            owner: Owner::You,
            coins: 1..,
            perfect,
            ..
        } => Some(perfect),
        Event::Sold {
            owner: Owner::You, ..
        } => Some(false),
        _ => None,
    });
    // One trampoline can send back many little gnomes at once.
    if let Some(perfect) = paid.reduce(|a, b| a || b) {
        cx.tell(Fight::Pays { perfect });
    }
}
