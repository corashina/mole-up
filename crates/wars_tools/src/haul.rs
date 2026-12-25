//! Large things that people carry in both arms, such as a fridge from their own house, and what
//! waits in a machine to be shot. [`Tools`](crate::Tools) keeps one [`Haul`] for each person.

use glam::Vec3;
use wars_core::Parcel;

use crate::{Item, Person, World, aim::launch};

/// Arms are this high above the feet, and the top of a thing stays this far below the eyes, in
/// metres.
const ARMS: f32 = 0.65;
const BELOW_EYES: f32 = 0.3;
/// From the person to the thing, in metres.
const APART: f32 = 0.45;
/// Between something that leaves the arms and the floor, in metres.
const CLEAR: f32 = 0.15;
/// Share of the usual speed that people keep with the heaviest thing, and the weight that would take
/// all of it, in kilograms.
const SLOWEST: f32 = 0.45;
const STOPS: f32 = 240.0;
/// Speed of the lightest and of heavy things that people throw, in metres per second, and what is
/// heavy, in kilograms.
const THROWN: [f32; 2] = [11.0, 3.5];
const HEAVY: f32 = 90.0;

/// What somebody has in both arms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cargo {
    /// Something from a house.
    Thing(Parcel),
    /// One of their own machines, on its way to the front garden.
    Machine(Item),
}

impl Cargo {
    #[must_use]
    pub fn kilograms(self) -> f32 {
        match self {
            Self::Thing(parcel) => f32::from(parcel.kilograms),
            Self::Machine(_) => 60.0,
        }
    }

    /// Of a ball about as large, in metres.
    #[must_use]
    pub fn radius(self) -> f32 {
        match self {
            Self::Thing(parcel) => f32::from(parcel.radius) / 100.0,
            Self::Machine(_) => 0.7,
        }
    }

    /// Half its height in somebody's arms, in metres.
    #[must_use]
    pub fn flat(self) -> f32 {
        match self {
            Self::Thing(parcel) => f32::from(parcel.flat) / 100.0,
            Self::Machine(_) => 0.5,
        }
    }

    /// Share of the usual speed at which somebody walks with it.
    #[must_use]
    pub fn pace(self) -> f32 {
        (1.0 - self.kilograms() / STOPS).max(SLOWEST)
    }

    /// How fast it leaves the arms of somebody who throws it, in metres per second.
    pub(crate) fn thrown(self) -> f32 {
        let [light, heavy] = THROWN;
        light + (heavy - light) * (self.kilograms() / HEAVY).min(1.0)
    }
}

/// A cargo and where it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haul {
    pub cargo: Cargo,
    /// Its middle.
    pub at: Vec3,
    /// The turn to the right of the person who carries it.
    pub yaw: f32,
    /// From their eyes to it, seen from above, in metres.
    far: f32,
}

impl Haul {
    /// In the arms of a person. Walls push it closer to them.
    pub(crate) fn new(cargo: Cargo, person: &Person, world: &(impl World + ?Sized)) -> Self {
        let yaw = person.intent.yaw;
        let at = in_arms(cargo, person.eye, yaw);
        let chest = person.eye.with_y(at.y);
        let radius = cargo.radius();
        let way = at - chest;
        let end = at + way.normalize_or_zero() * radius;
        let far = world.ray(chest, end).map_or(way.length(), |wall| {
            (chest.distance(wall) - radius).clamp(0.0, way.length())
        });
        Self {
            cargo,
            at: chest + way.normalize_or_zero() * far,
            yaw,
            far,
        }
    }

    /// The same for a picture between two steps, in which the person has other eyes and looks along
    /// another `yaw`. Without this, everything in their arms would stutter.
    #[must_use]
    pub fn seen_from(&self, eye: Vec3, yaw: f32) -> Vec3 {
        let level = in_arms(self.cargo, eye, yaw).y;
        (eye + launch(yaw, 0.0, self.far)).with_y(level)
    }
}

/// The middle of something in the arms of a person with these eyes who has turned to `yaw`, with
/// nothing in the way.
#[must_use]
pub fn in_arms(cargo: Cargo, eye: Vec3, yaw: f32) -> Vec3 {
    let flat = cargo.flat();
    let feet = eye.y - Person::EYES;
    let bottom = (feet + ARMS).min(eye.y - BELOW_EYES - 2.0 * flat).max(feet);
    let ahead = launch(yaw, 0.0, APART + cargo.radius());
    (eye + ahead).with_y(bottom + flat)
}

/// Most things that wait in one machine.
pub(crate) const MOST_WAITING: usize = 5;

/// Things from a house that lie ready in a machine. The first one leaves first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pile([Option<Parcel>; MOST_WAITING]);

impl Pile {
    pub fn iter(&self) -> impl Iterator<Item = Parcel> + '_ {
        self.0.iter().map_while(|one| *one)
    }

    #[must_use]
    pub fn first(&self) -> Option<Parcel> {
        self.0[0]
    }

    #[must_use]
    pub fn count(&self) -> u32 {
        self.iter().count() as u32
    }

    /// Adds one at the end. Returns false if there is no room.
    pub(crate) fn add(&mut self, thing: Parcel) -> bool {
        let free = self.0.iter_mut().find(|one| one.is_none());
        free.map(|place| *place = Some(thing)).is_some()
    }

    pub(crate) fn take_first(&mut self) -> Option<Parcel> {
        let first = self.0[0].take();
        self.0.rotate_left(1);
        first
    }
}

/// Where the thing with this number in the line waits, beside a machine at `at`.
pub(crate) fn beside(at: Vec3, yaw: f32, number: usize, thing: Parcel) -> Vec3 {
    /// From the middle of the machine to the line, and from one thing to the next, in metres.
    const ASIDE: f32 = 1.6;
    const NEXT: f32 = 0.95;
    let ahead = launch(yaw, 0.0, 1.0);
    let right = Vec3::new(-ahead.z, 0.0, ahead.x);
    let flat = Cargo::Thing(thing).flat();
    at + right * ASIDE - ahead * (number as f32 * NEXT) + Vec3::Y * flat
}

/// Where something leaves the arms of a person with these feet. Balls that touch the floor would land
/// at once.
pub(crate) fn above_floor(cargo: Cargo, at: Vec3, feet: Vec3) -> Vec3 {
    at.with_y(at.y.max(feet.y + cargo.radius() + CLEAR))
}
