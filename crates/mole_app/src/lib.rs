//! The browser page: start-up, frame loop and the wiring between the game crates.
//!
//! [`Level`] is one house while it is played, and [`View`] draws it. The page ties them to the
//! browser, the menus and the sound.

pub mod career;
mod controls;
mod guards;
mod level;
#[cfg(target_arch = "wasm32")]
mod menus;
#[cfg(target_arch = "wasm32")]
mod page;
mod view;

pub use controls::{Controls, Intent};
pub use guards::Guards;
pub use level::Level;
pub use view::View;
