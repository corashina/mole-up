//! Stiff things that fly through a fight or stand in the gardens for it. The machines and the hands
//! have joints and stay in [`crate::tools`].

use crate::ao;
use crate::mesh::Mesh;
use crate::tools::{arms, drops, repair, rock};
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
    /// From the cannon.
    Potato,
    /// The carriage, on the ground. The barrel's origin is where it turns.
    Cannon,
    CannonBarrel,
    /// The stand, on the ground. The head's origin is where it turns.
    Laser,
    LaserHead,
    /// Light that burns, and the thin line before it. One metre upwards from the origin.
    Beam,
    BeamLine,
    /// Shields stand on their origin.
    Mattress,
    MattressTorn,
    Mirror,
    MirrorBroken,
}

impl ThingKind {
    pub const ALL: [Self; 17] = [
        Self::Rock,
        Self::Stone,
        Self::Piano,
        Self::Bathtub,
        Self::Planks,
        Self::Support,
        Self::Potato,
        Self::Cannon,
        Self::CannonBarrel,
        Self::Laser,
        Self::LaserHead,
        Self::Beam,
        Self::BeamLine,
        Self::Mattress,
        Self::MattressTorn,
        Self::Mirror,
        Self::MirrorBroken,
    ];

    /// Middle and radius of a ball around it.
    pub fn ball(self) -> (Vec3, f32) {
        match self {
            Self::Rock => (Vec3::ZERO, 0.2),
            Self::Stone => (Vec3::ZERO, 0.4),
            Self::Piano | Self::Bathtub => (Vec3::ZERO, 1.2),
            Self::Planks => (Vec3::ZERO, 1.2),
            Self::Support => (Vec3::Y * 1.2, 1.4),
            Self::Potato => (Vec3::ZERO, 0.2),
            Self::Cannon | Self::Laser => (Vec3::Y * 0.6, 1.2),
            Self::CannonBarrel | Self::LaserHead => (Vec3::ZERO, 1.2),
            Self::Beam | Self::BeamLine => (Vec3::Y * 0.5, 0.6),
            Self::Mattress | Self::MattressTorn | Self::Mirror | Self::MirrorBroken => {
                (Vec3::Y * 0.95, 1.4)
            }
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
        ThingKind::Potato => arms::potato(),
        ThingKind::Cannon => arms::cannon(),
        ThingKind::CannonBarrel => arms::barrel(),
        ThingKind::Laser => arms::laser(),
        ThingKind::LaserHead => arms::head(),
        ThingKind::Beam => arms::beam(0.07),
        ThingKind::BeamLine => arms::beam(0.012),
        ThingKind::Mattress => arms::mattress(false),
        ThingKind::MattressTorn => arms::mattress(true),
        ThingKind::Mirror => arms::mirror(false),
        ThingKind::MirrorBroken => arms::mirror(true),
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
