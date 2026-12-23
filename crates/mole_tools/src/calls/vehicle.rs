use glam::Vec3;
use mole_core::Owner;

use crate::{Load, STEP, Solid, over};

/// Vehicles stop this far from the middle of the plot along x, just outside the side fence.
pub const STREET: f32 = 14.0;
/// They come from this far away, and leave as far, in metres.
const FAR: f32 = 45.0;
const LEAVES: f32 = 6.0;
/// Rocks that a driver puts up with.
const PATIENCE: u32 = 4;
const HALF: Vec3 = Vec3::new(1.2, 1.4, 2.8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Seconds until it stops.
    Coming { left: f32 },
    /// Seconds since it stopped.
    Working { since: f32 },
    /// Seconds since it left.
    Leaving { since: f32 },
}

/// A truck or crane that drives along the side fence, from the caller's end of the plot.
#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    /// Where it stops.
    stand: Vec3,
    /// Along z: -1 when it comes from your end.
    way: f32,
    comes: f32,
    pub stage: Stage,
    /// Rocks that the driver still puts up with.
    pub patience: u32,
}

impl Vehicle {
    /// `comes` is the time from the call until it stops.
    pub(super) fn new(stand: Vec3, way: f32, comes: f32) -> Self {
        Self {
            stand,
            way,
            comes,
            stage: Stage::Coming { left: comes },
            patience: PATIENCE,
        }
    }

    /// Between its wheels.
    #[must_use]
    pub fn position(&self) -> Vec3 {
        // It brakes on the way in, and gains speed on the way out.
        let metres = match self.stage {
            Stage::Coming { left } => -FAR * squared(left / self.comes),
            Stage::Working { .. } => 0.0,
            Stage::Leaving { since } => FAR * squared(since / LEAVES),
        };
        self.stand + Vec3::Z * self.way * metres
    }

    /// Turn to the right, in radians. At 0 the cab is at the -Z end.
    #[must_use]
    pub fn yaw(&self) -> f32 {
        if self.way < 0.0 {
            0.0
        } else {
            std::f32::consts::PI
        }
    }

    pub(super) fn middle(&self) -> Vec3 {
        self.position() + Vec3::Y * HALF.y
    }

    pub(super) fn solid(&self, owner: Owner, id: u32) -> Solid {
        Solid {
            id,
            owner,
            at: self.middle(),
            half: HALF,
            yaw: self.yaw(),
        }
    }

    pub(super) fn leave(&mut self) {
        self.stage = Stage::Leaving { since: 0.0 };
    }

    /// Lets time pass. Returns whether it stopped in this step.
    pub(super) fn drive(&mut self) -> bool {
        match &mut self.stage {
            Stage::Coming { left } => {
                *left -= STEP;
                if over(*left) {
                    self.stage = Stage::Working { since: 0.0 };
                    return true;
                }
            }
            Stage::Working { since } | Stage::Leaving { since } => *since += STEP,
        }
        false
    }

    pub(super) fn gone(&self) -> bool {
        matches!(self.stage, Stage::Leaving { since } if since > LEAVES)
    }

    /// Something hit it. Returns whether the driver leaves because of that.
    pub(super) fn bumped(&mut self, load: Load) -> bool {
        self.patience = self.patience.saturating_sub(load.harm());
        let leaves = self.patience == 0 && !matches!(self.stage, Stage::Leaving { .. });
        if leaves {
            self.leave();
        }
        leaves
    }
}

fn squared(x: f32) -> f32 {
    x * x
}
