//! Stiff things that fly through a fight or stand in the gardens for it. The machines and the hands
//! have joints and stay in [`crate::tools`].

use crate::ao;
use crate::mesh::Mesh;
use crate::tools::{drops, repair, rock};
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThingKind {
    /// Thrown by hand. The origin is the middle of everything that flies.
    Rock,
    /// Thrown by the catapult.
    Stone,
    Piano,
    Bathtub,
    /// A pile of planks on the lawn, along X. The origin is on the ground.
    Planks,
    /// Holds up a cracking room. It stands on its origin and is [`repair::SUPPORT`] metres high.
    Support,
}

impl ThingKind {
    pub const ALL: [Self; 6] = [
        Self::Rock,
        Self::Stone,
        Self::Piano,
        Self::Bathtub,
        Self::Planks,
        Self::Support,
    ];

    /// Middle and radius of a ball around it.
    pub fn ball(self) -> (Vec3, f32) {
        match self {
            Self::Rock => (Vec3::ZERO, 0.2),
            Self::Stone => (Vec3::ZERO, 0.4),
            Self::Piano | Self::Bathtub => (Vec3::ZERO, 1.2),
            Self::Planks => (Vec3::ZERO, 1.2),
            Self::Support => (Vec3::Y * 1.2, 1.4),
        }
    }
}

pub fn mesh(kind: ThingKind) -> Mesh {
    let mut mesh = match kind {
        ThingKind::Rock => rock::build(4),
        ThingKind::Stone => rock::boulder(),
        ThingKind::Piano => drops::piano(),
        ThingKind::Bathtub => drops::bathtub(),
        ThingKind::Planks => repair::pile(),
        ThingKind::Support => repair::support(),
    };
    ao::bake(&mut mesh, 0.1, 0.8, 0.7);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_are_inside_their_ball() {
        for kind in ThingKind::ALL {
            let (middle, radius) = kind.ball();
            for v in &mesh(kind).vertices {
                let far = v.position().distance(middle);
                assert!(far <= radius, "{kind:?} reaches {far} m");
            }
        }
    }
}
