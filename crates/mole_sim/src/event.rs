use mole_levels::UtilityKind;
use rapier3d::math::Vector;

/// Something that happened in the last step, for sound, dust, guards and the interface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Claws scraped soil, about six times a second while digging. `volume` is the soil taken
    /// since the last scrape in cubic metres. `strength` is 1 in soft soil and less in hard soil.
    Dug {
        at: Vector,
        soil: usize,
        volume: f32,
        strength: f32,
    },
    /// The claws are too weak for the soil straight ahead. Softer soil beside it can still give way,
    /// so `Dug` may come in the same step.
    TooHard { at: Vector, soil: usize },
    /// Bonds of one material broke.
    Cracked {
        at: Vector,
        material: usize,
        count: u32,
    },
    /// Something landed. `energy` is in joules.
    Impact {
        at: Vector,
        material: usize,
        energy: f32,
    },
    /// A room has lost its support. It falls after `seconds`, unless something holds it up. `room`
    /// is its index in [`crate::Sim::rooms`].
    Cracking {
        room: usize,
        at: Vector,
        seconds: f32,
    },
    /// A room came down. Each part of it that lets go also reports [`Event::Fell`].
    RoomFell { room: usize, at: Vector },
    /// A section let go. `share` is its part of the weight of the whole house.
    Fell { at: Vector, share: f32 },
    /// Sand slid into a tunnel, a few times a second while it does. `volume` is in cubic metres.
    CavedIn {
        at: Vector,
        soil: usize,
        volume: f32,
    },
    /// A charge went off. `radius` is the size of the hole, and `power` is 1 for the first charge.
    Exploded { at: Vector, radius: f32, power: f32 },
    /// A pipe burst or a cable was cut. `utility` is its index in [`crate::Sim::utilities`].
    UtilityBroke {
        at: Vector,
        utility: usize,
        kind: UtilityKind,
    },
    /// The water of a pipe stopped, or the power is back.
    UtilityEnded { utility: usize, kind: UtilityKind },
}

/// How close a large part of the house is to falling. Rises at once and fades within a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Strain {
    /// 0 is relaxed. Near 1, at least a twentieth of the house is about to come down.
    pub worst: f32,
    /// The place where it would break.
    pub at: Vector,
}
