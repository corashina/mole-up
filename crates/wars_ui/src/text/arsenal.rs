//! The words of the arsenal.

use crate::arsenal::{Cell, CellState, Group};
use crate::controls::GameAction;
use crate::fight::{Place, Readiness};

/// Above everything that there is, before a fight and during one.
pub const TITLE: &str = "Your arsenal";
/// Before the player has looked at a tool.
pub const LOOK: &str = "Point at a tool to see what it does.";
/// Next to the button that closes the arsenal.
pub const CLOSE: &str = "Back to the fight";
/// Under [`TITLE`] during a fight.
pub const WAITING: &str = "The fight waits.";

/// Heading of the choice of the sky.
pub const SKY: &str = "Sky";
/// Leaves each house its own sky.
pub const USUAL_SKY: &str = "As usual";
/// The houses whose skies can be chosen, and what each sky is called.
pub const SKIES: [(&str, &str); 10] = [
    ("garden_shed", "Fresh morning"),
    ("holiday_cabin", "Golden evening"),
    ("brick_cottage", "Rainbow"),
    ("bungalow", "Hot noon"),
    ("beach_house", "Pink sunset"),
    ("garden_villa", "Peach sunrise"),
    ("town_house", "Blue dusk"),
    ("farmhouse", "Red and gold"),
    ("glass_villa", "Northern lights"),
    ("grand_mansion", "Moonlit night"),
];

/// The name of the sky over the house with this id.
pub fn sky(house: &str) -> &'static str {
    let named = SKIES.iter().find(|(id, _)| *id == house);
    named.map_or("", |(_, name)| name)
}

/// What rocks do.
pub const ROCKS_ABOUT: &str = "Knock a hole where they hit. They also break machines and shoo animals away. You never run out.";
/// How to throw them.
pub const ROCKS_HOW: &str = "Hold {use} to throw farther, then let go.";
/// What planks do.
pub const PLANKS_ABOUT: &str = "Close a hole in your wall, or hold up a room that cracks. New ones lie on the pile in your garden.";
/// How to use them.
pub const PLANKS_HOW: &str = "Stand in front of the damage and hold {act}.";

/// The actions whose keys a text can name, and what stands for them there.
pub const KEYS: [(&str, GameAction); 4] = [
    ("{use}", GameAction::Use),
    ("{act}", GameAction::Interact),
    ("{grandpa}", GameAction::Grandpa),
    ("{son}", GameAction::Son),
];

/// Puts the player's own keys into a text. They come in the order of [`KEYS`].
pub fn with_keys(text: &str, keys: &[String; KEYS.len()]) -> String {
    let places = KEYS.iter().zip(keys);
    places.fold(text.to_owned(), |text, ((place, _), key)| {
        text.replace(place, &key_in_a_sentence(key))
    })
}

/// "the left mouse button", but "E".
fn key_in_a_sentence(key: &str) -> String {
    match key.strip_suffix(" mouse") {
        Some(side) => format!("the {} mouse button", side.to_lowercase()),
        None => key.to_owned(),
    }
}

/// Heading of one of the three places.
pub fn place(place: Place) -> &'static str {
    match place {
        Place::Garden => "In your garden",
        Place::Hand => "In your hand",
        Place::Call => "On call",
    }
}

/// Under that heading.
pub fn place_note(place: Place) -> &'static str {
    match place {
        Place::Garden => "Walk up to them",
        Place::Hand => "Throw or hold them",
        Place::Call => "They come when you point",
    }
}

/// In a place without tools.
pub const NOTHING: &str = "Nothing yet. Look in the shop.";
/// Before the places for the tools that come along.
pub const ALONG: &str = "You take along";

/// Leads a player without tools to the shop.
pub const CHOOSE: &str = "Choose your tools";

/// Tells them why.
pub fn first_choice(coins: u32) -> String {
    format!("You have {coins} coins for your first tools. Rocks are always free.")
}

/// Name of a kind of tool.
pub fn group(group: Group) -> &'static str {
    match group {
        Group::Hand => "Hand tools",
        Group::Machines => "Machines",
        Group::Phone => "By phone",
        Group::Animals => "Animals",
        Group::Defence => "Defence",
        Group::Family => "Family",
    }
}

/// How many of the places are taken.
pub fn places(taken: usize, places: usize, only_machines: bool) -> String {
    let what = if only_machines { "machines" } else { "places" };
    format!("{taken} of {places} {what}")
}

/// What the player can do with a tool now.
pub fn state(state: &CellState) -> String {
    match state {
        CellState::Comes => "Comes along".to_owned(),
        CellState::Stays => "Stays at home".to_owned(),
        CellState::NoRoom => "No room. Leave something else at home first".to_owned(),
        CellState::Always => "Always comes along".to_owned(),
        CellState::Fight {
            readiness: Readiness::Ready | Readiness::Waiting(_),
            ammo: Some([loads, most]),
            ..
        } => format!("{loads} of {most} loads in it"),
        CellState::Fight {
            readiness,
            in_use,
            too_expensive,
            ..
        } => match readiness {
            Readiness::Broken => "Broken. Repair it first",
            Readiness::Empty => "Empty",
            Readiness::Off => "Switched off",
            Readiness::OnItsWay(seconds) => return format!("On its way, {seconds} s"),
            Readiness::Ready if *too_expensive => "Not enough coins",
            Readiness::Ready if *in_use => "In use",
            Readiness::Waiting(_) => "Still loading",
            Readiness::Ready => "Ready",
        }
        .to_owned(),
        CellState::Planks(count) => format!("You carry {count}"),
    }
}

/// Coins for each use.
pub fn price(coins: u32) -> String {
    format!("{coins} coins for each call")
}

/// A cell, for screen readers.
pub fn cell(cell: &Cell) -> String {
    format!("{}: {}", cell.name, state(&cell.state).to_lowercase())
}
