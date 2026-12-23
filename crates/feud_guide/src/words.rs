//! Every word of the hints.
//!
//! Short, plain, and true: a test compares them with the numbers of the game where it can.

use feud_ui::GameAction::{self, Back, Forward, Garden, Left, Right};
use feud_ui::guide::Word::{self, Key, Say};

use crate::Lesson;

const FIRE: GameAction = GameAction::Use;
const USE: GameAction = GameAction::Interact;
const PHONE: GameAction = GameAction::Tool2;

/// Title and text of a card.
pub fn of(lesson: Lesson) -> (&'static str, &'static [Word]) {
    match lesson {
        Lesson::Walk => (
            "Good morning, neighbour",
            &[
                Say("Move the mouse to look around. Walk with"),
                Key(Forward),
                Key(Left),
                Key(Back),
                Key(Right),
            ],
        ),
        Lesson::Throw => (
            "Throw a rock at their house",
            &[
                Say("Look a little above it. Hold"),
                Key(FIRE),
                Say("and let go. A longer hold flies farther."),
            ],
        ),
        Lesson::Damage => (
            "That is a start",
            &[Say(
                "The two houses at the top show the damage. The one that loses 70% first has lost.",
            )],
        ),
        Lesson::Dodge => ("Look out!", &[Say("Something heavy lands here. Run!")]),
        Lesson::Hit => (
            "Ouch",
            &[Say(
                "You sit for 3 seconds. After that, nothing knocks you over for 3 seconds.",
            )],
        ),
        Lesson::Catapult => (
            "The catapult",
            &[
                Say("It breaks more than a rock. Stand next to it and press"),
                Key(USE),
            ],
        ),
        Lesson::Shoot => (
            "Aim and shoot",
            &[
                Say("Turn to aim. Hold"),
                Key(FIRE),
                Say("to pull, and let go. A longer pull flies farther."),
            ],
        ),
        Lesson::LetGo => (
            "Now it loads for a while",
            &[
                Say("Press"),
                Key(USE),
                Say("to let go. You need free hands for rocks, planks and the phone."),
            ],
        ),
        Lesson::Phone => (
            "Call a plane",
            &[
                Say("Press"),
                Key(PHONE),
                Say("and look at their roof. Call for 100 coins with"),
                Key(FIRE),
            ],
        ),
        Lesson::Planks => (
            "A hole in your house",
            &[
                Say("Stand in front of it and hold"),
                Key(USE),
                Say("for 2 seconds to nail planks over it."),
            ],
        ),
        Lesson::Pile => (
            "No planks left",
            &[
                Say("New ones lie on the pile in your garden. Take them with"),
                Key(USE),
            ],
        ),
        Lesson::Stuck => (
            "Stuck?",
            &[
                Say("Press"),
                Key(Garden),
                Say("to climb out. It takes you back to your garden, whenever you like."),
            ],
        ),
        Lesson::Prop => (
            "A room is about to fall",
            &[
                Say("Go there and hold"),
                Key(USE),
                Say("for 1.5 seconds to put a support under it."),
            ],
        ),
        Lesson::Fix => (
            "Your catapult is broken",
            &[
                Say("Stand next to it and hold"),
                Key(USE),
                Say("for 4 seconds to repair it."),
            ],
        ),
    }
}

/// Whether a card only tells something. The others ask for something and stay until it is done.
pub fn is_news(lesson: Lesson) -> bool {
    matches!(lesson, Lesson::Damage | Lesson::Hit)
}

/// Enough to read a card twice while doing something else.
pub fn reading_seconds(lesson: Lesson) -> f32 {
    let (title, words) = of(lesson);
    let count = |text: &str| text.split_whitespace().count();
    let words: usize = words
        .iter()
        .map(|word| match word {
            Say(text) => count(text),
            Key(_) => 1,
        })
        .sum();
    2.0 + 0.35 * (count(title) + words) as f32
}

#[cfg(test)]
mod tests {
    use feud_sim::{Intent, Owner, STEP, Sim, Vector};
    use feud_tools::{CALL_PRICE, Job, JobKind};

    use super::*;

    fn says(lesson: Lesson, text: &str) -> bool {
        let (_, words) = of(lesson);
        words
            .iter()
            .any(|word| matches!(word, Say(said) if said.contains(text)))
    }

    #[test]
    fn cards_are_short() {
        for lesson in Lesson::ALL {
            let seconds = reading_seconds(lesson);
            assert!(seconds < 9.5, "{lesson:?} takes {seconds} s to read");
        }
        assert!(reading_seconds(Lesson::Dodge) < 5.0);
    }

    #[test]
    fn prices_and_shares_are_true() {
        let rules = feud_levels::campaign().expect("the levels load").rules;
        let share = format!("{:.0}%", rules.win_share * 100.0);
        assert!(says(Lesson::Damage, &share));
        assert!(says(Lesson::Phone, &format!("{CALL_PRICE} coins")));
    }

    #[test]
    fn repairs_take_as_long_as_the_cards_say() {
        for (lesson, kind) in [
            (Lesson::Planks, JobKind::Hole),
            (Lesson::Prop, JobKind::Cracking),
            (Lesson::Fix, JobKind::Machine),
        ] {
            let job = Job {
                id: 0,
                owner: Owner::You,
                kind,
                at: Vector::ZERO,
                out: Vector::Y,
            };
            let seconds = format!("{} seconds", job.seconds());
            assert!(says(lesson, &seconds), "{lesson:?} is not {seconds}");
        }
    }

    #[test]
    fn a_knock_lasts_as_long_as_the_card_says() {
        let campaign = feud_levels::campaign().expect("the levels load");
        let mut sim = Sim::new([&campaign.houses[0]; 2], &campaign.rules);
        sim.explode(sim.person().feet, 0.5, 0.1);
        sim.step(&Intent::default());
        let (down, safe) = (sim.down(Owner::You), sim.safe(Owner::You));
        assert!(down > 0.0, "the bang knocks you over");
        for seconds in [down, safe] {
            assert!((seconds - 3.0).abs() < 2.0 * STEP, "{seconds}");
        }
        assert!(says(Lesson::Hit, "sit for 3 seconds"));
        assert!(says(Lesson::Hit, "over for 3 seconds"));
    }
}
