//! What the game tells the neighbour, and what it hears back.

use crate::Vec3;
use crate::tools::Weapon;

/// The neighbour's side of the plot. It stays the same for a whole fight.
#[derive(Clone, Debug)]
pub struct Yard {
    /// Two opposite corners of the ground on this side of the fence, smallest first.
    pub ground: (Vec3, Vec3),
    /// Rectangles nobody can walk through, such as the house, as smallest and largest corner.
    pub walls: Vec<(Vec3, Vec3)>,
    /// Between the neighbour's house and the fence, in view of the player's house.
    pub start: Vec3,
}

/// The fight as it is in one step, seen from the neighbour's side.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    /// The player.
    pub foe: Foe,
    /// Share of the neighbour's own house that is destroyed, from 0 to 1.
    pub damage: f32,
    /// Share of the player's house that is destroyed, from 0 to 1.
    pub foe_damage: f32,
    /// Points on the player's house that still stand, to aim at.
    pub targets: &'a [Vec3],
    /// Things about to land on the neighbour's side.
    pub threats: &'a [Threat],
    /// Everything that can be repaired on the neighbour's side.
    pub jobs: &'a [Job],
    /// Where to stand to use the catapult. `None` while there is none or it is broken.
    pub catapult: Option<Vec3>,
    /// The catapult is loaded.
    pub catapult_ready: bool,
    /// The neighbour has hold of the catapult.
    pub holds_catapult: bool,
    /// The neighbour has the coins for the plane, and it is not on its way already.
    pub can_call: bool,
    /// A plane called by the neighbour is on its way.
    pub plane_coming: bool,
    /// Planks the neighbour carries.
    pub planks: u32,
    /// Where to stand to pick up more planks.
    pub plank_pile: Vec3,
    /// Whether nothing solid blocks the view between two points.
    pub line_of_sight: &'a dyn Fn(Vec3, Vec3) -> bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foe {
    /// Where the feet are.
    pub at: Vec3,
    /// Knocked over, or only just up again. The neighbour does not aim at them then.
    pub safe: bool,
}

/// Something that will knock over whoever stands where it lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    /// Any number that stays the same until it lands.
    pub id: u32,
    pub at: Vec3,
    pub radius: f32,
}

/// Something that holding the use key mends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Job {
    /// Any number that stays the same while the damage is there.
    pub id: u32,
    pub kind: JobKind,
    pub at: Vec3,
    /// Where to stand to reach it.
    pub stand: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JobKind {
    /// Takes a plank.
    Hole,
    /// A room that falls soon without a support.
    CrackingRoom,
    BrokenCatapult,
}

/// Things that only the neighbour does, for sounds and dust. Attacks and repairs are reported by
/// the tools, for both sides alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// One footfall. Strength runs from 0 to 1.
    Footstep { strength: f32 },
    /// Saw something coming and runs from it.
    Startled,
    /// Runs behind the house after too many hits.
    Hides,
    /// Dances after a good hit. The best moment to strike back.
    Gloats,
}

/// What the neighbour looks busy with, to choose a pose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Doing {
    Standing,
    Walking,
    Running,
    /// Aims, or gains power for a shot.
    Using(Weapon),
    Repairing,
    /// Crouches out of sight.
    Hiding,
    Gloating,
    /// Knocked over.
    Down,
}
