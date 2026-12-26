//! The neighbour played by the computer.
//!
//! This crate knows nothing about drawing, physics or the browser. Once for every fixed step the
//! game describes the fight in a [`Scene`] and calls [`Rival::step`]. The answer goes straight
//! into [`wars_tools::Tools::step`], like the player's own mouse and keys. So the neighbour
//! throws, phones and repairs by the player's rules. They walk by themselves: ask [`Rival::view`]
//! where they are and how to draw them, and call [`Rival::knock_over`] when something hits them.
//!
//! The neighbour knows where the player is only from seeing them.
//!
//! `tests/rules/fight.rs` plays whole fights and shows how everything fits together.

mod animals;
mod character;
mod guard;
mod math;
mod mind;
mod nav;
mod orders;
mod rival;
mod roster;
mod scene;
mod support;

pub use character::Character;
pub use nav::NavGrid;
pub use orders::Command;
pub use rival::{Rival, View};
pub use scene::{Doing, Event, Foe, Scene, Yard};
