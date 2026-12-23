//! Stiff things that fly through a fight or stand in the gardens for it. The machines and the hands
//! have joints and stay in [`crate::tools`].

use crate::ao;
use crate::mesh::Mesh;
use crate::tools::{calls, drops, house, repair, rock};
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
    /// Vehicles stand on their origin.
    WaterTruck,
    /// A splash.
    Water,
    /// Without its arm, which is [`calls::ARM`] metres long.
    Crane,
    CraneArm,
    /// 1 m long.
    Cable,
    WreckingBall,
    Courier,
    TennisBall,
    TennisMachine,
    /// It turns about its origin.
    TennisBarrel,
    /// The origin is the eye of whoever holds it.
    Vacuum,
    Washer,
    Magnet,
}

impl ThingKind {
    pub const ALL: [Self; 19] = [
        Self::Rock,
        Self::Stone,
        Self::Piano,
        Self::Bathtub,
        Self::Planks,
        Self::Support,
        Self::WaterTruck,
        Self::Water,
        Self::Crane,
        Self::CraneArm,
        Self::Cable,
        Self::WreckingBall,
        Self::Courier,
        Self::TennisBall,
        Self::TennisMachine,
        Self::TennisBarrel,
        Self::Vacuum,
        Self::Washer,
        Self::Magnet,
    ];

    /// Middle and radius of a ball around it.
    pub fn ball(self) -> (Vec3, f32) {
        match self {
            Self::Rock => (Vec3::ZERO, 0.2),
            Self::Stone => (Vec3::ZERO, 0.4),
            Self::Piano | Self::Bathtub => (Vec3::ZERO, 1.2),
            Self::Planks => (Vec3::ZERO, 1.2),
            Self::Support => (Vec3::Y * 1.2, 1.4),
            Self::WaterTruck | Self::Crane => (Vec3::Y * 1.4, 3.6),
            Self::Water | Self::Cable => (Vec3::Y * 0.5, 1.0),
            Self::CraneArm => (Vec3::Y * 0.5 * calls::ARM, 0.52 * calls::ARM),
            Self::WreckingBall => (Vec3::ZERO, 0.8),
            Self::Courier => (Vec3::Y * 0.95, 1.4),
            Self::TennisBall => (Vec3::ZERO, 0.12),
            Self::TennisBarrel => (Vec3::ZERO, 0.8),
            Self::Vacuum => (Vec3::new(0.0, -0.3, -0.7), 1.0),
            Self::TennisMachine | Self::Washer | Self::Magnet => (Vec3::Y * 0.8, 1.4),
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
        ThingKind::WaterTruck => calls::water_truck(),
        ThingKind::Water => calls::water(),
        ThingKind::Crane => calls::crane(),
        ThingKind::CraneArm => calls::crane_arm(),
        ThingKind::Cable => calls::cable(),
        ThingKind::WreckingBall => calls::wrecking_ball(),
        ThingKind::Courier => calls::courier(),
        ThingKind::TennisBall => house::tennis_ball(),
        ThingKind::TennisMachine => house::tennis_machine(),
        ThingKind::TennisBarrel => house::tennis_barrel(),
        ThingKind::Vacuum => house::vacuum(),
        ThingKind::Washer => house::washer(),
        ThingKind::Magnet => house::magnet(),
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
