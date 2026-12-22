//! Things guards leave in the ground: traps, water and smoke.

use crate::events::{GuardId, TrapId};
use crate::profile::{SMOKE, WATER};
use crate::{Action, Vec3, World};

/// A snap trap in the ground. The mole can see it and dig around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trap {
    pub id: TrapId,
    pub at: Vec3,
    pub placed_by: GuardId,
    /// Seconds until it can snap; 0 when armed.
    pub arming: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudKind {
    Water,
    Smoke,
}

/// Water or smoke spreading underground from where it was let in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloud {
    pub kind: CloudKind,
    pub at: Vec3,
    /// How far it has spread so far.
    pub radius: f32,
    pub source: GuardId,
    /// Seconds until it is gone.
    pub remaining: f32,
}

impl Cloud {
    pub(crate) fn new(kind: CloudKind, at: Vec3, source: GuardId) -> Self {
        Self {
            kind,
            at,
            radius: 0.5,
            source,
            remaining: kind.timing().0,
        }
    }

    pub(crate) fn step(&mut self, dt: f32) {
        let full = self.kind.action().moveset().radius;
        self.radius = (self.radius + dt * full / 2.0).min(full);
        self.remaining -= dt;
    }

    pub(crate) fn touches(&self, mole: Vec3, world: &impl World) -> bool {
        self.at.ground_distance(mole) <= self.radius
            && mole.depth() <= self.kind.action().moveset().depth
            && world.tunnels_connect(self.at, mole)
    }
}

impl CloudKind {
    /// Seconds it lasts, and seconds the mole can stay in it before taking a hit.
    pub(crate) fn timing(self) -> (f32, f32) {
        match self {
            Self::Water => WATER,
            Self::Smoke => SMOKE,
        }
    }

    fn action(self) -> Action {
        match self {
            Self::Water => Action::Hose,
            Self::Smoke => Action::Smoke,
        }
    }
}
