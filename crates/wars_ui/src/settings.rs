//! What the player can adjust. There are no graphics settings, on purpose.

use crate::controls::Controls;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wars_gear::save::SaveDocument;

/// Radians the view turns per pixel of mouse movement at 100% sensitivity.
const TURN_PER_PIXEL: f32 = 0.0023;

/// Everything the player can adjust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Volume of everything, in percent.
    pub master_volume: u16,
    /// Volume of the music, in percent.
    pub music_volume: u16,
    /// Volume of the sound effects, in percent.
    pub effects_volume: u16,
    /// Mouse speed, in percent.
    pub mouse_sensitivity: u16,
    /// Whether moving the mouse up looks down.
    pub invert_look: bool,
    /// Size of all text, in percent.
    pub text_size: u16,
    /// Whether to keep the camera and the interface from shaking.
    pub reduce_shake: bool,
    /// Whether to replace flashes with something calmer.
    pub reduce_flashing: bool,
    /// Whether to show hints to new players.
    pub hints: bool,
    /// Whether to put warning sounds into words.
    pub captions: bool,
    /// Keys and mouse buttons.
    pub controls: Controls,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            master_volume: 80,
            music_volume: 60,
            effects_volume: 100,
            mouse_sensitivity: 100,
            invert_look: false,
            text_size: 100,
            reduce_shake: false,
            reduce_flashing: false,
            hints: true,
            captions: false,
            controls: Controls::default(),
        }
    }
}

/// A setting with a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "each names a field of `Settings`")]
pub enum Slider {
    MasterVolume,
    MusicVolume,
    EffectsVolume,
    MouseSensitivity,
    TextSize,
}

impl Slider {
    /// Every slider.
    pub const ALL: [Self; 5] = [
        Self::MasterVolume,
        Self::MusicVolume,
        Self::EffectsVolume,
        Self::MouseSensitivity,
        Self::TextSize,
    ];

    /// Lowest value, highest value and step, in percent.
    pub fn range(self) -> (u16, u16, u16) {
        match self {
            Self::MasterVolume | Self::MusicVolume | Self::EffectsVolume => (0, 100, 5),
            Self::MouseSensitivity => (20, 300, 10),
            Self::TextSize => (100, 200, 10),
        }
    }
}

/// A page of the settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Page {
    #[default]
    Sound,
    Comfort,
    Keys,
    Game,
}

impl Page {
    /// Every page, in the order on the screen.
    pub const ALL: [Self; 4] = [Self::Sound, Self::Comfort, Self::Keys, Self::Game];
}

/// A setting that is on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "each names a field of `Settings`")]
pub enum Toggle {
    InvertLook,
    ReduceShake,
    ReduceFlashing,
    Hints,
    Captions,
}

impl Settings {
    /// The value of a slider.
    pub fn slider(&self, slider: Slider) -> u16 {
        match slider {
            Slider::MasterVolume => self.master_volume,
            Slider::MusicVolume => self.music_volume,
            Slider::EffectsVolume => self.effects_volume,
            Slider::MouseSensitivity => self.mouse_sensitivity,
            Slider::TextSize => self.text_size,
        }
    }

    /// Moves a slider, staying inside its range.
    pub fn set_slider(&mut self, slider: Slider, value: u16) {
        let (low, high, _) = slider.range();
        *match slider {
            Slider::MasterVolume => &mut self.master_volume,
            Slider::MusicVolume => &mut self.music_volume,
            Slider::EffectsVolume => &mut self.effects_volume,
            Slider::MouseSensitivity => &mut self.mouse_sensitivity,
            Slider::TextSize => &mut self.text_size,
        } = value.clamp(low, high);
    }

    /// Whether a toggle is on.
    pub fn toggle(&self, toggle: Toggle) -> bool {
        match toggle {
            Toggle::InvertLook => self.invert_look,
            Toggle::ReduceShake => self.reduce_shake,
            Toggle::ReduceFlashing => self.reduce_flashing,
            Toggle::Hints => self.hints,
            Toggle::Captions => self.captions,
        }
    }

    /// Turns a toggle on or off.
    pub fn flip(&mut self, toggle: Toggle) {
        let value = match toggle {
            Toggle::InvertLook => &mut self.invert_look,
            Toggle::ReduceShake => &mut self.reduce_shake,
            Toggle::ReduceFlashing => &mut self.reduce_flashing,
            Toggle::Hints => &mut self.hints,
            Toggle::Captions => &mut self.captions,
        };
        *value = !*value;
    }

    /// Turns mouse pixels (right, down) into radians to turn (right, up).
    pub fn look(&self, [right, down]: [f32; 2]) -> [f32; 2] {
        let turn = TURN_PER_PIXEL * f32::from(self.mouse_sensitivity) / 100.0;
        let up = if self.invert_look { down } else { -down };
        [right * turn, up * turn]
    }
}

impl SaveDocument for Settings {
    const KEY: &'static str = "neighbor-wars.settings";
    const OLD_KEYS: &'static [&'static str] = &["fence-feud.settings"];
    const VERSION: u64 = 2;

    fn migrate(from: u64, mut data: Value) -> Option<Value> {
        match from {
            // Sounds in words were on for everybody, whether they wanted them or not.
            1 => {
                data.as_object_mut()?.remove("captions");
                Some(data)
            }
            _ => None,
        }
    }

    fn repair(mut self) -> Self {
        for slider in Slider::ALL {
            self.set_slider(slider, self.slider(slider));
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wars_gear::save::{Loaded, MemoryStore, load, save};

    #[test]
    fn settings_survive_a_reload() {
        let mut settings = Settings::default();
        settings.set_slider(Slider::TextSize, 150);
        settings.flip(Toggle::InvertLook);
        let mut store = MemoryStore::default();
        save(&mut store, &settings).unwrap();
        assert_eq!(load(&store), Ok(Loaded::Latest(settings)));
    }

    #[test]
    fn older_settings_keep_everything_but_the_sounds_in_words() {
        let old = serde_json::json!({ "music_volume": 5, "captions": true });
        let new: Settings = serde_json::from_value(Settings::migrate(1, old).unwrap()).unwrap();
        assert_eq!((new.music_volume, new.captions), (5, false));
    }

    #[test]
    fn repair_brings_wild_values_back_into_range() {
        let mut store = MemoryStore::default();
        let wild = Settings {
            text_size: 9000,
            mouse_sensitivity: 0,
            ..Settings::default()
        };
        save(&mut store, &wild).unwrap();
        let Ok(Loaded::Latest(settings)) = load::<Settings>(&store) else {
            panic!("settings should load");
        };
        assert_eq!((settings.text_size, settings.mouse_sensitivity), (200, 20));
    }

    #[test]
    fn missing_settings_get_their_default() {
        let settings: Settings = serde_json::from_str(r#"{"music_volume":5}"#).unwrap();
        assert_eq!(
            settings,
            Settings {
                music_volume: 5,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn moving_the_mouse_up_looks_up_unless_inverted() {
        let mut settings = Settings::default();
        assert!(settings.look([0.0, -10.0])[1] > 0.0);
        settings.flip(Toggle::InvertLook);
        assert!(settings.look([0.0, -10.0])[1] < 0.0);
    }
}
