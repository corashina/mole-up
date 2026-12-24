//! Which key or mouse button does what.
//!
//! Keys are physical positions (`KeyboardEvent.code`), so WASD stays in place
//! on every keyboard layout. Escape always pauses and can't be bound.

use crate::text;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wars_core::Relative;

/// Browsers sometimes report one huge movement that no hand made. A real flick stays below this.
const LARGEST_JUMP_PIXELS: f32 = 500.0;

/// For an action that is newer than the save, when the player uses its button for something else.
const SPARE_KEYS: [&str; 4] = ["KeyQ", "Tab", "KeyZ", "KeyX"];

/// Something the player can do in a fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameAction {
    /// Walk forward.
    Forward,
    /// Walk backwards.
    Back,
    /// Step left.
    Left,
    /// Step right.
    Right,
    /// Jump.
    Jump,
    /// Throw, shoot or call with what is in the hand. Holding it gives a throw more power.
    Use,
    /// Use, repair or take what is within reach.
    Interact,
    /// Ask grandpa for what fits to the place that the player looks at.
    Grandpa,
    /// Ask the son for the same.
    Son,
    /// Take the first carried tool in the hand.
    Tool1,
    /// Take the second carried tool in the hand.
    Tool2,
    /// Take the third carried tool in the hand.
    Tool3,
    /// Take the fourth carried tool in the hand.
    Tool4,
    /// Take the fifth carried tool in the hand.
    Tool5,
    /// Take the sixth carried tool in the hand.
    Tool6,
    /// Take the seventh carried tool in the hand.
    Tool7,
    /// Take the eighth carried tool in the hand.
    Tool8,
    /// Take the ninth carried tool in the hand.
    Tool9,
    /// Take the tenth carried tool in the hand.
    Tool10,
    /// Open the arsenal, or close it again.
    Arsenal,
    /// Go back to the own garden, for a player who is stuck.
    Garden,
}

impl GameAction {
    /// Every action, in the order of the settings screen.
    pub const ALL: [Self; 21] = [
        Self::Forward,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Jump,
        Self::Use,
        Self::Interact,
        Self::Grandpa,
        Self::Son,
        Self::Tool1,
        Self::Tool2,
        Self::Tool3,
        Self::Tool4,
        Self::Tool5,
        Self::Tool6,
        Self::Tool7,
        Self::Tool8,
        Self::Tool9,
        Self::Tool10,
        Self::Arsenal,
        Self::Garden,
    ];

    /// The action that asks one of the family for help.
    pub fn ask(who: Relative) -> Self {
        match who {
            Relative::Grandpa => Self::Grandpa,
            Relative::Son => Self::Son,
        }
    }

    /// The actions that pick a carried tool, in the order of the number keys.
    pub const TOOLS: [Self; 10] = [
        Self::Tool1,
        Self::Tool2,
        Self::Tool3,
        Self::Tool4,
        Self::Tool5,
        Self::Tool6,
        Self::Tool7,
        Self::Tool8,
        Self::Tool9,
        Self::Tool10,
    ];

    /// Name in the save. Never change one, or players lose that binding.
    fn save_name(self) -> &'static str {
        match self {
            Self::Forward => "forward",
            Self::Back => "back",
            Self::Left => "left",
            Self::Right => "right",
            Self::Jump => "jump",
            Self::Use => "use",
            Self::Interact => "interact",
            Self::Grandpa => "grandpa",
            Self::Son => "son",
            Self::Tool1 => "tool1",
            Self::Tool2 => "tool2",
            Self::Tool3 => "tool3",
            Self::Tool4 => "tool4",
            Self::Tool5 => "tool5",
            Self::Tool6 => "tool6",
            Self::Tool7 => "tool7",
            Self::Tool8 => "tool8",
            Self::Tool9 => "tool9",
            Self::Tool10 => "tool10",
            Self::Arsenal => "arsenal",
            Self::Garden => "garden",
        }
    }
}

/// A key or mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding {
    /// A `KeyboardEvent.code`.
    Key(&'static str),
    /// A `MouseEvent.button`.
    Mouse(u8),
}

impl Binding {
    /// The binding for a key, or `None` if the game can't have that key.
    pub fn key(code: &str) -> Option<Self> {
        let (code, _) = text::KEYS.iter().find(|(known, _)| *known == code)?;
        Some(Self::Key(code))
    }

    /// The binding for a mouse button, if it is one we can name.
    pub fn mouse(button: i16) -> Option<Self> {
        let button = u8::try_from(button).ok()?;
        (usize::from(button) < text::MOUSE_BUTTONS.len()).then_some(Self::Mouse(button))
    }

    fn from_save(text: &str) -> Option<Self> {
        match text.strip_prefix("Mouse") {
            Some(button) => Self::mouse(button.parse().ok()?),
            None => Self::key(text),
        }
    }

    fn to_save(self) -> String {
        match self {
            Self::Key(code) => code.to_owned(),
            Self::Mouse(button) => format!("Mouse{button}"),
        }
    }
}

/// The binding of every action. No two actions ever share one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "BTreeMap<String, String>", into = "BTreeMap<String, String>")]
pub struct Controls([Binding; GameAction::ALL.len()]);

impl Default for Controls {
    fn default() -> Self {
        Self([
            Binding::Key("KeyW"),
            Binding::Key("KeyS"),
            Binding::Key("KeyA"),
            Binding::Key("KeyD"),
            Binding::Key("Space"),
            Binding::Mouse(0),
            Binding::Key("KeyE"),
            Binding::Key("KeyF"),
            Binding::Key("KeyG"),
            Binding::Key("Digit1"),
            Binding::Key("Digit2"),
            Binding::Key("Digit3"),
            Binding::Key("Digit4"),
            Binding::Key("Digit5"),
            Binding::Key("Digit6"),
            Binding::Key("Digit7"),
            Binding::Key("Digit8"),
            Binding::Key("Digit9"),
            Binding::Key("Digit0"),
            Binding::Mouse(2),
            Binding::Key("KeyR"),
        ])
    }
}

impl Controls {
    /// What an action is bound to.
    pub fn binding(&self, action: GameAction) -> Binding {
        self.0[action as usize]
    }

    /// The action a key or button triggers.
    pub fn action(&self, binding: Binding) -> Option<GameAction> {
        GameAction::ALL
            .into_iter()
            .find(|&action| self.binding(action) == binding)
    }

    /// Binds an action, unless another action already uses the binding. Then
    /// nothing changes and that action comes back, so the player can be offered
    /// a [`swap`](Self::swap).
    pub fn rebind(&mut self, action: GameAction, binding: Binding) -> Result<(), GameAction> {
        match self.action(binding) {
            Some(other) if other != action => Err(other),
            _ => {
                self.0[action as usize] = binding;
                Ok(())
            }
        }
    }

    /// Exchanges the bindings of two actions.
    pub fn swap(&mut self, a: GameAction, b: GameAction) {
        self.0.swap(a as usize, b as usize);
    }

    /// Whether another action has the same binding.
    fn is_shared(&self, action: GameAction) -> bool {
        let same = |other: &GameAction| self.binding(*other) == self.binding(action);
        GameAction::ALL.iter().filter(|other| same(other)).count() > 1
    }

    fn has_duplicates(&self) -> bool {
        GameAction::ALL
            .into_iter()
            .any(|action| self.is_shared(action))
    }
}

/// Reads leniently: a binding we don't know keeps its default, so one odd entry
/// never costs the player the rest of the settings.
impl From<BTreeMap<String, String>> for Controls {
    fn from(saved: BTreeMap<String, String>) -> Self {
        let mut controls = Self::default();
        for action in GameAction::ALL {
            let binding = saved
                .get(action.save_name())
                .and_then(|text| Binding::from_save(text));
            if let Some(binding) = binding {
                controls.0[action as usize] = binding;
            }
        }
        // An action that is newer than the save must not cost the player their own keys.
        for action in GameAction::ALL {
            let is_new = !saved.contains_key(action.save_name());
            if is_new && controls.is_shared(action) {
                let mut spare = SPARE_KEYS.map(Binding::Key).into_iter();
                if let Some(key) = spare.find(|&key| controls.action(key).is_none()) {
                    controls.0[action as usize] = key;
                }
            }
        }
        if controls.has_duplicates() {
            return Self::default();
        }
        controls
    }
}

impl From<Controls> for BTreeMap<String, String> {
    fn from(controls: Controls) -> Self {
        GameAction::ALL
            .into_iter()
            .map(|action| {
                let binding = controls.binding(action).to_save();
                (action.save_name().to_owned(), binding)
            })
            .collect()
    }
}

/// What the player is doing right now with keys and mouse.
#[derive(Debug, Clone, Default)]
pub struct PlayInput {
    held: [bool; GameAction::ALL.len()],
    pressed: [bool; GameAction::ALL.len()],
    look_pixels: [f32; 2],
}

impl PlayInput {
    /// A key or button went down.
    pub fn press(&mut self, action: GameAction) {
        self.held[action as usize] = true;
        self.pressed[action as usize] = true;
    }

    /// A key or button came back up.
    pub fn release(&mut self, action: GameAction) {
        self.held[action as usize] = false;
    }

    /// The mouse moved.
    pub fn look(&mut self, right: f32, down: f32) {
        let limit = |pixels: f32| pixels.clamp(-LARGEST_JUMP_PIXELS, LARGEST_JUMP_PIXELS);
        self.look_pixels[0] += limit(right);
        self.look_pixels[1] += limit(down);
    }

    /// Forgets everything, for a pause or a new fight.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Whether an action is held down.
    pub fn held(&self, action: GameAction) -> bool {
        self.held[action as usize]
    }

    /// Whether an action was pressed since the last call. A quick tap between
    /// two frames still counts.
    pub fn take_pressed(&mut self, action: GameAction) -> bool {
        std::mem::take(&mut self.pressed[action as usize])
    }

    /// Mouse movement since the last call, in pixels right and down.
    pub fn take_look(&mut self) -> [f32; 2] {
        std::mem::take(&mut self.look_pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_bindings_do_not_clash() {
        assert!(!Controls::default().has_duplicates());
    }

    #[test]
    fn free_key_is_bound() {
        let mut controls = Controls::default();
        assert_eq!(
            controls.rebind(GameAction::Interact, Binding::Key("KeyC")),
            Ok(())
        );
        assert_eq!(
            controls.action(Binding::Key("KeyC")),
            Some(GameAction::Interact)
        );
    }

    #[test]
    fn taken_key_names_its_owner_and_changes_nothing() {
        let mut controls = Controls::default();
        let result = controls.rebind(GameAction::Interact, Binding::Key("KeyR"));
        assert_eq!(result, Err(GameAction::Garden));
        assert_eq!(controls, Controls::default());
    }

    #[test]
    fn pressing_the_same_key_again_is_no_conflict() {
        let mut controls = Controls::default();
        assert_eq!(
            controls.rebind(GameAction::Interact, Binding::Key("KeyE")),
            Ok(())
        );
    }

    #[test]
    fn swap_leaves_both_actions_bound() {
        let mut controls = Controls::default();
        controls.swap(GameAction::Interact, GameAction::Use);
        assert_eq!(controls.binding(GameAction::Interact), Binding::Mouse(0));
        assert_eq!(controls.binding(GameAction::Use), Binding::Key("KeyE"));
    }

    #[test]
    fn escape_cannot_be_bound() {
        assert_eq!(Binding::key("Escape"), None);
    }

    #[test]
    fn control_key_cannot_be_bound() {
        // Ctrl with W held to walk would close the tab.
        assert_eq!(Binding::key("ControlLeft"), None);
    }

    #[test]
    fn bindings_survive_saving() {
        let mut controls = Controls::default();
        controls.swap(GameAction::Jump, GameAction::Use);
        let text = serde_json::to_string(&controls).unwrap();
        assert_eq!(serde_json::from_str::<Controls>(&text).unwrap(), controls);
    }

    #[test]
    fn unknown_saved_key_falls_back_to_the_default() {
        let saved = r#"{"interact":"KeyZZZ","garden":"Tab"}"#;
        let controls: Controls = serde_json::from_str(saved).unwrap();
        assert_eq!(controls.binding(GameAction::Interact), Binding::Key("KeyE"));
        assert_eq!(controls.binding(GameAction::Garden), Binding::Key("Tab"));
    }

    #[test]
    fn a_new_action_leaves_the_players_own_keys_alone() {
        let saved = r#"{"use":"Mouse2","jump":"KeyQ"}"#;
        let controls: Controls = serde_json::from_str(saved).unwrap();
        assert_eq!(controls.binding(GameAction::Use), Binding::Mouse(2));
        assert_eq!(controls.binding(GameAction::Jump), Binding::Key("KeyQ"));
        assert_eq!(controls.binding(GameAction::Arsenal), Binding::Key("Tab"));
    }

    #[test]
    fn saved_clash_resets_the_controls() {
        let saved = r#"{"interact":"KeyW","forward":"KeyW"}"#;
        let controls: Controls = serde_json::from_str(saved).unwrap();
        assert_eq!(controls, Controls::default());
    }

    #[test]
    fn quick_tap_is_still_seen_once() {
        let mut input = PlayInput::default();
        input.press(GameAction::Interact);
        input.release(GameAction::Interact);
        assert!(input.take_pressed(GameAction::Interact));
        assert!(!input.take_pressed(GameAction::Interact));
    }

    #[test]
    fn false_jump_of_the_mouse_is_cut_short() {
        let mut input = PlayInput::default();
        input.look(-9000.0, 40.0);
        assert_eq!(input.take_look(), [-LARGEST_JUMP_PIXELS, 40.0]);
    }
}
