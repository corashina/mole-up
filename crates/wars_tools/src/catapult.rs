use glam::Vec3;
use wars_core::{GRAVITY, Owner, Parcel};

use crate::{Cargo, Pile, STEP, Tuning, aim, over};

/// Every shot goes up at this angle, in radians. Only the turn and the power change.
/// It is steep, so that stones clear the fence and shields and come down on roofs.
pub const ANGLE: f32 = 0.96;
/// Speed of the stone without and with full power. The slowest lands just behind the fence, and
/// the fastest reaches the far side of the other roof.
pub const SPEED: [f32; 2] = [8.5, 18.5];
/// The stone leaves this high above the place where the catapult stands, in metres.
const MUZZLE: f32 = 1.6;
/// The arm is down so many seconds after a shot, and then something takes so long to get into the pot.
const WOUND: f32 = 8.0;
const FILLS: f32 = 0.5;
/// The pot is this far behind the middle and this high, in metres.
const POT: [f32; 2] = [2.0, 0.7];
/// It turns this far to each side from looking straight over the fence.
const TURN: f32 = 1.2;
/// How fast it turns to the next place, in radians per second.
const TURNS: f32 = 1.2;
/// A person can hold on to a machine from this far away: from the eye to its middle.
pub const HOLD_REACH: f32 = 2.4;
/// Whoever holds it lets go when they are farther away than this.
pub(crate) const LET_GO_REACH: f32 = 2.9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CatapultState {
    Ready,
    /// The shot is on its way out. Nobody can stop it now, except by breaking the catapult.
    WindingUp {
        left: f32,
    },
    Loading {
        left: f32,
    },
    Broken,
}

/// The machine that stands in a garden.
#[derive(Clone, Copy, Debug)]
pub struct Catapult {
    pub owner: Owner,
    /// Where it stands on the lawn.
    pub at: Vec3,
    pub yaw: f32,
    /// How far the arm is pulled, from 0 to 1.
    pub power: f32,
    /// Turn and power for the next shot.
    next: Option<[f32; 2]>,
    /// Stones that lie ready for it.
    pub loads: u32,
    /// Things from a house that go before them. The first one lies in the pot.
    pub things: Pile,
    pub state: CatapultState,
    pub health: u32,
    /// Seconds between two shots, from one stone leaving until the next can be aimed.
    pub load: f32,
}

impl Catapult {
    pub const HEALTH: u32 = 4;
    /// The usual [`Catapult::load`].
    pub const LOAD: f32 = 75.0;
    /// Seconds of creaking before the stone leaves. With the shortest flight it gives the other
    /// side a warning of 2 seconds.
    pub const WIND_UP: f32 = 1.0;

    pub(crate) fn new(owner: Owner, at: Vec3, tuning: Tuning) -> Self {
        Self {
            owner,
            at,
            yaw: crate::ahead(owner),
            power: 0.0,
            next: None,
            loads: 0,
            things: Pile::default(),
            state: CatapultState::Ready,
            health: Self::HEALTH + tuning.health,
            load: Self::LOAD * tuning.wait,
        }
    }

    /// Where the stone leaves. It does not move when the catapult turns.
    #[must_use]
    pub fn muzzle(&self) -> Vec3 {
        self.at + Vec3::Y * MUZZLE
    }

    /// The middle, where hits and hands reach it.
    #[must_use]
    pub fn middle(&self) -> Vec3 {
        self.at + Vec3::Y * 0.8
    }

    /// Everything that it can shoot.
    #[must_use]
    pub fn stored(&self) -> u32 {
        self.loads + self.things.count()
    }

    /// How far the first thing is on its way into the pot, from 0 to 1. Somebody has to wind the arm
    /// down first.
    pub(crate) fn filled(&self) -> f32 {
        match self.state {
            CatapultState::Loading { left } => ((self.load - left - WOUND) / FILLS).clamp(0.0, 1.0),
            _ => 1.0,
        }
    }

    /// Whether the first thing lies in the pot.
    #[must_use]
    pub fn is_filled(&self) -> bool {
        self.filled() >= 1.0
    }

    /// The middle of a thing that lies in the pot, while the arm is down.
    pub(crate) fn pot(&self, thing: Parcel) -> Vec3 {
        let [back, up] = POT;
        let flat = Cargo::Thing(thing).flat();
        self.at - aim::launch(self.yaw, 0.0, back) + Vec3::Y * (up + flat)
    }

    /// Share of the wait that is left, from 1 to 0.
    #[must_use]
    pub fn wait(&self) -> f32 {
        match self.state {
            CatapultState::Loading { left } => left / self.load,
            CatapultState::WindingUp { .. } => 1.0,
            CatapultState::Ready | CatapultState::Broken => 0.0,
        }
    }

    /// Chooses a target. Returns false if it is too far or too near.
    pub(crate) fn aim_at(&mut self, target: Vec3) -> bool {
        self.next = shot(self.muzzle(), target);
        self.next.is_some()
    }

    /// Whether it has a target.
    pub(crate) fn aims(&self) -> bool {
        self.next.is_some()
    }

    /// Turns a little to the target. Returns true when the arm is pulled and the stone can leave.
    pub(crate) fn turn(&mut self) -> bool {
        let Some([yaw, power]) = self.next else {
            return false;
        };
        let way = crate::turned(self.owner, yaw, TURN) - self.yaw;
        let most = TURNS * STEP;
        self.yaw += way.clamp(-most, most);
        if way.abs() > most {
            return false;
        }
        self.power = power;
        self.next = None;
        true
    }

    /// It is in pieces.
    pub(crate) fn breaks(&mut self) {
        self.state = CatapultState::Broken;
        self.power = 0.0;
        self.next = None;
    }

    /// Velocity of the stone at the present turn and power.
    #[must_use]
    pub fn velocity(&self) -> Vec3 {
        let [slow, fast] = SPEED;
        aim::launch(self.yaw, ANGLE, slow + (fast - slow) * self.power)
    }

    /// Lets time pass. Returns what is over.
    pub(crate) fn wait_on(&mut self) -> Option<Done> {
        match &mut self.state {
            CatapultState::WindingUp { left } => {
                *left -= STEP;
                if !over(*left) {
                    return None;
                }
                self.state = CatapultState::Loading { left: self.load };
                Some(Done::Shot)
            }
            CatapultState::Loading { left } => {
                *left -= STEP;
                if !over(*left) {
                    return None;
                }
                self.state = CatapultState::Ready;
                Some(Done::Loaded)
            }
            CatapultState::Ready | CatapultState::Broken => None,
        }
    }
}

/// Turn and power, from 0 to 1, for a stone that comes down at `target`. `None` if it is too far or
/// too near. What stands in the way does not count.
fn shot(from: Vec3, target: Vec3) -> Option<[f32; 2]> {
    let way = target - from;
    let far = libm::hypotf(way.x, way.z);
    let (sin, cos) = libm::sincosf(ANGLE);
    let below = far * sin / cos - way.y;
    if below <= 0.0 {
        return None;
    }
    let speed = libm::sqrtf(GRAVITY * far * far / (2.0 * cos * cos * below));
    let [slow, fast] = SPEED;
    let power = (speed - slow) / (fast - slow);
    // A little more or less than it can do still lands close by. A cardboard house can stand nearer
    // than any wall, and is high enough for that.
    (-0.12..=1.01)
        .contains(&power)
        .then(|| [libm::atan2f(way.x, -way.z), power.clamp(0.0, 1.0)])
}

pub enum Done {
    Shot,
    Loaded,
}
