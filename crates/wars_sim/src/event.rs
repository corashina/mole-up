use rapier3d::math::Vector;
use wars_core::{BurstKind, Owner, Who};

use crate::MissileKind;

/// Something that happened in the last step, for sound, dust, the neighbour and the display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Somebody or something sent this on its way.
    Threw {
        kind: MissileKind,
        owner: Owner,
        at: Vector,
    },
    /// A thing that flies hit something. `material` is `None` for the lawn. `energy` is in joules,
    /// and `direction` is the way it flew.
    Hit {
        kind: MissileKind,
        /// Who sent it.
        owner: Owner,
        at: Vector,
        direction: Vector,
        energy: f32,
        material: Option<usize>,
    },
    /// The leaf blower of `owner` sent a thing back that somebody else threw.
    BlownBack {
        /// See [`crate::Flying`].
        id: u32,
        kind: MissileKind,
        owner: Owner,
        at: Vector,
    },
    /// This person was hit. They fall over for a moment, and nobody is hurt.
    KnockedOver { who: Who, at: Vector },
    /// Bonds of one material broke.
    Cracked {
        at: Vector,
        material: usize,
        count: u32,
    },
    /// A piece of a house landed. `energy` is in joules.
    Impact {
        at: Vector,
        material: usize,
        energy: f32,
    },
    /// Fallen pieces broke up into low rubble.
    Crumbled {
        at: Vector,
        material: usize,
        count: u32,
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
    /// A section let go. `share` is its part of the weight of that house.
    Fell {
        at: Vector,
        owner: Owner,
        share: f32,
    },
    /// Something flew into a [`crate::Board`]. `board` is its number, and the rest is as in
    /// [`Event::Hit`].
    Stopped {
        /// See [`crate::Flying`].
        id: u32,
        board: u32,
        kind: MissileKind,
        owner: Owner,
        at: Vector,
        energy: f32,
    },
    /// Somebody opens or closes a door.
    Door { at: Vector, opens: bool },
    /// Something went off. `radius` is the size of the hole, and `power` is 1 for a small charge.
    Exploded { at: Vector, radius: f32, power: f32 },
    /// What a weapon sent went off. [`BurstKind::blast`] says how far it reaches.
    Burst {
        kind: BurstKind,
        owner: Owner,
        at: Vector,
    },
}

/// How close a large part of a house is to falling. Rises at once and fades within a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Strain {
    /// 0 is relaxed. Near 1, at least a twentieth of the houses is about to come down.
    pub worst: f32,
    /// The place where it would break.
    pub at: Vector,
}
