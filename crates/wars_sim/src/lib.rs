//! Two houses that break, the soil below them, you, and things that fly, without any browser code.
//!
//! [`Sim`] is one fight. Call [`Sim::step`] 60 times a second, then read [`Sim::events`] and the
//! state for drawing.
//!
//! ```
//! use wars_sim::{Intent, Missile, MissileKind, Owner, Sim, Vector};
//!
//! let campaign = wars_levels::campaign().unwrap();
//! let house = &campaign.houses[0];
//! let mut sim = Sim::new([house, house], &campaign.rules);
//! sim.launch(Missile {
//!     kind: MissileKind::Rock,
//!     owner: Owner::You,
//!     at: sim.person().eye(),
//!     velocity: Vector::new(0.0, 5.0, -14.0),
//! });
//! sim.step(&Intent { forward: 1.0, ..Intent::default() });
//! assert_eq!(sim.flying().len(), 1);
//! assert_eq!(sim.damage_share(Owner::Neighbour), 0.0);
//! ```

mod animals;
mod board;
mod builder;
mod burst;
mod collapse;
mod doll;
mod event;
mod flood;
mod missile;
mod people;
mod person;
mod random;
mod sim;
mod slab;
mod soil;
mod soil_mesh;
mod solid;
mod structure;

pub use board::Board;
pub use builder::SimBuilder;
pub use burst::Burst;
pub use collapse::{Furniture, Hole, RoomState, RoomStatus, Whirl};
pub use doll::{Blow, Build, Doll, Limb};
pub use event::{Event, Strain};
pub use flood::Flood;
pub use missile::{Flying, Missile, MissileKind, Strike};
pub use person::{HEIGHT as PERSON_HEIGHT, Intent, Person, RADIUS as PERSON_RADIUS};
pub use rapier3d::math::{Pose, Rotation, Vector};
pub use sim::{Aim, Sim};
pub use slab::{Corner, Slab};
pub use soil::{CELL, Soil};
pub use soil_mesh::{SoilCorner, SoilMesh};
pub use solid::{Hold, Solid};
pub use structure::Piece;
pub use wars_core::{BurstKind, Owner, Parcel, Who};

/// Length of one simulation step in seconds.
pub const STEP: f32 = 1.0 / 60.0;
