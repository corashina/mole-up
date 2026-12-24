//! What the player keeps: coins, tools and results, what the shop does with them, and saving them
//! safely.
//!
//! Nothing here knows about a browser or a screen.
#![warn(missing_docs)]

pub mod free;
pub mod progress;
pub mod save;
pub mod shop;

pub use free::FreePlay;
pub use progress::Progress;
pub use shop::Shop;
