use glam::Vec3;

use crate::{Item, Way};

/// What a person holds in the hand. Machines stand in the garden and are never in the hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Rocks,
    /// An item from the kit whose way is [`crate::Way::Hand`] or [`crate::Way::Phone`].
    Item(Item),
}

impl Tool {
    /// The phone, to call the plane.
    pub const PLANE: Self = Self::Item(Item::Plane);

    /// Whether a person points it at a place on the other side.
    #[must_use]
    pub fn marks(self) -> bool {
        matches!(self, Self::Item(item) if item.marks())
    }

    /// Whether it shows the phone in the hand.
    #[must_use]
    pub fn is_phone(self) -> bool {
        matches!(self, Self::Item(item) if item.way() == Way::Phone)
    }
}

/// What one person wants to do with tools in one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// Turn to the right, in radians. At 0 the person looks along -Z.
    pub yaw: f32,
    /// Look up, in radians.
    pub pitch: f32,
    pub tool: Tool,
    /// The fire button is down. Rocks and the slingshot gain power while it is, and shoot when it
    /// comes up. The phone calls the plane when it goes down, and full arms throw what is in them.
    pub fire: bool,
    /// The use key is down. It loads a machine or switches it on, takes hold of the slingshot or a
    /// shield and lets go of it, takes planks and large things, puts those down again, and repairs
    /// for as long as it stays down.
    pub act: bool,
    /// Wants large things from the own house. Only then the use key takes them, so that they never
    /// stand between somebody and a repair by mistake.
    pub lifts: bool,
    /// Drives the remote-controlled car: forwards and to the right, each from -1 to 1.
    pub steer: [f32; 2],
    /// Leaves what lies on the lawn for the machines to others.
    pub leaves: bool,
}

impl Intent {
    /// Direction the person looks in.
    #[must_use]
    pub fn look(&self) -> Vec3 {
        direction(self.yaw, self.pitch)
    }
}

pub fn direction(yaw: f32, pitch: f32) -> Vec3 {
    let (sin, cos) = libm::sincosf(yaw);
    let (up, flat) = libm::sincosf(pitch);
    Vec3::new(sin * flat, up, -cos * flat)
}

/// One person in a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Person {
    pub intent: Intent,
    pub eye: Vec3,
    /// Knocked over. A person on the ground lets go of everything.
    pub down: bool,
    /// What the person can spend on phone calls.
    pub coins: u32,
}

impl Person {
    /// From the feet to the eyes, in metres.
    pub const EYES: f32 = 1.6;

    #[must_use]
    pub fn feet(&self) -> Vec3 {
        self.eye - Vec3::Y * Self::EYES
    }
}
