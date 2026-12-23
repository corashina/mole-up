//! Choosing what to do next, by scoring everything that is possible.

use crate::Character;
use crate::math::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Wish {
    RockAtHouse,
    RockAtFoe,
    Catapult,
    Phone,
    /// Hold up a room before it falls.
    SaveRoom,
    FixCatapult,
    FixHole,
    FetchPlanks,
    Hide,
    Gloat,
    /// Throw a rock beside animals that came over the fence.
    ScareAnimals,
    /// Let their own animals go.
    SendAnimals,
}

/// What matters for the choice.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Facts {
    /// Attacks are allowed.
    pub may_attack: bool,
    pub has_targets: bool,
    pub sees_foe: bool,
    pub foe_is_fair: bool,
    pub catapult_ready: bool,
    pub can_call: bool,
    pub plane_coming: bool,
    pub cracking_room: bool,
    pub broken_catapult: bool,
    pub hole: bool,
    pub planks: bool,
    pub shaken: bool,
    pub proud: bool,
    /// Animals of the player are doing harm in sight.
    pub animals: bool,
    /// Their own animals are at home, and there is something for them to do.
    pub can_send: bool,
    /// How far the neighbour is behind, from 0 to 1.
    pub losing: f32,
}

/// Scores differ by up to this much from one choice to the next, so nobody can predict them all.
const WHIM: f32 = 0.2;
/// Taken off for doing the same thing twice in a row.
const BORED: f32 = 0.1;

/// The most wanted thing that is possible now.
pub(crate) fn choose(
    facts: Facts,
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
        (
            Wish::Catapult,
            attack && f.catapult_ready && !f.plane_coming && who.likes_catapult > 0.0,
            who.likes_catapult,
        ),
        (
            Wish::Phone,
            attack && f.can_call && who.likes_phone > 0.0,
            who.likes_phone + 0.2 * f.losing,
        ),
        (Wish::SaveRoom, repairs && f.cracking_room, 1.6),
        (Wish::FixCatapult, f.broken_catapult, who.likes_catapult),
        (
            Wish::FixHole,
            repairs && f.hole && f.planks,
            0.5 + 0.2 * f.losing,
        ),
        (Wish::FetchPlanks, repairs && f.hole && !f.planks, 0.45),
        (Wish::Hide, f.shaken, 1.1),
        (Wish::Gloat, f.proud, 1.3),
        (Wish::ScareAnimals, f.animals, 1.0),
        (
            Wish::SendAnimals,
            attack && f.can_send && who.likes_animals > 0.0,
            who.likes_animals,
        ),
    ];
    options
        .into_iter()
        .filter(|&(_, possible, _)| possible)
        .map(|(wish, _, score)| {
            let bored = if last == Some(wish) { BORED } else { 0.0 };
            (wish, score - bored + WHIM * rng.unit())
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(wish, _)| wish)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALM: Facts = Facts {
        may_attack: true,
        has_targets: true,
        sees_foe: true,
        foe_is_fair: true,
        catapult_ready: true,
        can_call: true,
        plane_coming: false,
        cracking_room: false,
        broken_catapult: false,
        hole: true,
        planks: true,
        shaken: false,
        proud: false,
        animals: false,
        can_send: false,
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
    fn the_catapult_waits_while_a_plane_comes() {
        let facts = Facts {
            plane_coming: true,
            can_call: false,
            ..CALM
        };
        let all = choices(facts, &Character::pensioner());
        assert!(!all.contains(&Some(Wish::Catapult)));
    }
}
