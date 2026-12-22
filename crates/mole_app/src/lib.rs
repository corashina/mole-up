//! The browser page: start-up, frame loop and the wiring between the game crates.
//!
//! | File | What it does |
//! |---|---|
//! | `level` | One house: the simulation and everything that acts in it, step by step |
//! | `guards`, `dust` | Parts of a level |
//! | `handling` | How moving, digging and watching feel, and the run to an open hole |
//! | `playing` | A level with its sound, and what the displays show of it |
//! | `view` | Hands a level to the renderer |
//! | `controls`, `career` | What the player wants, and what they have won |
//! | `page` | The browser: start-up and the frame loop |
//! | `menus`, `speaker`, `state` | Parts of the page: menus, sound, and what tests can read |
//!
//! A new part gets a file of its own. Then the files that many people change, `level`, `playing`
//! and `page`, need only a line or two for it.

pub mod career;
mod controls;
mod dust;
mod guards;
mod handling;
mod level;
#[cfg(target_arch = "wasm32")]
mod menus;
#[cfg(target_arch = "wasm32")]
mod page;
mod playing;
#[cfg(target_arch = "wasm32")]
mod speaker;
#[cfg(target_arch = "wasm32")]
mod state;
mod view;

pub use controls::{Controls, Intent};
pub use dust::Dust;
pub use guards::Guards;
pub use handling::Handling;
pub use level::Level;
pub use playing::{Playing, Situation};
pub use view::View;
