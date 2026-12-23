//! Tools from the house: tennis ball machine, vacuum cleaner, washing machine and giant magnet.
//! What lands is heard through the simulation.

use mole_audio::{Fight, Line, Sound};
use mole_core::Owner;
use mole_sim::Vector;
use mole_tools::{Item, Model, Moment, Readiness};

use super::{Cx, Hum, Used, garden, makes, shout};
use crate::side;

pub fn moment(owner: Owner, item: Item, moment: Moment, at: Vector, cx: &mut Cx) {
    match (item, moment) {
        (Item::TennisMachine, Moment::Warns) => {
            shout(owner, left(owner, item, cx).unwrap_or(0.0), cx);
            cx.tell(makes(Sound::TennisStarts, at, 1.0));
        }
        (Item::TennisMachine, Moment::Fires) => cx.tell(makes(Sound::TennisShot, at, 1.0)),
        (Item::TennisMachine | Item::Magnet, Moment::Ends) => {
            cx.tell(makes(Sound::PowerDown, at, 1.0));
        }

        // Only the howl before a shot threatens somebody. The other warning is the start of the
        // motor.
        (Item::Vacuum, Moment::Warns) => {
            if let Some(seconds) = left(owner, item, cx) {
                shout(owner, seconds, cx);
            }
        }
        (Item::Vacuum, Moment::Works) => cx.tell(makes(Sound::VacuumCatches, at, 1.0)),
        (Item::Vacuum, Moment::Fires) => {
            // The same "thup", backwards for the ear: higher, and with the swish of a throw.
            cx.tell(makes(Sound::VacuumCatches, at, 1.35));
            let side = side(owner);
            let at = at.into();
            cx.tell(Fight::Throw { side, at });
            if owner == Owner::Neighbour {
                cx.tell(cx.there.fight(Line::Throw));
            }
        }

        (Item::Washer, Moment::Fires) => shout(owner, left(owner, item, cx).unwrap_or(0.0), cx),
        (Item::Washer, Moment::Works) => cx.tell(makes(Sound::WasherHops, at, 1.0)),
        (Item::Washer, Moment::Ends) => cx.tell(makes(Sound::WasherDrains, at, 1.0)),

        (Item::Magnet, Moment::Warns) => shout(owner, left(owner, item, cx).unwrap_or(0.0), cx),
        (Item::Magnet, Moment::Works) => cx.tell(makes(Sound::MagnetCatches, at, 1.0)),
        // Motors go by what is there.
        _ => {}
    }
}

/// Seconds until this tool hits the other side.
fn left(owner: Owner, item: Item, cx: &Cx) -> Option<f32> {
    let mut threats = cx.tools.threats(owner.other());
    threats.find(|t| t.item == item).map(|threat| threat.left)
}

pub fn hums(used: &mut Used, owner: Owner, cx: &mut Cx) {
    // Whoever puts the vacuum cleaner away switches it off, and nothing else says so.
    let mut hands = used.parts.iter().filter(|p| p.model == Model::Vacuum);
    if !hands.any(|hand| Owner::of_side(hand.at.z) == owner) {
        used.forget(owner, Item::Vacuum);
    }
    let pitch = match used.last(owner, Item::Vacuum) {
        Some((Moment::Warns, since)) if left(owner, Item::Vacuum, cx).is_some() => {
            Some(1.1 + 0.5 * since.min(1.0))
        }
        Some((Moment::Warns, _)) => Some(1.0),
        // With something on the nozzle no air comes through.
        Some((Moment::Works, _)) => Some(0.8),
        _ => None,
    };
    if let Some(pitch) = pitch {
        let head = match owner {
            Owner::You => cx.sim.person().eye(),
            Owner::Neighbour => cx.there.at.into(),
        };
        used.run(Hum::Vacuum, owner, Sound::VacuumRuns, head, pitch);
    }

    // A broken machine is not on its way any more.
    let at_work = |item| matches!(cx.tools.readiness(owner, item), Readiness::OnItsWay(_));
    let out = at_work(Item::Washer);
    let washer = garden::follow(used, Hum::Washer, owner, Model::Washer, out);
    if let Some((at, _)) = washer {
        let sound = match used.last(owner, Item::Washer) {
            Some((Moment::Warns, _)) => Sound::WasherRattles,
            _ => Sound::WasherSpins,
        };
        used.run(Hum::Washer, owner, sound, at, 1.0);
    }

    let magnet = cx.tools.body(owner, Item::Magnet);
    if let Some(body) = magnet.filter(|_| at_work(Item::Magnet)) {
        let pitch = match used.last(owner, Item::Magnet) {
            Some((Moment::Warns, since)) => 0.8 + 0.2 * (since / 2.5).min(1.0),
            Some((Moment::Fires, _)) => 1.25,
            _ => 0.9,
        };
        used.run(Hum::Magnet, owner, Sound::MagnetHums, body.middle(), pitch);
    }
}
