//! Rules for the mole's equipment, the upgrade shop and saved progress.
//!
//! Nothing here knows about a game engine, a browser or a screen. The game
//! feeds in positions and time, and reads back noises, blasts and what each
//! device currently shows.
//!
//! Units: metres and seconds, `y` up, ground at `y = 0`. A heading is an angle
//! in radians: 0 looks along `-z`, and it grows as the mole turns right.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod balance;
pub mod equipment;
pub mod explosives;
pub mod geometry;
pub mod kit;
pub mod map;
pub mod noise;
pub mod progress;
pub mod save;
pub mod shop;
pub mod sonar;
pub mod vibration;

pub use balance::GearBalance;
pub use equipment::{Equipment, Loadout};
pub use kit::{DigRate, GearEvent, Kit};
pub use noise::{Noise, NoiseKind};
pub use progress::Progress;
