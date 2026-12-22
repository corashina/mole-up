//! Everything the rest of the game needs to hear about from the guards.

use crate::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GuardKind {
    Homeowner,
    Dog,
    Gardener,
    PestController,
}

/// How worked up a guard is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mood {
    Calm,
    /// Heard something and goes to look.
    Curious,
    /// Sure that something is digging, and searches at a run.
    Alert,
    /// Knows where the mole is right now.
    Hunting,
}

/// Something a guard does that takes time and can be seen coming.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// Homeowner: brings a broom down on a mole that is up, or thumps the lawn above it.
    Whack,
    /// Dog: jumps on a mole that is above ground.
    Pounce,
    /// Dog: digs after a mole that is not too deep, even a little way under the house.
    DigDown,
    /// Gardener: pours water into the ground.
    Hose,
    /// Gardener: buries a snap trap.
    SetTrap,
    /// Pest controller: sends a pulse that finds a mole that is moving.
    Scan,
    /// Pest controller: pumps smoke into the ground.
    Smoke,
}

/// An activity with a start and an end, for looping sounds and animations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Activity {
    Sniffing,
    Digging,
    Hose,
    Scanner,
    Smoke,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Happening {
    /// The guard's own footfall. Strength runs from 0 to 1.
    Footstep {
        strength: f32,
    },
    /// A guard who was away has come into the garden.
    Joined,
    MoodChanged(Mood),
    /// The guard points out the mole to everyone in earshot.
    CalledOut,
    /// The warning before an action. The mole has this long to get away from `target`.
    WindingUp {
        action: Action,
        target: Vec3,
        seconds: f32,
    },
    /// The warning is over and the action happens.
    Acted {
        action: Action,
        target: Vec3,
    },
    ActivityStarted(Activity),
    ActivityStopped(Activity),
    /// The dog has opened the ground here down to `depth` metres. Remove that soil.
    Burrowed {
        depth: f32,
    },
    ScanFinished {
        found: bool,
    },
    TrapPlaced {
        trap: TrapId,
    },
    TrapSprung {
        trap: TrapId,
    },
    TrapDestroyed {
        trap: TrapId,
    },
    /// Knocked silly for a moment by a blast, or gaping at the falling house.
    Dazed {
        seconds: f32,
    },
    MoleHit {
        hits_left: u32,
    },
    /// The last hit. Restart the house and keep the upgrades.
    MoleCaught,
}

/// Position of the guard in the level's list, which stays the same for the whole level.
pub type GuardId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TrapId(pub u32);

/// One thing that happened, which guard caused it and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuardEvent {
    pub guard: GuardId,
    pub kind: GuardKind,
    pub at: Vec3,
    pub what: Happening,
}
