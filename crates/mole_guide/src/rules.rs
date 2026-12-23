//! When each hint is wanted and when it has done its job.

use mole_guards::Mood;
use mole_sim::Vector;

use crate::facts::Facts;
use crate::{Lesson, Lessons};

/// The player has turned and walked enough to know how.
const TURNED: f32 = 0.4;
const WALKED: f32 = 1.5;
/// Deeper than this the mole is properly in the ground, in metres.
const IN_THE_GROUND: f32 = 0.8;
/// From this share on, the house has clearly begun to come down.
const COMING_DOWN: f32 = 0.1;
/// Creaks are easy to notice from this strain on.
const CREAKS: f32 = 0.3;
/// So far below the next footing, digging does nothing to the house, in metres.
pub const TOO_DEEP: f32 = 1.5;
/// Seconds that a mole may dig there before it hears about it.
const TOO_DEEP_SECONDS: f32 = 5.0;
/// Seconds in the ground without progress before the player gets help. Digging to a house takes
/// less.
const LOST_SECONDS: f32 = 14.0;
/// The same, anywhere, once a part of the house lies on the lawn.
const REST_SECONDS: f32 = 6.0;

/// A card goes up now if the player doesn't know this yet.
pub fn is_wanted(lesson: Lesson, facts: &Facts, lessons: &Lessons) -> bool {
    let after = |earlier| lessons.knows(earlier);
    match lesson {
        Lesson::Strike => facts.threatened.within(0.5),
        Lesson::Hit => facts.hit.within(0.5),
        Lesson::Watch => facts.must_get_out(),
        Lesson::Homeowner | Lesson::Dog | Lesson::Gardener | Lesson::PestController => {
            facts.met.contains(&lesson)
        }
        Lesson::Heard => facts.noticed.within(3.0) && facts.mood > Mood::Calm && facts.burrowed,
        Lesson::Seen => facts.mood == Mood::Hunting && facts.mole.y > 0.0,
        Lesson::Creaks => facts.strain >= CREAKS && facts.freed > 0 && facts.damage < COMING_DOWN,
        Lesson::Clay | Lesson::Sand | Lesson::Mud | Lesson::Gravel | Lesson::Rock => {
            // Bringing down the first house comes first.
            after(Lesson::Undermine) && facts.digs(lesson)
        }
        Lesson::Pipe => after(Lesson::Undermine) && facts.pipe.is_some(),
        Lesson::Cable => after(Lesson::Undermine) && facts.cable.is_some(),
        Lesson::Walk => true,
        Lesson::Dive => after(Lesson::Walk),
        Lesson::Climb => after(Lesson::Dive) && facts.deep > TOO_DEEP_SECONDS && !facts.won,
        Lesson::Approach => after(Lesson::Dive),
        Lesson::Undermine => after(Lesson::Approach),
        Lesson::Rest => {
            !facts.won
                && facts.damage >= COMING_DOWN
                && facts.idle > REST_SECONDS
                && facts.goal().is_some()
        }
        Lesson::Lost => {
            after(Lesson::Undermine)
                && facts.damage < COMING_DOWN
                && facts.astray > LOST_SECONDS
                && facts.goal().is_some()
        }
    }
}

/// The player has done what the card asks for.
pub fn is_done(lesson: Lesson, facts: &Facts) -> bool {
    match lesson {
        Lesson::Walk => facts.turned > TURNED && facts.walked > WALKED,
        Lesson::Dive => facts.burrowed && facts.mole.y < -IN_THE_GROUND,
        Lesson::Climb => facts.too_deep() < TOO_DEEP / 3.0,
        Lesson::Approach => facts.arrived,
        Lesson::Undermine => facts.damage >= COMING_DOWN,
        Lesson::Watch => facts.damage >= COMING_DOWN && facts.mole.y > 0.0,
        Lesson::Seen => facts.burrowed && facts.mole.y < -IN_THE_GROUND,
        Lesson::Pipe => facts.burst.within(0.5),
        Lesson::Cable => facts.cut.within(0.5),
        // News is not done but read.
        _ => false,
    }
}

/// The player can do this without being told, and then no card is needed.
pub fn needs_no_card(lesson: Lesson, facts: &Facts) -> bool {
    let first_steps = matches!(
        lesson,
        Lesson::Walk | Lesson::Dive | Lesson::Approach | Lesson::Undermine
    );
    first_steps && is_done(lesson, facts)
}

/// A card that is up may stay.
pub fn still_wanted(lesson: Lesson, facts: &Facts) -> bool {
    match lesson {
        // The strain comes and goes.
        Lesson::Watch => facts.danger.within(4.0) || facts.moving,
        // The house answers better than any card.
        Lesson::Creaks => facts.damage < COMING_DOWN,
        Lesson::Rest => !facts.won && facts.goal().is_some(),
        Lesson::Lost => facts.damage < COMING_DOWN && facts.goal().is_some(),
        _ => true,
    }
}

/// A more urgent card takes the place of a less urgent one.
pub fn urgency(lesson: Lesson) -> u8 {
    match lesson {
        Lesson::Hit => 4,
        Lesson::Strike | Lesson::Seen | Lesson::Watch => 3,
        // The mole is past them in a few seconds. Other news can wait.
        Lesson::Pipe | Lesson::Cable => 2,
        Lesson::Climb => 1,
        lesson if crate::words::is_news(lesson) => 1,
        _ => 0,
    }
}

/// Where the arrow of a card points, if it has one.
pub fn goal(lesson: Lesson, facts: &Facts) -> Option<Vector> {
    match lesson {
        Lesson::Climb
        | Lesson::Approach
        | Lesson::Undermine
        | Lesson::Creaks
        | Lesson::Rest
        | Lesson::Lost => facts.goal(),
        Lesson::Pipe => facts.pipe,
        Lesson::Cable => facts.cable,
        _ => None,
    }
}
