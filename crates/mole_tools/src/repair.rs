use glam::Vec3;
use mole_core::Owner;

use crate::catapult::HOLD_REACH;

/// A person carries this many planks at most, and starts with as many.
pub const MOST_PLANKS: u32 = 3;
/// How far a person can reach to nail planks or put up a support, from the eye.
const LONG_REACH: f32 = 3.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    /// A hole in a wall, floor or roof. Takes one plank.
    Hole,
    /// A room that cracks and will fall.
    Cracking,
    Machine,
}

/// Something that can be repaired.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Job {
    /// The simulation's own number for a hole or a room. Unique for each kind and owner.
    pub id: u32,
    pub owner: Owner,
    pub kind: JobKind,
    pub at: Vec3,
    /// Direction out of the wall. Up for a room or a machine.
    pub out: Vec3,
}

impl Job {
    /// How near the eye of a person must be, in metres.
    #[must_use]
    pub fn reach(&self) -> f32 {
        match self.kind {
            JobKind::Hole | JobKind::Cracking => LONG_REACH,
            JobKind::Machine => HOLD_REACH,
        }
    }

    /// Seconds for which the use key must stay down.
    #[must_use]
    pub fn seconds(&self) -> f32 {
        match self.kind {
            JobKind::Hole => 2.0,
            JobKind::Cracking => 1.5,
            JobKind::Machine => 4.0,
        }
    }

    fn same(&self, other: &Self) -> bool {
        (self.id, self.kind) == (other.id, other.kind)
    }
}

/// What the use key does where a person stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Use {
    TakeHold,
    LetGo,
    TakePlanks,
    /// Repairs while the key stays down.
    Repair(Job),
}

/// A repair that a person is busy with.
#[derive(Clone, Copy, Debug)]
pub struct Work {
    job: Job,
    seconds: f32,
}

/// What came of one more step of work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress {
    Hammer,
    Done,
    Nothing,
}

impl Work {
    const HAMMER: f32 = 0.4;

    /// Goes on with `job`. Another job than before starts from nothing.
    pub fn go_on(work: &mut Option<Self>, job: Job, step: f32) -> Progress {
        let before = work.filter(|w| w.job.same(&job)).map_or(0.0, |w| w.seconds);
        let seconds = before + step;
        // A little less, because many small steps don't add up exactly.
        if seconds > job.seconds() - step / 2.0 {
            *work = None;
            return Progress::Done;
        }
        *work = Some(Self { job, seconds });
        let blows = |t: f32| (t / Self::HAMMER) as u32;
        if before == 0.0 || blows(before) != blows(seconds) {
            Progress::Hammer
        } else {
            Progress::Nothing
        }
    }

    pub fn share(&self) -> f32 {
        self.seconds / self.job.seconds()
    }
}
