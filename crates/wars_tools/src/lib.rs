//! The tools of a fight, as rules without physics or browser code: rocks, the catapult, the plane
//! that comes when you phone, animals, and repairs.
//!
//! Call [`Tools::step`] 60 times a second with what each person wants ([`Intent`]) and where they
//! stand. It does not know whether a keyboard or the computer sent the intent. Then carry out
//! [`Tools::orders`], which are requests to the simulation, and read [`Tools::events`] for sound,
//! dust and the interface. Tell [`Tools::hit`] where things land, because they break machines.
//!
//! Every new tool is a [`Gadget`]. See there how to add one.
//!
//! The front of a person at yaw 0 is -Z, and the fence runs along x at `z = 0`.

use std::f32::consts::{PI, TAU};

use wars_core::Owner;
pub use wars_core::{BurstKind, Parcel, StormKind, Who};

pub mod aim;
mod animals;
mod arms;
mod attack;
mod auto;
mod calls;
mod catapult;
mod clouds;
mod defence;
mod event;
mod gadget;
mod garden;
mod haul;
mod house;
mod intent;
mod kit;
mod load;
mod mover;
mod paint;
mod phone;
mod repair;
mod solid;
mod supply;
mod support;
mod tools;

pub use aim::{Aim, Weapon};
pub use animals::{Animal, AnimalAction, AnimalKind};
pub use arms::{Cannon, Laser, Shield};
pub use attack::{Attack, Cue, Flyer, Timing};
pub use auto::Reach;
pub use calls::Storm;
pub use catapult::{Catapult, CatapultState, HOLD_REACH};
pub use clouds::{Cloud, CloudKind};
pub use event::{Event, Moment, Order, Refusal, Threat};
pub use gadget::{Body, Context, Effect, Gadget, Input, Loot, Model, Part, Readiness, Sent};
pub use glam::Vec3;
pub use haul::{Cargo, Haul, Pile, in_arms};
pub use intent::{Intent, Person, Tool};
pub use kit::{
    Control, Item, Kit, MACHINES, MOST_ITEMS, PLACES, SHIELDS, Tuning, USUAL_ITEMS, Way,
};
pub use load::{Load, Size};
pub use mover::{Fate, Mover, Moving};
pub use paint::Paint;
pub use phone::{CALL_PRICE, Plane};
pub use repair::{Job, JobKind, MOST_PLANKS, Use};
pub use solid::Solid;
pub use supply::{Lying, MOST_CARRIED, Supply};
pub use support::{Cooking, Goods};
pub use tools::{Tools, Wall, World, Yard};

/// Length of one step in seconds.
pub const STEP: f32 = 1.0 / 60.0;

/// Whether a wait is over. Many small steps don't add up exactly, so half a step does not count.
fn over(left: f32) -> bool {
    left < STEP / 2.0
}

/// The turn that looks straight over the fence.
fn ahead(owner: Owner) -> f32 {
    if owner.sign() > 0.0 { 0.0 } else { PI }
}

/// A turn to `yaw`, but not farther than `most` from straight over the fence.
fn turned(owner: Owner, yaw: f32, most: f32) -> f32 {
    let aside = libm::remainderf(yaw - ahead(owner), TAU);
    ahead(owner) + aside.clamp(-most, most)
}

/// Whoever holds a machine stands this far behind it and to its right, so that they see it shoot,
/// and it does not hide what they aim at.
fn behind(at: Vec3, yaw: f32) -> Vec3 {
    let ahead = aim::launch(yaw, 0.0, 1.0);
    at - ahead * 2.1 + Vec3::new(-ahead.z, 0.0, ahead.x) * 0.9
}

/// A number that looks random. The same input gives the same number on every computer.
fn scramble(seed: u32, n: u32) -> u32 {
    let mut h = seed ^ n.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}
