//! Every word the player can read, so a translation has one place to start.

use crate::controls::{Binding, GameAction};
use crate::guide::{Height, Side, Way};
use crate::hud::{AlertStage, Hint, HudValues, Strain, percent};
use crate::screens::{Ending, HouseReport, Notice, Question};
use crate::settings::{Slider, Toggle};
use mole_gear::vibration::GuardKind;
use mole_gear::{Equipment, GearBalance};
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub mod fight;

/// Working title of the game.
pub const GAME: &str = "Mole Up";
/// Under the title.
pub const TAGLINE: &str = "Dig under the house. Let gravity do the rest.";

#[expect(missing_docs, reason = "each is the text of one button")]
pub mod button {
    pub const PLAY: &str = "Pick a house";
    pub const SHOP: &str = "Visit the shed shop";
    pub const SETTINGS: &str = "Settings";
    pub const BACK: &str = "Back";
    pub const START: &str = "Start digging";
    pub const RESUME: &str = "Keep digging";
    pub const RESTART: &str = "Restart this house";
    pub const LEAVE: &str = "Leave this house";
    pub const CASH_IN: &str = "Take the coins and go";
    pub const TRY_AGAIN: &str = "Try this house again";
    pub const FLATTEN_AGAIN: &str = "Flatten it again";
    pub const SPEND: &str = "Spend coins";
    pub const OTHER_HOUSE: &str = "Pick another house";
    pub const RESET_CONTROLS: &str = "Put the default keys back";
    pub const RESET_PROGRESS: &str = "Forget all my progress";
    pub const UNDERSTOOD: &str = "Got it";
    pub const FULLY_UPGRADED: &str = "Nothing left to buy";
}

#[expect(missing_docs, reason = "each is a heading or label")]
pub mod heading {
    pub const HOUSES: &str = "Pick a house to sink";
    pub const SHOP: &str = "The shed shop";
    pub const PAUSED: &str = "Holding still";
    pub const PAUSED_NOTE: &str = "The guards are frozen too. Very fair of them.";
    pub const SETTINGS: &str = "Settings";
    pub const SOUND: &str = "Sound";
    pub const COMFORT: &str = "Mouse and comfort";
    pub const HELP: &str = "Help";
    pub const CONTROLS: &str = "Keys";
    pub const CONTROLS_NOTE: &str = "Escape always pauses. That one is not for sale.";
    pub const START_OVER: &str = "Start over";
    pub const COINS: &str = "Coins";
    pub const COLLAPSED: &str = "Collapsed";
    pub const EARNED: &str = "Coins earned";
    pub const IN_THE_JAR: &str = "Coins in the jar";
    pub const FLATTENED: &str = "Flattened";
    pub const LOCKED: &str = "Locked";
    pub const ON: &str = "On";
    pub const OFF: &str = "Off";
    pub const LISTENING: &str = "Press a key";
    pub const KEY_REFUSED: &str = "The browser keeps that key";
    pub const MAP: &str = "Your tunnels so far";
    pub const FOOTSTEPS: &str = "Footsteps above";
    pub const WEAK_POINT: &str = "Weak point";
    pub const YOU: &str = "You";
    pub const SHALLOW: &str = "Shallow";
    pub const DEEP: &str = "Deep";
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
        GameAction::Up => "Jump or climb",
        GameAction::Surface => "Run to the nearest hole",
        GameAction::Dig => "Dig",
        GameAction::Sonar => "Sonar ping",
        GameAction::Map => "Open the map",
        GameAction::Charge => "Plant a charge",
    }
}

/// Name of a slider.
pub fn slider(slider: Slider) -> &'static str {
    match slider {
        Slider::MasterVolume => "Everything",
        Slider::MusicVolume => "Music",
        Slider::EffectsVolume => "Digging and crashing",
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

/// Name of a piece of equipment.
pub fn equipment(equipment: Equipment) -> &'static str {
    match equipment {
        Equipment::Claws => "Claws",
        Equipment::Sonar => "Sonar",
        Equipment::Map => "Map",
        Equipment::VibrationSensor => "Vibration sensor",
        Equipment::QuietPaws => "Quiet paws",
        Equipment::Explosives => "Explosives",
    }
}

/// One sentence about a piece of equipment.
pub fn equipment_description(equipment: Equipment) -> &'static str {
    match equipment {
        Equipment::Claws => "The digging end of the mole.",
        Equipment::Sonar => "Shouts at the soil and listens. So do the guards.",
        Equipment::Map => "Draws your tunnels and circles the weak spots.",
        Equipment::VibrationSensor => "Feels boots and paws on the lawn above.",
        Equipment::QuietPaws => "Slippers for burglars with six toes.",
        Equipment::Explosives => "For foundations that won't take a hint.",
    }
}

/// What buying the next level improves, in real numbers. `None` when there is
/// no next level.
pub fn next_level(balance: &GearBalance, equipment: Equipment, owned: u8) -> Option<String> {
    let next = usize::from(owned);
    let now = next.checked_sub(1);
    let mut line = Line::default();
    match equipment {
        Equipment::Claws => {
            let (new, old) = levels(&balance.claws, now, next)?;
            let faster = (new.pace() / old.map_or(1.0, |l| l.pace()) - 1.0) * 100.0;
            if faster >= 0.5 {
                line.add(format_args!("Digs {faster:.0}% faster"));
            }
            let wider = (new.tunnel_width / old.map_or(1.0, |l| l.tunnel_width) - 1.0) * 100.0;
            if wider >= 0.5 {
                line.add(format_args!("Tunnels {wider:.0}% wider"));
            }
            if old.is_none_or(|l| new.max_hardness > l.max_hardness) {
                line.add(format_args!("Breaks hardness {}", new.max_hardness));
            }
        }
        Equipment::Sonar => {
            let (new, old) = levels(&balance.sonar, now, next)?;
            if old.is_none_or(|l| l.range_m != new.range_m) {
                line.add(format_args!("Reaches {} m", number(new.range_m)));
            }
            if old.is_none_or(|l| l.cooldown_s != new.cooldown_s) {
                line.add(format_args!("Ready every {} s", number(new.cooldown_s)));
            }
            if old.is_none_or(|l| l.noise_radius_m != new.noise_radius_m) {
                let noise = number(new.noise_radius_m);
                line.add(format_args!("Heard {noise} m away"));
            }
            if new.shows_guards && old.is_none_or(|l| !l.shows_guards) {
                line.add(format_args!("Finds guards too"));
            }
        }
        Equipment::Map => {
            let (new, old) = levels(&balance.map, now, next)?;
            if old.is_none_or(|l| l.weak_point_range_m != new.weak_point_range_m) {
                let range = number(new.weak_point_range_m);
                line.add(format_args!("Spots weak points within {range} m"));
            }
            if new.shows_strain && old.is_none_or(|l| !l.shows_strain) {
                line.add(format_args!("Shows which are about to give"));
            }
        }
        Equipment::VibrationSensor => {
            let (new, old) = levels(&balance.vibration_sensor, now, next)?;
            if old.is_none_or(|l| l.range_m != new.range_m) {
                let range = number(new.range_m);
                line.add(format_args!("Feels steps within {range} m"));
            }
            if new.shows_direction && old.is_none_or(|l| !l.shows_direction) {
                line.add(format_args!("Points at them"));
            }
            if new.shows_guard && old.is_none_or(|l| !l.shows_guard) {
                line.add(format_args!("Knows a dog from a person"));
            }
        }
        Equipment::QuietPaws => {
            let (new, old) = levels(&balance.quiet_paws, now, next)?;
            let old_noise = old.map_or(1.0, |l| l.noise_multiplier);
            if old_noise > 0.0 {
                let quieter = (1.0 - new.noise_multiplier / old_noise) * 100.0;
                line.add(format_args!("Digging carries {quieter:.0}% less far"));
            }
        }
        Equipment::Explosives => {
            let (new, old) = levels(&balance.explosives, now, next)?;
            if old.is_none_or(|l| l.charges != new.charges) {
                let plural = if new.charges == 1 { "" } else { "s" };
                line.add(format_args!("{} charge{plural} per house", new.charges));
            }
            if old.is_none_or(|l| l.blast_radius_m != new.blast_radius_m) {
                let width = number(new.blast_radius_m * 2.0);
                line.add(format_args!("{width} m wide hole"));
            }
            if let Some(old) = old {
                let stronger = (new.power / old.power - 1.0) * 100.0;
                if stronger >= 0.5 {
                    line.add(format_args!("{stronger:.0}% more push"));
                }
            }
        }
    }
    Some(line.0)
}

fn levels<T>(levels: &[T], now: Option<usize>, next: usize) -> Option<(&T, Option<&T>)> {
    Some((levels.get(next)?, now.and_then(|now| levels.get(now))))
}

/// At most one decimal, and none when it is zero.
fn number(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

/// Short sentences, one after the other.
#[derive(Default)]
struct Line(String);

impl Line {
    fn add(&mut self, sentence: std::fmt::Arguments<'_>) {
        let gap = if self.0.is_empty() { "" } else { " " };
        // Writing to a String can't fail.
        let _ = write!(self.0, "{gap}{sentence}.");
    }
}

/// Text on the button that buys a level.
pub fn buy_button(owned: u8, price: u32) -> String {
    let verb = if owned == 0 { "Buy" } else { "Upgrade" };
    format!("{verb} for {price}")
}

/// Text on that button when the player can't pay.
pub fn too_expensive(price: u32, missing: u32) -> String {
    format!("Costs {price}, {missing} short")
}

/// The owned level, for people and for screen readers.
pub fn level(owned: u8, count: u8) -> String {
    if owned == 0 {
        return "Not yours yet".to_owned();
    }
    format!("Level {owned} of {count}")
}

/// The best result on a house.
pub fn best_result(percent: u8) -> String {
    format!("Best: {percent}% down")
}

/// Word for a stage of alertness.
pub fn stage(stage: AlertStage) -> &'static str {
    match stage {
        AlertStage::Calm => "Calm",
        AlertStage::Curious => "Curious",
        AlertStage::Alert => "Alert",
        AlertStage::Hunting => "Hunting",
    }
}

/// How the house, or what is left of it, is doing.
pub fn house_state(values: &HudValues) -> &'static str {
    match values.strain {
        _ if values.collapse_percent == 100 => "Nothing left",
        Strain::Solid if values.collapse_percent > 0 => "The rest holds",
        Strain::Solid => "Standing firm",
        Strain::Creaking => "Creaking",
        Strain::Cracking => "Cracking",
        Strain::Breaking => "About to go",
    }
}

/// Who is walking up there.
pub fn guard(guard: GuardKind) -> &'static str {
    match guard {
        GuardKind::Homeowner => "Owner",
        GuardKind::Dog => "Dog",
        GuardKind::Gardener => "Gardener",
        GuardKind::PestController => "Pest control",
    }
}

/// What the sonar found.
pub fn echo(kind: mole_gear::sonar::EchoKind) -> &'static str {
    use mole_gear::sonar::EchoKind;
    match kind {
        EchoKind::Pipe => "Pipe",
        EchoKind::Cable => "Cable",
        EchoKind::Foundation => "Foundation",
        EchoKind::Guard => "Guard",
    }
}

/// Depth of the mole.
pub fn depth(decimetres: u16) -> String {
    if decimetres == 0 {
        return "On the lawn".to_owned();
    }
    format!("{}.{} m deep", decimetres / 10, decimetres % 10)
}

/// How much has collapsed, and how much has to.
pub fn collapsed(percent: u8, target: u8) -> String {
    if percent >= target {
        return format!("{percent}% down");
    }
    format!("{percent}% of {target}% down")
}

/// While a house is built.
pub fn loading(house: &str) -> String {
    format!("Digging to the {}", house.to_lowercase())
}

/// Lives left, for screen readers.
pub fn lives(left: u8, of: u8) -> String {
    format!("{left} of {of} lives left")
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

/// The line at the bottom of the HUD.
pub fn hint(hint: Hint) -> String {
    match hint {
        Hint::SoilTooHard {
            needed_level: Some(level),
        } => format!("Too hard for these claws. Level {level} would do it."),
        Hint::SoilTooHard { needed_level: None } => {
            "No claws dig through this. Go around.".to_owned()
        }
        Hint::HouseFalling => "It is coming down. Get to the lawn and enjoy the view.".to_owned(),
        Hint::TargetReached => {
            "That is enough. Press Escape to cash in, or keep digging for more.".to_owned()
        }
        Hint::NothingLeft => "Nothing left to dig under. Press Escape to cash in.".to_owned(),
        Hint::ChargeTicking { seconds } => format!("Bang in {seconds}. Be elsewhere."),
        Hint::NotOwned(what) => {
            format!("{}: not yours yet. The shop can help.", equipment(what))
        }
        Hint::SonarNotReady => "The sonar is still catching its breath.".to_owned(),
        Hint::NoCharges => "Out of charges. Use your paws.".to_owned(),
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
            "Put the house back up?",
            "Your tunnels go too. Coins and equipment stay.",
            "Restart this house",
            "Keep my tunnels",
        ),
        Question::Leave => dialog(
            "Leave the house standing?",
            "You earn nothing for this attempt.",
            "Leave this house",
            "Stay here",
        ),
        Question::ResetProgress => dialog(
            "Forget everything?",
            "Coins, equipment and flattened houses all go. There is no way back.",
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
pub fn result(report: &HouseReport) -> (&'static str, String) {
    let HouseReport {
        house, collapsed, ..
    } = report;
    match report.ending {
        Ending::Won if *collapsed > 0.945 => (
            "Nothing left to see",
            format!(
                "{house}: gone. Neighbours enjoy the new view. Nobody was hurt, only surprised."
            ),
        ),
        Ending::Won => (
            "House lies down",
            format!("{house} was tired of standing. Experts blame soil. Nobody was hurt."),
        ),
        Ending::Caught => (
            "Thrown out",
            format!(
                "Three times is enough, says the owner. {house} goes back up. \
                 Your equipment is still yours."
            ),
        ),
    }
}

/// Collapsed part on the result screen.
pub fn result_percent(collapsed: f32) -> String {
    format!("{}%", percent(collapsed))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next(equipment: Equipment, owned: u8) -> Option<String> {
        next_level(&GearBalance::placeholder(), equipment, owned)
    }

    #[test]
    fn claws_compare_with_the_level_you_have() {
        // Against the level before, not against the starting claws.
        assert_eq!(
            next(Equipment::Claws, 2).as_deref(),
            Some("Digs 14% faster. Tunnels 9% wider. Breaks hardness 3.")
        );
    }

    #[test]
    fn first_sonar_lists_what_it_does() {
        assert_eq!(
            next(Equipment::Sonar, 0).as_deref(),
            Some("Reaches 8 m. Ready every 8 s. Heard 14 m away.")
        );
    }

    #[test]
    fn upgrade_only_mentions_what_changes() {
        // The noise stays at 14 m, so it isn't mentioned.
        assert_eq!(
            next(Equipment::Sonar, 1).as_deref(),
            Some("Reaches 12 m. Ready every 6 s. Finds guards too.")
        );
    }

    #[test]
    fn quiet_paws_compare_with_the_level_you_have() {
        assert_eq!(
            next(Equipment::QuietPaws, 1).as_deref(),
            Some("Digging carries 25% less far.")
        );
    }

    #[test]
    fn one_charge_is_singular() {
        assert_eq!(
            next(Equipment::Explosives, 0).as_deref(),
            Some("1 charge per house. 3 m wide hole.")
        );
    }

    #[test]
    fn last_level_has_nothing_to_add() {
        assert_eq!(next(Equipment::Map, 2), None);
    }

    #[test]
    fn every_level_for_sale_has_something_to_say() {
        let balance = GearBalance::placeholder();
        for equipment in Equipment::ALL {
            for owned in 0..balance.level_count(equipment) {
                let line = next(equipment, owned as u8).unwrap();
                assert!(!line.is_empty(), "{equipment:?} from {owned}");
            }
        }
    }

    #[test]
    fn key_shows_what_the_players_keyboard_prints() {
        let layout = KeyLayout::from([("KeyQ".to_owned(), "a".to_owned())]);
        assert_eq!(binding(Binding::Key("KeyQ"), &layout), "A");
    }

    #[test]
    fn key_falls_back_to_the_us_label() {
        let layout = KeyLayout::new();
        assert_eq!(binding(Binding::Key("ShiftLeft"), &layout), "Left Shift");
    }
}
