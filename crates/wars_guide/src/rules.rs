//! When each hint is wanted and when it has done its job.

use wars_sim::Vector;

use crate::facts::{Deed, Facts};
use crate::{Lesson, Lessons};

/// The player has turned and walked enough to know how.
const TURNED: f32 = 0.4;
const WALKED: f32 = 1.5;

/// A card goes up now if the player doesn't know this yet.
pub fn is_wanted(lesson: Lesson, facts: &Facts, lessons: &Lessons) -> bool {
    // The first throw comes before everything that can wait.
    let can_throw = lessons.knows(Lesson::Throw);
    match lesson {
        Lesson::Dodge => facts.in_danger,
        Lesson::Hit => facts.just(Deed::WasHit),
        Lesson::Stuck => facts.stuck,
        Lesson::Prop => facts.cracking.is_some(),
        Lesson::Shoot => facts.on_catapult,
        Lesson::LetGo => facts.on_catapult && lessons.knows(Lesson::Shoot),
        // Walking goes first. Whoever throws from where they stand still hears about the rest.
        Lesson::Walk | Lesson::Throw => true,
        Lesson::Damage => can_throw,
        Lesson::Fix => can_throw && facts.catapult_broken,
        Lesson::Planks => can_throw && facts.hole.is_some() && facts.planks > 0,
        Lesson::Pile => facts.just(Deed::LackedPlanks),
        Lesson::Catapult => {
            lessons.knows(Lesson::Damage) && facts.has_catapult && !facts.catapult_broken
        }
        // The second large tool can wait until the first one has been used.
        Lesson::Phone => {
            // Without a catapult there is no first one.
            (lessons.knows(Lesson::Shoot) || lessons.knows(Lesson::Damage) && !facts.has_catapult)
                && facts.has_plane
                && facts.coins >= facts.plane_price
                && !facts.plane
                && !facts.on_catapult
        }
    }
}

/// The player has done what the card asks for.
pub fn is_done(lesson: Lesson, facts: &Facts) -> bool {
    match lesson {
        Lesson::Dodge => !facts.in_danger,
        Lesson::Stuck => facts.just(Deed::WentHome),
        Lesson::Prop => facts.just(Deed::Propped),
        Lesson::Shoot => facts.just(Deed::Shot),
        Lesson::LetGo => facts.just(Deed::LetGo),
        Lesson::Walk => facts.turned > TURNED && facts.walked > WALKED,
        Lesson::Throw => facts.just(Deed::HitHouse),
        Lesson::Fix => facts.just(Deed::Fixed),
        Lesson::Planks => facts.just(Deed::Nailed),
        Lesson::Pile => facts.just(Deed::TookPlanks),
        Lesson::Catapult => facts.just(Deed::TookHold),
        Lesson::Phone => facts.just(Deed::Called),
        // News is not done but read.
        Lesson::Hit | Lesson::Damage => false,
    }
}

/// The player can do this without being told, and then no card is needed.
pub fn needs_no_card(lesson: Lesson, facts: &Facts) -> bool {
    // Nobody shows that they can step aside by never being in danger.
    lesson != Lesson::Dodge && is_done(lesson, facts)
}

/// A card that is up may stay.
pub fn still_wanted(lesson: Lesson, facts: &Facts) -> bool {
    match lesson {
        Lesson::Stuck => facts.stuck,
        Lesson::Prop => facts.cracking.is_some(),
        Lesson::Shoot | Lesson::LetGo => facts.on_catapult,
        Lesson::Fix => facts.catapult_broken,
        Lesson::Planks => facts.hole.is_some() && facts.planks > 0,
        Lesson::Catapult => !facts.catapult_broken,
        Lesson::Phone => facts.coins >= facts.plane_price && !facts.on_catapult,
        _ => true,
    }
}

/// A more urgent card takes the place of a less urgent one.
pub fn urgency(lesson: Lesson) -> u8 {
    match lesson {
        Lesson::Dodge => 4,
        Lesson::Hit | Lesson::Stuck => 3,
        Lesson::Prop => 2,
        Lesson::Shoot | Lesson::LetGo | Lesson::Pile => 1,
        _ => 0,
    }
}

/// Whether the player can do well without this for now. Such a card makes room for others after a
/// while and comes back later.
pub fn can_wait(lesson: Lesson) -> bool {
    matches!(
        lesson,
        Lesson::Walk
            | Lesson::Fix
            | Lesson::Planks
            | Lesson::Pile
            | Lesson::Catapult
            | Lesson::Phone
    )
}

/// Where the arrow of a card points, if it has one.
pub fn goal(lesson: Lesson, facts: &Facts) -> Option<Vector> {
    match lesson {
        Lesson::Throw | Lesson::Phone => Some(facts.their_house),
        Lesson::Catapult | Lesson::Fix => Some(facts.catapult),
        Lesson::Pile => Some(facts.pile),
        Lesson::Planks => facts.hole,
        Lesson::Prop => facts.cracking,
        // An arrow would point at the danger, and people run where arrows point.
        Lesson::Dodge
        | Lesson::Hit
        | Lesson::Stuck
        | Lesson::Shoot
        | Lesson::LetGo
        | Lesson::Walk
        | Lesson::Damage => None,
    }
}

#[cfg(test)]
mod tests {
    use wars_sim::Sim;

    use super::*;

    #[test]
    fn a_stuck_player_hears_of_the_way_out_before_anything_else() {
        let campaign = wars_levels::campaign().expect("the levels load");
        let mut facts = Facts::new(&Sim::new(campaign.pair(0), &campaign.rules));
        let lessons = Lessons::default();
        assert!(!is_wanted(Lesson::Stuck, &facts, &lessons));
        facts.stuck = true;
        let first = Lesson::ALL
            .into_iter()
            .find(|lesson| is_wanted(*lesson, &facts, &lessons));
        assert_eq!(first, Some(Lesson::Stuck));
        assert!(urgency(Lesson::Stuck) > urgency(Lesson::Prop));
    }
}
