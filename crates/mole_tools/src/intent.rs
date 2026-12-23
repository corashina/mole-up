use glam::Vec3;

use crate::Call;

/// From the feet to the eyes of somebody who stands, in metres.
const EYE_HEIGHT: f32 = 1.6;

/// What a person holds in the hand. Machines stand in the garden and need no place here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Rocks,
    /// The phone, to call the plane.
    Phone,
    /// The phone, to call somebody else.
    Call(Call),
}

impl Tool {
    /// Whether the phone is in the hand.
    #[must_use]
    pub fn is_phone(self) -> bool {
        matches!(self, Self::Phone | Self::Call(_))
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
    /// The fire button is down. Rocks and the catapult gain power while it is, and shoot when it
    /// comes up. The phone calls the plane when it goes down.
    pub fire: bool,
    /// The use key is down. It takes hold of a machine or lets go of it, takes planks, and repairs
    /// for as long as it stays down.
    pub act: bool,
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

/// One of the two people in a step.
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
    /// On the ground, while they stand.
    #[must_use]
    pub fn feet(&self) -> Vec3 {
        self.eye - Vec3::Y * EYE_HEIGHT
    }
}
