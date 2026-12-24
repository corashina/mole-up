//! Choosing what to do next, by scoring everything that is possible.

use wars_tools::{Item, Supply, Way};

use crate::Character;
use crate::math::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wish {
    RockAtHouse,
    RockAtFoe,
    /// Attack with a tool.
    Use(Item),
    /// Pick up what a machine needs, from the lawn.
    Gather(Supply),
    /// Put it into the machine, which then fires by itself.
    Load(Item),
    SwitchOn(Item),
    /// Carry a machine from the shed to its place.
    SetUp(Item),
    /// Carry a shield to where it helps.
    Shield(Item),
    /// Hold up a room before it falls.
    SaveRoom,
    FixMachine,
    FixHole,
    FetchPlanks,
    Hide,
    Gloat,
    /// Lie down on the lawn for a while.
    Rest,
    /// Run after something that landed on the lawn.
    Fetch,
    /// Go to the door, where somebody rings.
    Answer,
    /// Throw a rock beside animals that came over the fence.
    ScareAnimals,
    /// Walk up and down, for want of anything better.
    Stroll,
}

/// What matters for the choice.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Facts<'a> {
    /// Attacks are allowed.
    pub may_attack: bool,
    pub has_targets: bool,
    pub sees_foe: bool,
    pub foe_is_fair: bool,
    /// Tools that work now and can be paid.
    pub tools: &'a [Item],
    /// What their machines need now, and how much they want to do it.
    pub errands: &'a [(Wish, f32)],
    /// A shield that stands in the wrong place.
    pub shield: Option<Item>,
    pub cracking_room: bool,
    /// How much they like the machines that they brought, if one is broken.
    pub broken_machine: Option<f32>,
    pub hole: bool,
    pub planks: bool,
    pub shaken: bool,
    pub proud: bool,
    pub tired: bool,
    /// Something lies on the lawn.
    pub toy: bool,
    pub doorbell: bool,
    /// Animals of the player are doing harm in sight.
    pub animals: bool,
    /// How far the neighbour is behind, from 0 to 1.
    pub losing: f32,
}

/// Scores differ by up to this much from one choice to the next, so nobody can predict them all.
const WHIM: f32 = 0.2;
/// Taken off for doing the same thing twice in a row.
const BORED: f32 = 0.1;

/// The most wanted thing that is possible now.
pub(crate) fn choose(
    facts: Facts<'_>,
    who: &Character,
    last: Option<Wish>,
    rng: &mut Rng,
) -> Option<Wish> {
    let f = facts;
    let attack = f.may_attack && f.has_targets;
    let repairs = who.repair_pause.is_some();
    let options = [
        (
            Wish::RockAtHouse,
            attack && who.likes_rocks > 0.0,
            who.likes_rocks,
        ),
        (
            Wish::RockAtFoe,
            f.may_attack && f.sees_foe && f.foe_is_fair && who.likes_rocks > 0.0,
            who.likes_rocks + 0.15,
        ),
        (Wish::SaveRoom, repairs && f.cracking_room, 1.6),
        (
            Wish::FixMachine,
            f.broken_machine.is_some(),
            f.broken_machine.unwrap_or(0.0),
        ),
        (
            Wish::FixHole,
            repairs && f.hole && f.planks,
            0.5 + 0.2 * f.losing,
        ),
        (Wish::FetchPlanks, repairs && f.hole && !f.planks, 0.45),
        (Wish::Hide, f.shaken, 1.5),
        (Wish::Gloat, f.proud, 1.3),
        (Wish::Rest, f.tired, 2.0),
        (Wish::Fetch, f.toy, 1.4),
        (Wish::Answer, f.doorbell, 1.0),
        (Wish::ScareAnimals, f.animals && who.likes_rocks > 0.0, 1.0),
        (Wish::Stroll, f.may_attack, 0.0),
    ];
    let shield = f.shield.map(|item| {
        let like = who.likes(item);
        (Wish::Shield(item), like > 0.0, like + 0.3 * f.losing)
    });
    let tools = f.tools.iter().map(|&item| {
        let like = who.likes(item);
        // Calls are the way back into a fight that goes badly.
        let hurry = if item.way() == Way::Phone {
            0.2 * f.losing
        } else {
            0.0
        };
        (Wish::Use(item), attack && like > 0.0, like + hurry)
    });
    let errands = f.errands.iter().map(|&(wish, score)| {
        let possible = f.may_attack || matches!(wish, Wish::Gather(_) | Wish::SetUp(_));
        (wish, possible, score)
    });
    options
        .into_iter()
        .chain(errands)
        .chain(tools)
        .chain(shield)
        .filter(|&(_, possible, _)| possible)
        .map(|(wish, _, score)| {
            let again = last == Some(wish) && !matches!(wish, Wish::Gather(_));
            let bored = if again { BORED } else { 0.0 };
            (wish, score - bored + WHIM * rng.unit())
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(wish, _)| wish)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALM: Facts<'static> = Facts {
        may_attack: true,
        has_targets: true,
        sees_foe: true,
        foe_is_fair: true,
        tools: &[Item::Gnomes, Item::Plane],
        errands: &[],
        shield: None,
        cracking_room: false,
        broken_machine: None,
        hole: true,
        planks: true,
        shaken: false,
        proud: false,
        tired: false,
        toy: false,
        doorbell: false,
        animals: false,
        losing: 0.3,
    };

    fn choices(facts: Facts, who: &Character) -> Vec<Option<Wish>> {
        let mut rng = Rng::new(3);
        (0..200)
            .map(|_| choose(facts, who, None, &mut rng))
            .collect()
    }

    #[test]
    fn a_falling_room_comes_before_any_attack() {
        let facts = Facts {
            cracking_room: true,
            ..CALM
        };
        let all = choices(facts, &Character::pensioner());
        let saved = all.iter().filter(|c| **c == Some(Wish::SaveRoom)).count();
        assert!(saved > 150, "saved the room only {saved} times of 200");
    }

    #[test]
    fn nothing_happens_when_nothing_is_possible() {
        let all = choices(Facts::default(), &Character::pensioner());
        assert!(all.iter().all(Option::is_none));
    }

    #[test]
    fn before_the_first_attack_they_only_gather() {
        let errands = [
            (Wish::Load(Item::Catapult), 1.2),
            (Wish::Gather(Supply::Stones), 1.0),
        ];
        let facts = Facts {
            may_attack: false,
            errands: &errands,
            ..Facts::default()
        };
        let all = choices(facts, &Character::pensioner());
        let gather = Some(Wish::Gather(Supply::Stones));
        assert!(all.iter().all(|wish| *wish == gather));
    }

    #[test]
    fn someone_who_never_repairs_never_repairs() {
        let who = Character {
            repair_pause: None,
            ..Character::pensioner()
        };
        let facts = Facts {
            cracking_room: true,
            may_attack: false,
            ..CALM
        };
        assert!(choices(facts, &who).iter().all(Option::is_none));
    }

    #[test]
    fn everybody_prefers_the_favourite_tool() {
        let who = Character {
            likes: &[("plane", 1.0), ("gnomes", 0.7)],
            ..Character::millionaire()
        };
        let all = choices(CALM, &who);
        let count = |wish| all.iter().filter(|c| **c == Some(wish)).count();
        assert!(count(Wish::Use(Item::Plane)) > 2 * count(Wish::Use(Item::Gnomes)));
        assert_eq!(count(Wish::RockAtHouse) + count(Wish::RockAtFoe), 0);
    }
}
