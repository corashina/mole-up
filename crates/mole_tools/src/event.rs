use glam::Vec3;
use mole_core::Owner;

use crate::Load;

/// A request to the simulation or to the purse. The caller carries it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Launch {
        load: Load,
        owner: Owner,
        at: Vec3,
        velocity: Vec3,
    },
    /// Close the hole of a [`crate::Job`] with planks.
    Patch { owner: Owner, job: u32 },
    /// Put a support under the cracking room of a [`crate::Job`].
    Prop { owner: Owner, job: u32 },
    /// Take coins for a phone call.
    Pay { owner: Owner, coins: u32 },
    /// Turn the soil in a ball to mud.
    Soak { at: Vec3, radius: f32 },
    /// Hit a house with something that does not fly by itself. `energy` is in joules.
    Strike {
        owner: Owner,
        at: Vec3,
        direction: Vec3,
        energy: f32,
    },
    /// Make this person sit down, unless they are safe.
    KnockOver { who: Owner },
    /// Hand coins to the other person.
    Give { from: Owner, coins: u32 },
}

/// Something that happened in the last step, for sound, dust, hints and the interface.
/// `owner` is the person who did it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Threw {
        owner: Owner,
        at: Vec3,
    },
    TookHold {
        owner: Owner,
    },
    LetGo {
        owner: Owner,
    },
    /// The catapult creaks. The stone leaves in [`crate::Catapult::WIND_UP`] seconds.
    WindUp {
        owner: Owner,
        at: Vec3,
    },
    CatapultShot {
        owner: Owner,
        at: Vec3,
    },
    CatapultLoaded {
        owner: Owner,
        at: Vec3,
    },
    MachineHit {
        owner: Owner,
        at: Vec3,
    },
    MachineBroke {
        owner: Owner,
        at: Vec3,
    },
    MachineFixed {
        owner: Owner,
        at: Vec3,
    },
    PlaneCalled {
        owner: Owner,
        at: Vec3,
    },
    /// The attacked side can hear the plane and see the shadow from now on.
    PlaneHeard {
        owner: Owner,
        at: Vec3,
        left: f32,
    },
    PlaneDropped {
        owner: Owner,
        load: Load,
        at: Vec3,
    },
    TookPlanks {
        owner: Owner,
    },
    /// A hammer blow, a few times a second during a repair.
    Hammered {
        owner: Owner,
        at: Vec3,
    },
    Nailed {
        owner: Owner,
        at: Vec3,
    },
    Propped {
        owner: Owner,
        at: Vec3,
    },
    Refused {
        owner: Owner,
        why: Refusal,
    },
}

/// Why nothing happened when a person pressed a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Loading,
    TooFewCoins,
    /// The phone is not pointed at anything on the other side of the fence.
    NothingToMark,
    PlaneOnItsWay,
    NoPlanks,
    /// Somebody else is still there for the last call.
    LineBusy,
}

/// Something large that is about to land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    /// Stays the same until it has landed.
    pub id: u32,
    pub kind: ThreatKind,
    pub at: Vec3,
    /// A person who is farther away than this is safe.
    pub radius: f32,
    /// Seconds until it lands.
    pub left: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreatKind {
    Catapult,
    Plane,
    WaterTruck,
    Crane,
}
