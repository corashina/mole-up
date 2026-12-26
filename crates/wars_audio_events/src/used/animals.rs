//! Moles, a dog, goats and bees.

use wars_audio::Sound;
use wars_core::Owner;
use wars_sim::Vector;
use wars_tools::{Animal, AnimalAction, AnimalKind, Item, Moment, Readiness};

use super::{Cx, Hum, Last, Used, announces, makes, shout};

pub fn moment(owner: Owner, item: Item, moment: Moment, at: Vector, cx: &mut Cx) {
    let arrives = |cx: &Cx| match cx.tools.readiness(owner, item) {
        Readiness::OnItsWay(left) => left,
        _ => 0.0,
    };
    match (item, moment) {
        (Item::Moles | Item::Dog | Item::Goats | Item::Bees, Moment::Fires) => {
            shout(owner, arrives(cx), cx);
            cx.tell(makes(Sound::FingerWhistle, at, 1.0));
        }

        (Item::Moles, Moment::Warns) => cx.tell(makes(Sound::Molehill, at, 1.0)),
        (Item::Moles, Moment::Works) => cx.tell(makes(Sound::MolesDig, at, 1.0)),
        (Item::Moles, Moment::Stopped) => cx.tell(makes(Sound::MolesSqueak, at, 1.0)),

        (Item::Dog, Moment::Warns) => cx.tell(announces(Sound::DogBarks, at, arrives(cx))),
        (Item::Dog, Moment::Works) => cx.tell(makes(Sound::DogGrowls, at, 1.0)),
        (Item::Dog, Moment::Stopped) => cx.tell(makes(Sound::DogYelps, at, 1.0)),

        (Item::Goats, Moment::Warns) => cx.tell(announces(Sound::GoatBleats, at, arrives(cx))),
        (Item::Goats, Moment::Works) => cx.tell(makes(Sound::GoatEats, at, 1.0)),
        // They complain, higher than before.
        (Item::Goats, Moment::Stopped) => cx.tell(makes(Sound::GoatBleats, at, 1.25)),
        // The swarm says it all.
        _ => {}
    }
}

/// Something leaves a net. If it is the bees, they are out for this person now, although nobody has
/// sent them.
pub fn let_go(used: &mut Used, owner: Owner, at: Vector, all: &[Animal]) {
    let bees = |one: &Animal| one.kind == AnimalKind::Bees && one.at.distance(at) < 0.1;
    if all.iter().any(bees) {
        used.forget(owner, Item::Bees);
        used.last.push(Last {
            owner,
            item: Item::Bees,
            moment: Moment::Fires,
            since: 0.0,
        });
    }
}

pub fn hums(used: &mut Used, all: &[Animal], owner: Owner) {
    if let Some(dog) = find(used, all, owner, Item::Dog, AnimalKind::Dog)
        && matches!(dog.action, AnimalAction::Run | AnimalAction::Jump)
    {
        let pitch = match used.last(owner, Item::Dog) {
            _ if dog.carries.is_some() => 0.85,
            Some((Moment::Stopped, _)) => 1.25,
            _ => 1.0,
        };
        used.run(Hum::Dog, owner, Sound::DogRuns, dog.at, pitch);
    }
    if let Some(bees) = find(used, all, owner, Item::Bees, AnimalKind::Bees) {
        // They get angry when they have found somebody.
        let pitch = match used.last(owner, Item::Bees) {
            Some((Moment::Works, _)) => 1.15,
            _ => 1.0,
        };
        used.run(Hum::Bees, owner, Sound::Bees, bees.at, pitch);
    }
}

/// The animal that this person has let go. Nothing says whose is whose, but yours come first.
fn find(used: &Used, all: &[Animal], owner: Owner, item: Item, kind: AnimalKind) -> Option<Animal> {
    let out = |owner| matches!(used.last(owner, item), Some((moment, _)) if moment != Moment::Ends);
    if !out(owner) {
        return None;
    }
    let before = owner == Owner::Neighbour && out(Owner::You);
    let mut same = all.iter().filter(|one| one.kind == kind);
    same.nth(usize::from(before)).copied()
}
