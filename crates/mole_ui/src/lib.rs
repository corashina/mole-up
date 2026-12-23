//! The game's interface: menus, HUD, settings and controls.
//!
//! The rules live in plain modules that know nothing about a browser and are
//! tested natively. On wasm32 the `dom` module draws them as HTML over whatever
//! canvas the game renders to, so any engine can sit underneath.
//!
//! The game keeps one `dom::Ui`, fills in a [`hud::HudView`] each frame and
//! reacts to the [`screens::UiAction`]s it takes back.
#![warn(missing_docs)]

pub mod controls;
pub mod fight;
pub mod guide;
pub mod hud;
pub mod navigation;
pub mod screens;
pub mod settings;
pub mod text;

#[cfg(target_arch = "wasm32")]
pub mod dom;

pub use controls::GameAction;
pub use fight::FightView;
pub use hud::{AlertStage, Hint, HudView};
pub use screens::UiAction;
pub use settings::Settings;
