//! Every word the player can read, so a translation has one place to start.

use crate::controls::{Binding, GameAction};
use crate::fight::percent;
use crate::guide::{Height, Side, Way};
use crate::screens::{Ending, HouseReport, Mode, Notice, Question};
use crate::settings::{Page, Slider, Toggle};
use std::collections::BTreeMap;
use wars_gear::shop::{Lock, Offer, OfferState};
use wars_levels::{GoodsKind, Improvement};

pub mod arsenal;
pub mod family;
pub mod fight;

/// Name of the game.
pub const GAME: &str = "Neighbor Wars";
/// Under the title.
pub const TAGLINE: &str = "Good neighbours throw back.";

#[expect(missing_docs, reason = "each is the text of one button")]
pub mod button {
    pub const PLAY: &str = "Pick a house";
    pub const FREE_PLAY: &str = "Free play";
    pub const FIGHT: &str = "Start the fight";
    pub const SHOP: &str = "Shop";
    pub const SETTINGS: &str = "Settings";
    pub const BACK: &str = "Back";
    pub const RESUME: &str = "Back to the fight";
    pub const RESTART: &str = "Start again";
    pub const LEAVE: &str = "Leave this fight";
    pub const TRY_AGAIN: &str = "Try again";
    pub const FLATTEN_AGAIN: &str = "Fight again";
    pub const OTHER_HOUSE: &str = "Pick another house";
    pub const RESET_CONTROLS: &str = "Put the default keys back";
    pub const RESET_PROGRESS: &str = "Forget all my progress";
    pub const UNDERSTOOD: &str = "Got it";
}

#[expect(missing_docs, reason = "each is a heading or label")]
pub mod heading {
    pub const HOUSES: &str = "Pick a house to flatten";
    pub const NEXT: &str = "Next";
    pub const ANY_HOUSE: &str = "Free play: pick any house";
    pub const PAUSED: &str = "Tea break";
    pub const PAUSED_NOTE: &str = "The neighbour has put the rocks down too. Very fair.";
    pub const SETTINGS: &str = "Settings";
    pub const CONTROLS_NOTE: &str = "Escape always pauses. That one is not for sale.";
    pub const SHOP: &str = "The toolshed sale";
    pub const SHOP_NOTE: &str = "What you buy is yours for good";
    pub const COINS: &str = "Coins";
    pub const THEIR_HOUSE: &str = "Their house";
    pub const YOUR_HOUSE: &str = "Your house";
    pub const KEPT: &str = "Coins from the damage";
    pub const PRIZE: &str = "Coins for the win";
    pub const IN_THE_JAR: &str = "Coins in the jar";
    pub const FLATTENED: &str = "Flattened";
    pub const LOCKED: &str = "Locked";
    pub const ON: &str = "On";
    pub const OFF: &str = "Off";
    pub const LISTENING: &str = "Press a key";
    pub const KEY_REFUSED: &str = "The browser keeps that key";
}

/// Keys the player may use, by `KeyboardEvent.code`, and what a US keyboard
/// prints on them.
///
/// Keys that aren't here can't be bound. Escape is missing because it always
/// pauses, and Ctrl, Alt and the system key because together with a held
/// movement key they reach the browser: Ctrl+W would close the game.
pub const KEYS: &[(&str, &str)] = &[
    ("KeyA", "A"),
    ("KeyB", "B"),
    ("KeyC", "C"),
    ("KeyD", "D"),
    ("KeyE", "E"),
    ("KeyF", "F"),
    ("KeyG", "G"),
    ("KeyH", "H"),
    ("KeyI", "I"),
    ("KeyJ", "J"),
    ("KeyK", "K"),
    ("KeyL", "L"),
    ("KeyM", "M"),
    ("KeyN", "N"),
    ("KeyO", "O"),
    ("KeyP", "P"),
    ("KeyQ", "Q"),
    ("KeyR", "R"),
    ("KeyS", "S"),
    ("KeyT", "T"),
    ("KeyU", "U"),
    ("KeyV", "V"),
    ("KeyW", "W"),
    ("KeyX", "X"),
    ("KeyY", "Y"),
    ("KeyZ", "Z"),
    ("Digit1", "1"),
    ("Digit2", "2"),
    ("Digit3", "3"),
    ("Digit4", "4"),
    ("Digit5", "5"),
    ("Digit6", "6"),
    ("Digit7", "7"),
    ("Digit8", "8"),
    ("Digit9", "9"),
    ("Digit0", "0"),
    ("Backquote", "`"),
    ("Minus", "-"),
    ("Equal", "="),
    ("BracketLeft", "["),
    ("BracketRight", "]"),
    ("Backslash", "\\"),
    ("IntlBackslash", "<"),
    ("Semicolon", ";"),
    ("Quote", "'"),
    ("Comma", ","),
    ("Period", "."),
    ("Slash", "/"),
    ("Space", "Space"),
    ("Tab", "Tab"),
    ("Enter", "Enter"),
    ("Backspace", "Backspace"),
    ("CapsLock", "Caps Lock"),
    ("ShiftLeft", "Left Shift"),
    ("ShiftRight", "Right Shift"),
    ("ArrowUp", "Up arrow"),
    ("ArrowDown", "Down arrow"),
    ("ArrowLeft", "Left arrow"),
    ("ArrowRight", "Right arrow"),
    ("Insert", "Insert"),
    ("Delete", "Delete"),
    ("Home", "Home"),
    ("End", "End"),
    ("PageUp", "Page Up"),
    ("PageDown", "Page Down"),
    ("Numpad0", "Num 0"),
    ("Numpad1", "Num 1"),
    ("Numpad2", "Num 2"),
    ("Numpad3", "Num 3"),
    ("Numpad4", "Num 4"),
    ("Numpad5", "Num 5"),
    ("Numpad6", "Num 6"),
    ("Numpad7", "Num 7"),
    ("Numpad8", "Num 8"),
    ("Numpad9", "Num 9"),
    ("NumpadAdd", "Num +"),
    ("NumpadSubtract", "Num -"),
    ("NumpadMultiply", "Num *"),
    ("NumpadDivide", "Num /"),
    ("NumpadDecimal", "Num ."),
    ("NumpadEnter", "Num Enter"),
];

/// Mouse buttons by `MouseEvent.button`.
pub const MOUSE_BUTTONS: [&str; 5] = [
    "Left mouse",
    "Middle mouse",
    "Right mouse",
    "Mouse back",
    "Mouse forward",
];

/// What the player's own keyboard prints on each key, by `KeyboardEvent.code`.
pub type KeyLayout = BTreeMap<String, String>;

/// Name of a key or button, as printed on the player's keyboard if known.
pub fn binding(binding: Binding, layout: &KeyLayout) -> String {
    let code = match binding {
        Binding::Mouse(button) => {
            let name = MOUSE_BUTTONS.get(usize::from(button)).copied();
            return name.unwrap_or_default().to_owned();
        }
        Binding::Key(code) => code,
    };
    if let Some(printed) = layout.get(code) {
        return printed.to_uppercase();
    }
    let known = KEYS.iter().find(|(known, _)| *known == code);
    known.map_or(code, |(_, label)| label).to_owned()
}

/// Name of an action on the settings screen.
pub fn game_action(action: GameAction) -> &'static str {
    match action {
        GameAction::Forward => "Walk forward",
        GameAction::Back => "Walk back",
        GameAction::Left => "Step left",
        GameAction::Right => "Step right",
        GameAction::Jump => "Jump",
        GameAction::Use => "Throw, shoot or call",
        GameAction::Interact => "Use, repair or take",
        GameAction::Grandpa => "Ask grandpa",
        GameAction::Son => "Ask your son",
        GameAction::Tool1 => "Tool 1: rocks",
        GameAction::Tool2 => "Tool 2",
        GameAction::Tool3 => "Tool 3",
        GameAction::Tool4 => "Tool 4",
        GameAction::Tool5 => "Tool 5",
        GameAction::Tool6 => "Tool 6",
        GameAction::Tool7 => "Tool 7",
        GameAction::Tool8 => "Tool 8",
        GameAction::Tool9 => "Tool 9",
        GameAction::Tool10 => "Tool 10",
        GameAction::Arsenal => "Open the arsenal",
        GameAction::Garden => "Back to the garden",
    }
}

/// Name of a page of the settings.
pub fn page(page: Page) -> &'static str {
    match page {
        Page::Sound => "Sound",
        Page::Comfort => "Mouse and comfort",
        Page::Keys => "Keys",
        Page::Game => "Game",
    }
}

/// Name of a slider.
pub fn slider(slider: Slider) -> &'static str {
    match slider {
        Slider::MasterVolume => "Everything",
        Slider::MusicVolume => "Music",
        Slider::EffectsVolume => "Throwing and crashing",
        Slider::MouseSensitivity => "Mouse speed",
        Slider::TextSize => "Text size",
    }
}

/// Name of a toggle.
pub fn toggle(toggle: Toggle) -> &'static str {
    match toggle {
        Toggle::InvertLook => "Mouse up looks down",
        Toggle::ReduceShake => "Less shaking",
        Toggle::ReduceFlashing => "Less flashing",
        Toggle::Hints => "Hints for new players",
        Toggle::Captions => "Warning sounds as text",
    }
}

/// Under the button that opens the street.
pub const PLAY_NOTE: &str = "Ten neighbours, one after the other. Earn coins and buy tools.";
/// Under the button of free play.
pub const FREE_PLAY_NOTE: &str = "Any house and every tool, for free. No coins.";
/// Under the button of the settings.
pub const SETTINGS_NOTE: &str = "Sound, mouse, keys and text size.";

/// How many houses the player has beaten.
pub fn flattened(down: usize, all: usize) -> String {
    format!("{down} of {all} flattened")
}

/// What beating the next house pays.
pub fn win(coins: u32) -> String {
    format!("Win {coins}")
}

/// The best result against a house.
pub fn best_result(percent: u8) -> String {
    format!("Best: {percent}% down")
}

/// In free play, where the coins are otherwise.
pub const ALL_YOURS: &str = "Every tool is yours, and calls are free";

/// The rocks, which nobody has to buy.
pub const ROCKS: &str = "Rocks";

/// Heading before a fight.
pub fn next_door(who: &str) -> String {
    format!("Next door: {who}")
}

/// What the neighbour likes to use.
pub fn favourite(tool: &str) -> String {
    format!("Loves this: {tool}")
}

/// The hint at a weak point.
pub fn hint(hint: &str) -> String {
    format!("People say: \u{201c}{hint}.\u{201d}")
}

/// What beating the neighbour pays.
pub fn prize(coins: u32) -> String {
    format!("Win {coins} coins, and keep what the damage earns")
}

/// How good the player's tool is.
pub fn level(offer: &Offer<'_>) -> String {
    match offer.level {
        0 => "Not yours yet".to_owned(),
        1 if offer.goods.improvements.is_empty() => "Yours".to_owned(),
        1 => "Yours, not improved yet".to_owned(),
        level if usize::from(level) > offer.goods.improvements.len() => {
            "Yours, as good as it gets".to_owned()
        }
        level => format!(
            "Yours, improved {} of {} times",
            level - 1,
            offer.goods.improvements.len()
        ),
    }
}

/// What the player can do about something in the shop, also on the button that buys it.
pub fn offer(offer: &Offer<'_>) -> String {
    match offer.state {
        OfferState::ForSale { price } if offer.level == 0 => format!("Buy for {price}"),
        OfferState::ForSale { price } => format!("Improve for {price}"),
        OfferState::TooExpensive { price, missing } => format!("Costs {price}, {missing} short"),
        OfferState::Finished => "Nothing left to improve".to_owned(),
        OfferState::Locked(lock) => self::lock(lock),
    }
}

/// How many goods of a shelf the player can pay for.
pub fn can_buy(count: usize) -> String {
    format!("{count} you can buy now")
}

/// "Dog owner" with a small letter, but not "TV fan".
fn in_a_sentence(who: &str) -> String {
    let mut letters = who.chars();
    match letters.next() {
        Some(first) if !letters.as_str().starts_with(char::is_uppercase) => {
            first.to_lowercase().chain(letters).collect()
        }
        _ => who.to_owned(),
    }
}

/// What the player has to do to see something in the shop.
pub fn lock(lock: Lock<'_>) -> String {
    match lock {
        Lock::Beat(neighbour) => format!("Beat the {}", in_a_sentence(&neighbour.who)),
        Lock::BeatMore(1) => "Beat 1 more neighbour".to_owned(),
        Lock::BeatMore(more) => format!("Beat {more} more neighbours"),
    }
}

/// What the next improvement changes.
pub fn improvement(kind: GoodsKind, now: Improvement, next: Improvement) -> String {
    let less = |now: f32, next: f32| ((1.0 - next / now.max(0.01)) * 100.0).round() as u32;
    let mut news = Vec::new();
    if next.wait < now.wait {
        let percent = less(now.wait, next.wait);
        news.push(match kind {
            GoodsKind::Call => format!("Comes {percent}% sooner"),
            GoodsKind::Family => format!("Rests {percent}% less"),
            _ => format!("Ready {percent}% sooner"),
        });
    }
    if next.health > now.health {
        let more = next.health - now.health;
        news.push(if kind == GoodsKind::Shield {
            format!("Takes {more} more hits")
        } else {
            format!("Takes {more} more rocks to break")
        });
    }
    if next.call_price < now.call_price {
        let percent = less(now.call_price, next.call_price);
        news.push(format!("Calls cost {percent}% less"));
    }
    if next.amount > now.amount {
        news.push(format!("{} more each time", next.amount - now.amount));
    }
    format!("Next: {}", news.join(", ").to_lowercase())
}

/// What a win brought into the shop.
pub fn news(names: &[String]) -> String {
    format!("New in the shop: {}", names.join(", "))
}

/// While a house is built.
pub fn loading(house: &str) -> String {
    format!("Building the {} twice", house.to_lowercase())
}

/// Where a sound comes from.
pub fn side(side: Side) -> &'static str {
    match side {
        Side::Ahead => "ahead",
        Side::Right => "right",
        Side::Behind => "behind",
        Side::Left => "left",
    }
}

/// The distance under the arrow of a hint.
pub fn way(way: Way) -> String {
    let metres = way.metres;
    match way.height {
        Height::Below => format!("{metres} m, down"),
        Height::Level => format!("{metres} m"),
        Height::Above => format!("{metres} m, up"),
        Height::StraightUp => format!("{metres} m, straight up"),
        Height::StraightDown => format!("{metres} m, straight down"),
    }
}

/// What a question dialog says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialog {
    /// The question.
    pub title: String,
    /// What it means.
    pub body: String,
    /// The button that does it.
    pub yes: &'static str,
    /// The button that doesn't.
    pub no: &'static str,
}

/// The wording of a question. `key` is the key both actions want.
pub fn question(question: Question, key: &str) -> Dialog {
    let dialog = |title: &str, body: &str, yes, no| Dialog {
        title: title.to_owned(),
        body: body.to_owned(),
        yes,
        no,
    };
    match question {
        Question::Restart => dialog(
            "Put both houses back up?",
            "The fight starts from the beginning. You earn nothing for this one.",
            "Start again",
            "Fight on",
        ),
        Question::Leave => dialog(
            "Make peace already?",
            "You earn nothing for this fight.",
            "Leave this fight",
            "Fight on",
        ),
        Question::ResetProgress => dialog(
            "Forget everything?",
            "Coins and flattened houses all go. There is no way back.",
            "Forget my progress",
            "Keep my progress",
        ),
        Question::SwapKeys { action, owner } => {
            let (action, owner) = (game_action(action), game_action(owner));
            Dialog {
                title: format!("{key} is taken"),
                body: format!(
                    "It does \u{201c}{owner}\u{201d}. Swap it with \u{201c}{action}\u{201d}?"
                ),
                yes: "Swap the two keys",
                no: "Leave the keys alone",
            }
        }
    }
}

/// Title and text of a notice.
pub fn notice(notice: Notice) -> (&'static str, &'static str) {
    match notice {
        Notice::CannotSave => (
            "This browser won't save",
            "You can play, but closing the page forgets it all. A private window or \
             blocked site data is the usual reason.",
        ),
        Notice::NewerSave => (
            "This save is from the future",
            "A newer version of the game wrote it. It is safe, but this version can't \
             read it, and won't save over it.",
        ),
        Notice::BackupRestored => (
            "We dug up your older save",
            "The latest one was damaged, so this is the one before it. The last thing \
             you did may be missing.",
        ),
        Notice::SaveLost => (
            "Your save is beyond repair",
            "Neither copy could be read, so you start fresh. Sorry about that.",
        ),
    }
}

/// Headline and story of a result.
pub fn result(report: &HouseReport, mode: Mode) -> (&'static str, String) {
    let house = &report.house;
    match report.ending {
        Ending::Won if report.last => (
            "The street is yours",
            format!(
                "{house} was the last one standing. Every neighbour waves a white tea towel now. \
                 Nobody was hurt."
            ),
        ),
        Ending::Won if report.yours < 0.005 => (
            "Not a scratch",
            format!("{house} lies flat, and yours has all its tiles. Nobody was hurt."),
        ),
        Ending::Won => (
            "The war is yours",
            format!("{house} had enough of standing. Nobody was hurt, only surprised."),
        ),
        Ending::Lost => (
            "Your house gave up",
            match mode {
                Mode::Street => {
                    "The neighbour is sweeping the garden and whistling. Nobody was hurt. Your \
                     coins are still yours."
                }
                Mode::Free => {
                    "The neighbour is sweeping the garden and whistling. Nobody was hurt."
                }
            }
            .to_owned(),
        ),
    }
}

/// Fallen part of a house on the result screen.
pub fn result_percent(destroyed: f32) -> String {
    format!("{}% down", percent(destroyed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_shows_what_the_players_keyboard_prints() {
        let layout = KeyLayout::from([("KeyQ".to_owned(), "a".to_owned())]);
        assert_eq!(binding(Binding::Key("KeyQ"), &layout), "A");
    }

    #[test]
    fn every_improvement_in_the_shop_says_what_it_changes() {
        let campaign = wars_levels::campaign().unwrap();
        for goods in &campaign.stock.goods {
            let mut now = Improvement::NONE;
            for next in &goods.improvements {
                let words = improvement(goods.kind, now, *next);
                assert!(words.len() > "Next: ".len(), "{}", goods.id);
                now = *next;
            }
        }
    }

    #[test]
    fn a_neighbour_fits_into_a_sentence() {
        assert_eq!(in_a_sentence("Dog owner"), "dog owner");
        assert_eq!(in_a_sentence("TV fan"), "TV fan");
        assert_eq!(in_a_sentence(""), "");
    }

    #[test]
    fn improvement_counts_from_what_the_player_has() {
        let now = Improvement {
            wait: 0.8,
            ..Improvement::NONE
        };
        let next = Improvement {
            wait: 0.6,
            health: 3,
            ..now
        };
        assert_eq!(
            improvement(GoodsKind::Machine, now, next),
            "Next: ready 25% sooner, takes 3 more rocks to break"
        );
    }

    #[test]
    fn key_falls_back_to_the_us_label() {
        let layout = KeyLayout::new();
        assert_eq!(binding(Binding::Key("ShiftLeft"), &layout), "Left Shift");
    }
}
