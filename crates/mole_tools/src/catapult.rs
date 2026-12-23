use std::f32::consts::{PI, TAU};

use glam::Vec3;
use mole_core::Owner;

use crate::{STEP, aim, over};

/// Every shot goes up at this angle, in radians. Only the turn and the power are up to a person.
/// It is steep, so that stones clear the fence and shields and come down on roofs.
pub const ANGLE: f32 = 0.96;
/// Speed of the stone without and with full power. The slowest lands just behind the fence, and
/// the fastest reaches the far side of the other roof.
pub const SPEED: [f32; 2] = [8.5, 18.5];
/// Seconds to full power.
pub const FILL: f32 = 1.2;
/// The stone leaves this high above the place where the catapult stands, in metres.
const MUZZLE: f32 = 1.6;
/// It turns this far to each side from looking straight over the fence.
const TURN: f32 = 1.2;
/// A person can hold on to a machine from this far away: from the eye to its middle.
pub const HOLD_REACH: f32 = 2.4;
/// Whoever holds it lets go when they are farther away than this.
pub(crate) const LET_GO_REACH: f32 = 2.9;
/// Whoever holds it stands this far behind it and to its right, so that they see the arm and the
/// stone leave, and the pot does not hide what they aim at.
const BEHIND: f32 = 2.1;
const ASIDE: f32 = 0.9;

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
    pub state: CatapultState,
    pub health: u32,
}

impl Catapult {
    pub const HEALTH: u32 = 4;
    /// Seconds between two shots, from one stone leaving until the next can be aimed.
    pub const LOAD: f32 = 8.0;
    /// Seconds of creaking before the stone leaves. With the shortest flight it gives the other
    /// side a warning of 2 seconds.
    pub const WIND_UP: f32 = 1.0;

    pub(crate) fn new(owner: Owner, at: Vec3) -> Self {
        Self {
            owner,
            at,
            yaw: Self::ahead(owner),
            power: 0.0,
            state: CatapultState::Ready,
            health: Self::HEALTH,
        }
    }

    /// The turn that looks straight over the fence.
    fn ahead(owner: Owner) -> f32 {
        if owner.sign() > 0.0 { 0.0 } else { PI }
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

    /// The place on the lawn for whoever holds it. It turns with the catapult.
    #[must_use]
    pub fn stand(&self) -> Vec3 {
        let ahead = aim::launch(self.yaw, 0.0, 1.0);
        self.at - ahead * BEHIND + Vec3::new(-ahead.z, 0.0, ahead.x) * ASIDE
    }

    /// Share of the wait that is left, from 1 to 0.
    #[must_use]
    pub fn wait(&self) -> f32 {
        match self.state {
            CatapultState::Loading { left } => left / Self::LOAD,
            CatapultState::WindingUp { .. } => 1.0,
            CatapultState::Ready | CatapultState::Broken => 0.0,
        }
    }

    pub(crate) fn turn(&mut self, yaw: f32) {
        let ahead = Self::ahead(self.owner);
        let aside = libm::remainderf(yaw - ahead, TAU);
        self.yaw = ahead + aside.clamp(-TURN, TURN);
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
                self.state = CatapultState::Loading { left: Self::LOAD };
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

pub enum Done {
    Shot,
    Loaded,
}
