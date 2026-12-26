//! The words about the player's tools, before a fight and during one.

use super::{family, fight};
use crate::arsenal::{Cell, CellState};
use crate::controls::GameAction;
use crate::family::Task;
use crate::fight::{Readiness, ToolValues};
use wars_levels::{GoodsKind, Role};

/// The window over a fight that waits.
pub const TITLE: &str = "Tools";
/// The button that closes it.
pub const CLOSE: &str = "Back to the fight";
/// The screen before a fight.
pub const READY: &str = "Get ready";
/// Above the tools that come along.
pub const ALONG: &str = "You take along";
/// In free play, above what comes along and has no key.
pub const ALSO: &str = "Also with you";
/// Above the tools that stay.
pub const AT_HOME: &str = "Still at home";
/// The button for a tool that stays.
pub const TAKE: &str = "Take along";
/// The button for a tool that comes along.
pub const LEAVE: &str = "Leave at home";
/// Instead of a tool, for a player who has none.
pub const NO_TOOLS: &str = "Only rocks so far";
/// Leads a player without tools to the shop, when they can pay for something.
pub const CHOOSE: &str = "Choose your tools";
/// Under [`NO_TOOLS`], when they can't.
pub const EARN_FIRST: &str =
    "You always have rocks. Damage to their house earns coins for the shop.";

/// Under [`NO_TOOLS`], when the player can pay for something.
pub fn first_choice(coins: u32) -> String {
    format!("You have {coins} coins for your first tools. Rocks are always free.")
}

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

/// What a tool is for.
pub fn role(role: Role) -> &'static str {
    match role {
        Role::Attack => "Attack",
        Role::Defence => "Defence",
        Role::Support => "Support",
    }
}

/// What a tool is for, and what its owner has to know before they choose it.
pub fn line(tool: Role, kind: GoodsKind) -> String {
    let role = role(tool);
    match kind {
        GoodsKind::Machine => format!("{role}, large machine in your garden"),
        GoodsKind::Shield => format!("{role}, stands in your garden"),
        GoodsKind::Call => format!("{role}, each call costs coins"),
        GoodsKind::Hand | GoodsKind::Animal | GoodsKind::Family => role.to_owned(),
    }
}

/// How many of the places are taken.
pub fn places(taken: usize, places: usize, only_machines: bool) -> String {
    let what = if only_machines { " large machines" } else { "" };
    format!("{taken} of {places}{what}")
}

/// What the player can do with a thing now.
pub fn state(state: &CellState) -> String {
    match state {
        CellState::Comes => "Comes along".to_owned(),
        CellState::Stays => "Stays at home".to_owned(),
        CellState::NoPlace => "No place left".to_owned(),
        CellState::NoGarden => "Five large machines at most".to_owned(),
        CellState::Always => "Always comes along".to_owned(),
        CellState::Fight(tool) => in_a_fight(tool),
        CellState::Planks(count) => format!("You carry {count}"),
        CellState::Helps(task) => family::task(*task).to_owned(),
    }
}

fn in_a_fight(tool: &ToolValues) -> String {
    let words = match (tool.readiness, tool.ammo) {
        (Readiness::Broken, _) => "Broken. Repair it first",
        (Readiness::Off, _) => "Switched off",
        (Readiness::Empty, Some(ammo)) => return format!("Empty: {}", fight::ammo(ammo)),
        (Readiness::Empty, None) => "Empty",
        (Readiness::Ready | Readiness::Waiting(_), Some([loads, most])) => {
            return format!("{loads} of {most} loads in it");
        }
        (Readiness::OnItsWay(seconds), _) => return format!("On its way, {seconds} s"),
        (Readiness::Waiting(_), None) => "Still loading",
        (Readiness::Ready, None) if tool.too_expensive => {
            return format!("Costs {} coins. You don't have enough", tool.price);
        }
        (Readiness::Ready, None) if tool.price > 0 => {
            return format!("Costs {} coins", tool.price);
        }
        (Readiness::Ready, None) if tool.in_use => "In your hand",
        (Readiness::Ready, None) => "Ready",
    };
    words.to_owned()
}

/// Whether the player has to do something about it first.
pub fn is_trouble(state: &CellState) -> bool {
    match state {
        CellState::Fight(tool) => match tool.readiness {
            Readiness::Broken | Readiness::Empty | Readiness::Off => true,
            Readiness::Ready => tool.too_expensive,
            Readiness::Waiting(_) | Readiness::OnItsWay(_) => false,
        },
        CellState::Planks(count) => *count == 0,
        CellState::Helps(task) => *task == Task::Down,
        CellState::NoPlace | CellState::NoGarden => true,
        CellState::Comes | CellState::Stays | CellState::Always => false,
    }
}

/// A thing, for screen readers.
pub fn cell(cell: &Cell) -> String {
    format!("{}: {}", cell.name, state(&cell.state).to_lowercase())
}
