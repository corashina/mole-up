//! Every word of the hints.
//!
//! Short, plain, and true: a test compares them with the numbers of the game where it can.

use wars_ui::GameAction::{self, Back, Forward, Garden, Left, Right};
use wars_ui::guide::Word::{self, Key, Say};

use crate::Lesson;

const FIRE: GameAction = GameAction::Use;
const USE: GameAction = GameAction::Interact;

/// How to call a plane, for each key that it can have. The key depends on what else the player has
/// brought.
const CALLS: [[Word; 4]; GameAction::TOOLS.len()] = {
    let mut calls = [call(GameAction::Tool1); GameAction::TOOLS.len()];
    let mut key = 0;
    while key < calls.len() {
        calls[key] = call(GameAction::TOOLS[key]);
        key += 1;
    }
    calls
};

const fn call(phone: GameAction) -> [Word; 4] {
    [
        Say("Press"),
        Key(phone),
        Say("and look at their roof. The price is on the phone. Call with"),
        Key(FIRE),
    ]
}

const fn ask(relative: GameAction) -> [Word; 3] {
    [
        Say("Look at their house and press"),
        Key(relative),
        Say("They throw what you have in your hand, so you don't have to."),
    ]
}
const ASK_GRANDPA: [Word; 3] = ask(GameAction::Grandpa);
const ASK_SON: [Word; 3] = ask(GameAction::Son);

/// Title and text of a card. `plane` is the number of the key that takes the plane, and `relative`
/// is the key that asks one of the family.
pub fn of(lesson: Lesson, plane: usize, relative: GameAction) -> (&'static str, &'static [Word]) {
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
                "The bars at the top show what is left. At 70% down, a house has lost.",
            )],
        ),
        Lesson::Dodge => ("Look out!", &[Say("Something heavy lands here. Run!")]),
        Lesson::Hit => (
            "Ouch",
            &[Say(
                "You lie there for 3 seconds. After that, nothing knocks you over for 3 seconds.",
            )],
        ),
        Lesson::Stones => (
            "Stones for the catapult",
            &[Say(
                "Walk over stones in the garden, or bring something heavy from your house.",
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
        Lesson::Phone => ("Call a plane", CALLS.get(plane).unwrap_or(&CALLS[1])),
        Lesson::Ask => (
            "Your family helps",
            match relative {
                GameAction::Son => &ASK_SON,
                _ => &ASK_GRANDPA,
            },
        ),
        Lesson::Chores => (
            "They do more than that",
            &[Say(
                "Look at your own house, and they repair it. Look at your lawn, and they load your machines.",
            )],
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
    matches!(lesson, Lesson::Damage | Lesson::Hit | Lesson::Chores)
}

/// Enough to read a card twice while doing something else.
pub fn reading_seconds(lesson: Lesson) -> f32 {
    let (title, words) = of(lesson, 1, GameAction::Grandpa);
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
