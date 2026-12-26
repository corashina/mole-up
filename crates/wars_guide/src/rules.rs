//! When each hint is wanted and when it has done its job.

use wars_sim::Vector;
use wars_tools::Item;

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
        // Walking goes first. Whoever throws from where they stand still hears about the rest.
        Lesson::Walk | Lesson::Throw => true,
        Lesson::Damage => can_throw,
        Lesson::Fix => can_throw && facts.catapult_broken,
        Lesson::Planks => can_throw && facts.hole.is_some() && facts.planks > 0,
        Lesson::Pile => facts.just(Deed::LackedPlanks),
        Lesson::Stones => {
            let needs_some = facts.loaded == 0 && facts.stones == 0 && facts.stone.is_some();
            lessons.knows(Lesson::Damage) && facts.has_catapult && needs_some
        }
        Lesson::Load => {
            lessons.knows(Lesson::Damage)
                && facts.has_catapult
                && !facts.catapult_broken
                && facts.stones > 0
        }
        // The second large tool can wait until the first one has been used.
        Lesson::Phone => {
            // Without a catapult there is no first one.
            (lessons.knows(Lesson::Load) || lessons.knows(Lesson::Damage) && !facts.has_catapult)
                && facts.plane_key.is_some()
                && facts.coins >= facts.plane_price
                && !facts.plane
        }
        Lesson::Ask => can_throw && facts.family_key.is_some(),
        Lesson::Chores => lessons.knows(Lesson::Ask) && facts.family_key.is_some(),
        // One tool has a card of its own.
        Lesson::Tools => lessons.knows(Lesson::Damage) && facts.tools > 1,
        Lesson::Block => can_throw && facts.has_trampoline,
        // These wait until somebody wants to know.
        Lesson::Catch => facts.chosen == Some(Item::ButterflyNet),
        Lesson::Pull => facts.chosen == Some(Item::Rug),
        Lesson::Cook => facts.chosen == Some(Item::Barbecue),
        Lesson::Party => facts.chosen == Some(Item::PartySpeaker),
    }
}

/// The player has done what the card asks for.
pub fn is_done(lesson: Lesson, facts: &Facts) -> bool {
    match lesson {
        Lesson::Dodge => !facts.in_danger,
        Lesson::Stuck => facts.just(Deed::WentHome),
        Lesson::Prop => facts.just(Deed::Propped),
        Lesson::Walk => facts.turned > TURNED && facts.walked > WALKED,
        Lesson::Throw => facts.just(Deed::HitHouse),
        Lesson::Fix => facts.just(Deed::Fixed),
        Lesson::Planks => facts.just(Deed::Nailed),
        Lesson::Pile => facts.just(Deed::TookPlanks),
        Lesson::Stones => facts.just(Deed::PickedUpStone),
        Lesson::Load => facts.just(Deed::Loaded),
        Lesson::Phone => facts.just(Deed::Called),
        Lesson::Ask => facts.just(Deed::AskedFamily),
        Lesson::Tools => facts.just(Deed::OpenedTools),
        // News is not done but read.
        Lesson::Hit
        | Lesson::Damage
        | Lesson::Chores
        | Lesson::Block
        | Lesson::Catch
        | Lesson::Pull
        | Lesson::Cook
        | Lesson::Party => false,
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
        Lesson::Fix => facts.catapult_broken,
        Lesson::Planks => facts.hole.is_some() && facts.planks > 0,
        Lesson::Stones => facts.stone.is_some(),
        Lesson::Load => facts.stones > 0 && !facts.catapult_broken,
        Lesson::Phone => facts.coins >= facts.plane_price,
        _ => true,
    }
}

/// A more urgent card takes the place of a less urgent one.
pub fn urgency(lesson: Lesson) -> u8 {
    match lesson {
        Lesson::Dodge => 4,
        Lesson::Hit | Lesson::Stuck => 3,
        Lesson::Prop => 2,
        Lesson::Pile => 1,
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
            | Lesson::Stones
            | Lesson::Load
            | Lesson::Phone
            | Lesson::Ask
            | Lesson::Tools
    )
}

/// Where the arrow of a card points, if it has one.
pub fn goal(lesson: Lesson, facts: &Facts) -> Option<Vector> {
    match lesson {
        Lesson::Throw | Lesson::Phone | Lesson::Ask => Some(facts.their_house),
        Lesson::Load | Lesson::Fix => Some(facts.catapult),
        Lesson::Stones => facts.stone,
        Lesson::Pile => Some(facts.pile),
        Lesson::Planks => facts.hole,
        Lesson::Prop => facts.cracking,
        // An arrow would point at the danger, and people run where arrows point.
        Lesson::Dodge
        | Lesson::Hit
        | Lesson::Stuck
        | Lesson::Walk
        | Lesson::Damage
        | Lesson::Chores
        | Lesson::Block
        | Lesson::Catch
        | Lesson::Pull
        | Lesson::Cook
        | Lesson::Party
        | Lesson::Tools => None,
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
