//! Things that find their own way to the other side: machines that drive or hop, animals, and what
//! steers itself in the air. The simulation does not know them, so whoever wants to stop one tells
//! its tool.

use std::f32::consts::TAU;

use glam::Vec3;
use wars_core::Owner;

use crate::{Load, STEP, Size, World, over};

/// Something that is on its own way now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mover {
    /// Stays the same for as long as it is out.
    pub id: u32,
    pub what: Moving,
    /// Whom it fights for.
    pub owner: Owner,
    pub at: Vec3,
    pub velocity: Vec3,
    /// It runs along the ground now. Everything else is in the air.
    pub runs: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moving {
    /// The bowling ball comes from the simulation. Everything else belongs to a tool.
    Thing(Load),
    Washer,
    /// Dogs and goats.
    Animal,
    Bees,
    /// The remote-controlled car.
    Car,
}

impl Mover {
    #[must_use]
    pub fn size(&self) -> Size {
        match self.what {
            Moving::Thing(load) => load.size(),
            Moving::Washer | Moving::Animal | Moving::Bees | Moving::Car => Size::Medium,
        }
    }

    /// Whether a net can catch it.
    #[must_use]
    pub fn is_light(&self) -> bool {
        !self.runs
            && match self.what {
                Moving::Thing(load) => load.is_light(),
                Moving::Bees => true,
                Moving::Washer | Moving::Animal | Moving::Car => false,
            }
    }
}

/// What becomes of something that was stopped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fate {
    /// It tumbles through the air to this place on the lawn of the side that sent it. Machines work
    /// against their owner from there, and animals run home.
    Thrown { to: Vec3 },
    /// It falls over. A machine goes home and waits again, and animals run home.
    Down,
    /// It is in a net.
    Caught,
}

/// The way through the air of something that was thrown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Toss {
    from: Vec3,
    to: Vec3,
    age: f32,
}

impl Toss {
    const SECONDS: f32 = 1.3;
    const HIGH: f32 = 3.4;

    pub fn new(from: Vec3, to: Vec3) -> Self {
        Self { from, to, age: 0.0 }
    }

    /// Lets one step pass. Returns whether it is down again.
    pub fn pass(&mut self) -> bool {
        self.age += STEP;
        over(Self::SECONDS - self.age)
    }

    fn share(&self) -> f32 {
        (self.age / Self::SECONDS).min(1.0)
    }

    pub fn at(&self) -> Vec3 {
        let share = self.share();
        self.from.lerp(self.to, share) + Vec3::Y * 4.0 * Self::HIGH * share * (1.0 - share)
    }

    /// How far it has turned over, in radians. It lands on its feet.
    pub fn turn(&self) -> f32 {
        self.share() * TAU
    }
}

/// Where something lands that is thrown over the fence, from the middle line of the plot and from
/// the fence, in metres.
const ASIDE: f32 = 6.0;
const BEHIND: f32 = 3.2;

/// A place on the lawn of `side` across the fence from `at`.
pub(crate) fn across(side: Owner, at: Vec3) -> Vec3 {
    Vec3::new(at.x.clamp(-ASIDE, ASIDE), 0.0, BEHIND * side.sign())
}

/// Whether there is nothing but lawn from here to the sky.
pub(crate) fn is_free(world: &dyn World, side: Owner, at: Vec3) -> bool {
    /// Higher than every roof, in metres.
    const SKY: f32 = 14.0;
    /// Rubble is higher than this, in metres.
    const FLAT: f32 = 0.15;
    let ground = world.ray(at.with_y(SKY), at.with_y(-0.5));
    Owner::of_side(at.z) == side && ground.is_none_or(|ground| ground.y < FLAT)
}

/// Something small that somebody stopped, on its way down and on the lawn for a moment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fallen {
    pub load: Load,
    at: Vec3,
    speed: f32,
    age: f32,
}

impl Fallen {
    const LIES: f32 = 3.0;

    pub fn new(load: Load, at: Vec3) -> Self {
        Self {
            load,
            at,
            speed: 0.0,
            age: 0.0,
        }
    }

    /// Lets one step pass. Returns whether it is still there.
    pub fn pass(&mut self) -> bool {
        self.age += STEP;
        self.speed += wars_core::GRAVITY * STEP;
        self.at.y = (self.at.y - self.speed * STEP).max(0.1);
        self.age < Self::LIES
    }

    pub fn part(&self) -> crate::Part {
        crate::Part::new(crate::Model::Caught(self.load), self.at, self.at.x * 5.0)
    }
}
