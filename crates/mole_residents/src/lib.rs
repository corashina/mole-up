//! The people who live in the house. When it creaks they wake up, run out through the door and
//! watch from the garden. Nothing ever falls on them, and they never hinder the mole.
//!
//! This crate knows nothing about physics, drawing or the browser. Call [`Residents::step`] once
//! after each step of the simulation, tell it what they can feel and see, then draw
//! [`Residents::people`] and play [`Residents::events`]:
//!
//! ```
//! use mole_residents::{Residents, Surroundings};
//!
//! let campaign = mole_levels::campaign().unwrap();
//! let mut residents = Residents::new(&campaign.houses[2], &campaign.rules, 1);
//! for _ in 0..600 {
//!     residents.step(&Surroundings { strain: 0.9, ..Surroundings::default() });
//! }
//! assert!(residents.all_out());
//! ```
//!
//! Distances are metres, `y` is up and the lawn is at `y = 0`. A yaw of 0 looks along +Z, and a
//! quarter turn looks along +X.

mod garden;
mod home;
mod person;
mod random;
mod residents;

pub use home::Doorway;
pub use person::{Doing, Look, ResidentView};
pub use residents::{Event, Happening, Residents};

/// Length of one step in seconds, the same as in the simulation.
pub const STEP: f32 = 1.0 / 60.0;

/// What the residents can feel, hear and see in one step.
#[derive(Clone, Copy)]
pub struct Surroundings<'a> {
    /// How close the house is to breaking somewhere, from 0 to 1. This is the creaking.
    pub strain: f32,
    /// Something broke in this step.
    pub cracked: bool,
    /// The largest share of the house that came loose in this step, or 0.
    pub fell: f32,
    /// Where the mole is while its head is above ground.
    pub mole: Option<[f32; 3]>,
    /// Where explosives tick. Everybody hears them, runs out at once and keeps away from them.
    pub charges: &'a [[f32; 3]],
    /// Every part of the house that has left its place, whether it still moves or not.
    pub rubble: &'a [Rubble],
    /// Whether there is still lawn to stand on at this x and z.
    pub lawn: &'a dyn Fn([f32; 2]) -> bool,
}

impl Default for Surroundings<'_> {
    fn default() -> Self {
        Self {
            strain: 0.0,
            cracked: false,
            fell: 0.0,
            mole: None,
            charges: &[],
            rubble: &[],
            lawn: &|_| true,
        }
    }
}

/// A part of the house that fell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rubble {
    pub at: [f32; 3],
    /// Metres per second.
    pub velocity: [f32; 3],
    /// From its middle to its furthest corner.
    pub radius: f32,
}
