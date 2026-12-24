//! Every word of the hints.
//!
//! Short, plain, and true: a test compares them with the numbers of the game where it can.

use wars_ui::GameAction::{self, Back, Forward, Garden, Left, Right};
use wars_ui::guide::Word::{self, Key, Say};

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
        Lesson::Fetch => (
            "Your machines are in the shed",
            &[
                Say("They work in the front garden. Go to one and press"),
                Key(USE),
                Say("to carry it."),
            ],
        ),
        Lesson::SetUp => (
            "Bring it to the front garden",
            &[
                Say("Look over the fence at their house and press"),
                Key(USE),
                Say("to put it down."),
            ],
        ),
        Lesson::Front => (
            "Go to your front garden",
            &[Say(
                "Their house is behind the fence there. That is where you throw from.",
            )],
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
                "The two bars at the top show the damage. The one that loses 70% first has lost.",
            )],
        ),
        Lesson::Dodge => ("Look out!", &[Say("Something heavy lands here. Run!")]),
        Lesson::Hit => (
            "Ouch",
            &[Say(
                "You sit for 3 seconds. After that, nothing knocks you over for 3 seconds.",
            )],
        ),
        Lesson::Stones => (
            "Stones for the catapult",
            &[Say(
                "It breaks more than a rock. Walk over the stones in your garden to pick them up.",
            )],
        ),
        Lesson::Load => (
            "Load the catapult",
            &[
                Say("Stand next to it and press"),
                Key(USE),
                Say("It fires by itself until it is empty."),
            ],
        ),
        Lesson::Phone => (
            "Call a plane",
            &[
                Say("Press"),
                Key(PHONE),
                Say("and look at their roof. The price is on the phone. Call with"),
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
