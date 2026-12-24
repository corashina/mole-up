//! The game's interface: menus, the display during a fight, settings and controls.
//!
//! The rules live in plain modules that know nothing about a browser and are
//! tested natively. On wasm32 the `dom` module draws them as HTML over whatever
//! canvas the game renders to, so any engine can sit underneath.
//!
//! The game keeps one `dom::Ui`, fills in a [`FightView`] each frame and
//! reacts to the [`screens::UiAction`]s it takes back.
#![warn(missing_docs)]

pub mod arsenal;
pub mod controls;
pub mod family;
pub mod fight;
pub mod guide;
pub mod navigation;
pub mod opening;
pub mod screens;
pub mod settings;
pub mod shelves;
pub mod text;

#[cfg(target_arch = "wasm32")]
pub mod dom;

pub use controls::GameAction;
pub use fight::FightView;
pub use screens::UiAction;
pub use settings::Settings;
