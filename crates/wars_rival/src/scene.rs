//! What the game tells the neighbour, and what it hears back.

use wars_tools::{Tools, Vec3, Weapon};

/// One side of the plot. It stays the same for a whole fight.
#[derive(Clone, Debug)]
pub struct Yard {
    /// Two opposite corners of the ground on this side of the fence, smallest first.
    pub ground: (Vec3, Vec3),
    /// Rectangles nobody can walk through, such as the house, as smallest and largest corner.
    pub walls: Vec<(Vec3, Vec3)>,
    /// Between the house and the fence, in view of the other house.
    pub start: Vec3,
}

/// The fight as it is in one step.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    /// The other person: the player.
    pub foe: Foe,
    /// Share of the neighbour's own house that is destroyed, from 0 to 1.
    pub damage: f32,
    /// Share of the player's house that is destroyed, from 0 to 1.
    pub foe_damage: f32,
    /// What the neighbour can spend on phone calls.
    pub coins: u32,
    /// Points on the player's house that still stand, to aim at.
    pub targets: &'a [Vec3],
    /// The tools of both sides after the last step. The neighbour only asks what the player could
    /// see or hear on their own side too.
    pub tools: &'a Tools,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foe {
    /// Where the feet are.
    pub at: Vec3,
    /// Knocked over, or only just up again. The neighbour does not aim at them then.
    pub safe: bool,
}

/// Things that only the neighbour does, for sounds and dust. Attacks and repairs are reported by
/// [`Tools::events`], for both sides alike.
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Standing,
    Walking,
    Running,
    /// Aims, gains power for a shot, or watches the stone fly.
    Using(Weapon),
    Repairing,
    /// Waits with a trampoline, a net or the rug for the right moment.
    Blocking,
    /// Puts something into a machine, or switches it on.
    Loading,
    /// Crouches out of sight.
    Hiding,
    Gloating,
    /// Lies on the lawn and enjoys the sun.
    Resting,
    /// Picks something up from the lawn.
    Fetching,
    /// Knocked over.
    Down,
}
