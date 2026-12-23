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
    /// Wheels and carriage of the potato cannon. The origin is on the ground.
    Cannon,
    /// Turns on the carriage. The origin is the pivot, [`arms::PIVOT`] metres above the lawn, and the
    /// mouth is [`arms::MOUTH`] metres ahead.
    CannonBarrel,
    Potato,
    /// The stand of the laser. The origin is on the ground.
    Laser,
    /// Turns on the stand. The origin is the pivot, [`arms::EYE`] metres above the lawn, and the lens
    /// is [`arms::LENS`] metres ahead.
    LaserHead,
    /// A shot of the laser: one metre along +Y, to be stretched.
    Beam,
    /// The thin line before a shot, made like the beam.
    BeamLine,
    /// Where a beam ends.
    Glare,
    /// The shields stand on the middle of their lower edge and look along -Z.
    Mattress,
    MattressTorn,
    Mirror,
    MirrorBroken,
}

impl ThingKind {
    pub const ALL: [Self; 18] = [
        Self::Rock,
        Self::Stone,
        Self::Piano,
        Self::Bathtub,
        Self::Planks,
        Self::Support,
        Self::Cannon,
        Self::CannonBarrel,
        Self::Potato,
        Self::Laser,
        Self::LaserHead,
        Self::Beam,
        Self::BeamLine,
        Self::Glare,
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
            Self::Cannon => (Vec3::new(0.0, 0.5, 0.4), 1.1),
            Self::CannonBarrel => (Vec3::ZERO, 0.9),
            Self::Potato => (Vec3::ZERO, 0.1),
            Self::Laser => (Vec3::Y * 0.55, 0.8),
            Self::LaserHead => (Vec3::ZERO, 0.65),
            Self::Beam | Self::BeamLine => (Vec3::Y * 0.5, 0.55),
            Self::Glare => (Vec3::ZERO, 0.16),
            Self::Mattress => (Vec3::Y * 0.95, 1.3),
            Self::MattressTorn => (Vec3::new(0.0, 0.2, 0.5), 1.3),
            Self::Mirror | Self::MirrorBroken => (Vec3::Y * 0.9, 1.35),
        }
    }

    /// Made of light: it throws no shadow and looks the same from far away.
    pub fn is_light(self) -> bool {
        matches!(self, Self::Beam | Self::BeamLine | Self::Glare)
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
        ThingKind::Cannon => arms::cannon(),
        ThingKind::CannonBarrel => arms::cannon_barrel(),
        ThingKind::Potato => arms::potato(),
        ThingKind::Laser => arms::laser(),
        ThingKind::LaserHead => arms::laser_head(),
        ThingKind::Beam => arms::beam(),
        ThingKind::BeamLine => arms::beam_line(),
        ThingKind::Glare => arms::glare(),
        ThingKind::Mattress => arms::mattress(),
        ThingKind::MattressTorn => arms::mattress_torn(),
        ThingKind::Mirror => arms::mirror(),
        ThingKind::MirrorBroken => arms::mirror_broken(),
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
