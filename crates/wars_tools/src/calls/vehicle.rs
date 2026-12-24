//! How trucks and cranes drive, so that no two of them are ever in the same place.
//!
//! Each side has a lane of its own beside both side fences. In one lane, whoever comes later stops
//! behind the one that is there. Whoever leaves drives on, or backs out if somebody is ahead.

use glam::Vec3;
use wars_core::Owner;

use crate::{Item, Load, STEP, Solid, over};

/// The lanes are this far from the middle of the plot along x, by [`Owner::index`]. The inner one
/// is just outside the side fence. The neighbour's vehicles use it, where you can hit them easily.
const LANES: [f32; 2] = [16.8, 14.0];
/// They come from this far away, and leave as far, in metres.
const FAR: f32 = 45.0;
const LEAVES: f32 = 6.0;
/// Between the middles of two vehicles in a lane, in metres. The ball of a crane hangs far ahead
/// of its cab.
const APART: f32 = 8.4;
/// Whoever would come too close to the one ahead sets off so many seconds later, and tries this
/// at most so many times.
const LATER: f32 = 0.25;
const TRIES: u32 = 60;
/// Rocks that a driver puts up with.
const PATIENCE: u32 = 4;
const HALF: Vec3 = Vec3::new(1.2, 1.4, 2.8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Stage {
    /// Seconds until it stops.
    Coming { left: f32 },
    /// Seconds since it stopped.
    Working { since: f32 },
    /// Seconds since it left, how far ahead of its stand that was, its speed then, and which way
    /// it leaves: 1 is on ahead, and -1 is back. In metres and seconds.
    Leaving {
        since: f32,
        from: f32,
        speed: f32,
        way: f32,
    },
}

/// A truck or crane that drives along the side fence, from the caller's end of the plot.
#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    /// Where it stops.
    stand: Vec3,
    /// Along z: -1 when it comes from your end.
    way: f32,
    comes: f32,
    pub(super) stage: Stage,
    /// Rocks that the driver still puts up with.
    patience: u32,
}

/// The lane that a new vehicle uses, and who is there already.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lane {
    x: f32,
    way: f32,
    ahead: Option<Vehicle>,
}

impl Lane {
    /// The one on the side of the marked place.
    pub(super) fn new(caller: Owner, mark: Vec3, traffic: &[Vehicle]) -> Self {
        let side = if mark.x < 0.0 { -1.0 } else { 1.0 };
        let x = side * LANES[caller.index()];
        Self {
            x,
            way: -caller.sign(),
            ahead: traffic.iter().copied().find(|other| other.is_in(x)),
        }
    }

    /// The closest free place to stop at `z`.
    pub(super) fn stand(&self, z: f32) -> Vec3 {
        let farthest = match &self.ahead {
            Some(other) if !other.leaves() => other.stand.z * self.way - APART,
            _ => f32::INFINITY,
        };
        let z = (z * self.way).min(farthest) * self.way;
        Vec3::new(self.x, 0.0, z)
    }

    /// Sends a vehicle to a place from [`Lane::stand`]. It takes `comes` seconds, or longer if it
    /// has to wait for the one ahead.
    pub(super) fn send(&self, stand: Vec3, comes: f32) -> Vehicle {
        let after = |wait: f32| Vehicle {
            stand,
            way: self.way,
            comes,
            stage: Stage::Coming { left: comes + wait },
            patience: PATIENCE,
        };
        let clear = |new: &Vehicle| self.ahead.is_none_or(|other| new.keeps_behind(other));
        let mut waits = (0..TRIES).map(|i| after(LATER * i as f32));
        waits.find(clear).unwrap_or_else(|| after(0.0))
    }
}

impl Vehicle {
    fn is_in(&self, lane: f32) -> bool {
        (self.stand.x - lane).abs() < 0.1
    }

    pub(super) fn leaves(&self) -> bool {
        matches!(self.stage, Stage::Leaving { .. })
    }

    /// Whether it is on this side of the plot, by the sign of `x`.
    pub(super) fn is_beside(&self, x: f32) -> bool {
        self.stand.x * x > 0.0
    }

    /// Whether this one can come and stop without getting too close to the other.
    fn keeps_behind(mut self, mut other: Self) -> bool {
        while matches!(self.stage, Stage::Coming { .. }) && !other.gone() {
            if other.along() - self.along() < APART - 0.1 {
                return false;
            }
            self.drive();
            other.drive();
        }
        true
    }

    /// Metres ahead of its stand, and its speed.
    fn offset(&self) -> (f32, f32) {
        match self.stage {
            // It brakes on the way in, and gains speed on the way out.
            Stage::Coming { left } => {
                let share = left / self.comes;
                (-FAR * share * share, 2.0 * FAR * share / self.comes)
            }
            Stage::Working { .. } => (0.0, 0.0),
            Stage::Leaving {
                since,
                from,
                speed,
                way,
            } => {
                let gains = way * FAR / (LEAVES * LEAVES);
                (
                    from + (speed + gains * since) * since,
                    speed + 2.0 * gains * since,
                )
            }
        }
    }

    /// How far it is along its lane. More is farther ahead.
    fn along(&self) -> f32 {
        self.stand.z * self.way + self.offset().0
    }

    /// Between its wheels.
    pub(super) fn position(&self) -> Vec3 {
        self.stand + Vec3::Z * self.way * self.offset().0
    }

    /// Nobody sees it at the far ends of its way.
    pub(super) fn in_sight(&self) -> bool {
        self.offset().0.abs() <= FAR
    }

    /// Turn to the right, in radians. At 0 the cab is at the -Z end.
    pub(super) fn yaw(&self) -> f32 {
        if self.way < 0.0 {
            0.0
        } else {
            std::f32::consts::PI
        }
    }

    pub(super) fn middle(&self) -> Vec3 {
        self.position() + Vec3::Y * HALF.y
    }

    pub(super) fn solid(&self, item: Item, owner: Owner) -> Option<Solid> {
        self.in_sight().then(|| Solid {
            item,
            owner,
            at: self.middle(),
            half: HALF,
            yaw: self.yaw(),
        })
    }

    /// Drives away, past nobody. `traffic` are all vehicles, also this one.
    pub(super) fn leave(&mut self, traffic: &[Self]) {
        let (from, speed) = self.offset();
        let still = matches!(self.stage, Stage::Working { .. });
        let blocked = traffic.iter().any(|other| {
            let ahead = other.is_in(self.stand.x) && other.along() > self.along() + APART / 2.0;
            // Two that start from rest one after the other keep their distance.
            ahead && !(still && other.leaves())
        });
        self.stage = Stage::Leaving {
            since: 0.0,
            from,
            speed: if blocked { 0.0 } else { speed },
            way: if blocked { -1.0 } else { 1.0 },
        };
    }

    /// Lets time pass.
    pub(super) fn drive(&mut self) {
        match &mut self.stage {
            Stage::Coming { left } => {
                *left -= STEP;
                if over(*left) {
                    self.stage = Stage::Working { since: 0.0 };
                }
            }
            Stage::Working { since } | Stage::Leaving { since, .. } => *since += STEP,
        }
    }

    pub(super) fn gone(&self) -> bool {
        matches!(self.stage, Stage::Leaving { since, .. } if since > LEAVES)
    }

    /// Something hit it. Returns whether the driver has had enough.
    pub(super) fn bumped(&mut self, load: Load) -> bool {
        self.patience = self.patience.saturating_sub(load.harm());
        self.patience == 0 && !self.leaves()
    }
}
