//! The tools of a fight, as rules without physics or browser code: rocks, the catapult, the plane
//! that comes when you phone, and repairs.
//!
//! Call [`Tools::step`] 60 times a second with what each person wants ([`Intent`]) and where they
//! stand. It does not know whether a keyboard or the computer sent the intent. Then carry out
//! [`Tools::orders`], which are requests to the simulation, and read [`Tools::events`] for sound,
//! dust and the interface. Tell [`Tools::hit`] where things land, because they break machines.
//!
//! The front of a person at yaw 0 is -Z, and the fence runs along x at `z = 0`.

pub mod aim;
mod calls;
mod catapult;
mod event;
mod intent;
mod load;
mod phone;
mod repair;
mod solid;
mod tools;

pub use aim::{Aim, Weapon};
pub use calls::{
    Call, CallEvent, Calls, Courier, Crane, Moment, Pizza, STREET, Stage, Vehicle, WaterTruck,
};
pub use catapult::{Catapult, CatapultState, HOLD_REACH};
pub use event::{Event, Order, Refusal, Threat, ThreatKind};
pub use glam::Vec3;
pub use intent::{Intent, Person, Tool};
pub use load::Load;
pub use phone::{CALL_PRICE, Plane};
pub use repair::{Job, JobKind, MOST_PLANKS, Use};
pub use solid::Solid;
pub use tools::{Tools, World, Yard};

/// Length of one step in seconds.
pub const STEP: f32 = 1.0 / 60.0;

/// Whether a wait is over. Many small steps don't add up exactly, so half a step does not count.
fn over(left: f32) -> bool {
    left < STEP / 2.0
}
