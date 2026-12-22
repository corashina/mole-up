//! The people and the dog who defend the house against the mole.
//!
//! This crate knows nothing about rendering, physics or any engine. Each frame the game passes in
//! where the mole is, reports the noises it made, and gets back a list of [`GuardEvent`]s to show,
//! play and act on:
//!
//! ```
//! use mole_guards::{GuardKind, GuardPlan, GuardSpawn, Mole, Noise, NoiseKind, OpenGround, Squad, Vec3};
//!
//! let mut squad = Squad::new(GuardPlan {
//!     garden: (Vec3::new(-12.0, 0.0, -12.0), Vec3::new(12.0, 0.0, 12.0)),
//!     walls: vec![(Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, 0.0, 4.0))],
//!     guards: vec![GuardSpawn::new(GuardKind::Homeowner, Vec3::new(8.0, 0.0, 0.0))],
//!     hearing: 1.0,
//!     seed: 1,
//! });
//!
//! let mole = Mole { at: Vec3::new(6.0, -1.0, 6.0), surfaced: false };
//! squad.report_noise(Noise::new(NoiseKind::Dig, mole.at));
//! for event in squad.update(1.0 / 60.0, mole, &OpenGround) {
//!     println!("{event:?}");
//! }
//! ```
//!
//! Distances are metres, `y` is up and the lawn is at `y = 0`.

mod events;
mod guard;
mod hazard;
mod math;
mod nav;
mod noise;
mod profile;
mod squad;

pub use events::{Action, Activity, GuardEvent, GuardId, GuardKind, Happening, Mood, TrapId};
pub use guard::{GuardSpawn, GuardView};
pub use hazard::{Cloud, CloudKind, Trap};
pub use math::Vec3;
pub use nav::NavGrid;
pub use noise::{Noise, NoiseKind};
pub use squad::{GuardPlan, Squad};

/// Where the mole is this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mole {
    pub at: Vec3,
    /// Its head is out of the ground, so it can be seen.
    pub surfaced: bool,
}

/// Questions about the level that only the game can answer.
pub trait World {
    /// Whether nothing solid blocks the view between two points above ground.
    fn line_of_sight(&self, from: Vec3, to: Vec3) -> bool;

    /// Whether water or smoke let in at `from` can get to `to`. By default soil stops nothing;
    /// answer from the dug tunnels to let the mole block a tunnel behind it.
    fn tunnels_connect(&self, _from: Vec3, _to: Vec3) -> bool {
        true
    }
}

/// A level with nothing in the way, for tests and early prototypes.
#[derive(Clone, Copy, Debug, Default)]
pub struct OpenGround;

impl World for OpenGround {
    fn line_of_sight(&self, _from: Vec3, _to: Vec3) -> bool {
        true
    }
}
