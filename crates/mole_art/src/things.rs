//! Stiff things that fly through a fight or stand in the gardens for it. The machines and the hands
//! have joints and stay in [`crate::tools`].

use crate::ao;
use crate::mesh::Mesh;
use crate::tools::{arms, calls, drops, house, repair, rock};
use glam::Vec3;

/// One line for each kind: middle and radius of a ball around it, and the function that builds it.
macro_rules! things {
    ($($(#[$doc:meta])* $kind:ident: ([$x:expr, $y:expr, $z:expr], $radius:expr), $mesh:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum ThingKind {
            $($(#[$doc])* $kind,)*
        }

        impl ThingKind {
            pub const ALL: &[Self] = &[$(Self::$kind),*];

            /// Middle and radius of a ball around it.
            pub fn ball(self) -> (Vec3, f32) {
                match self {
                    $(Self::$kind => (Vec3::new($x, $y, $z), $radius),)*
                }
            }

            fn build(self) -> Mesh {
                match self {
                    $(Self::$kind => $mesh,)*
                }
            }
        }
    };
}

// Add a new kind at the end of its own group. The groups are apart, so that two branches that add
// something do not meet in the same lines.
things! {
    // ---- What flies has its origin in its middle.
    /// Thrown by hand.
    Rock: ([0.0, 0.0, 0.0], 0.2), rock::build(4);
    /// Thrown by the catapult.
    Stone: ([0.0, 0.0, 0.0], 0.4), rock::boulder();
    Piano: ([0.0, 0.0, 0.0], 1.2), drops::piano();
    Bathtub: ([0.0, 0.0, 0.0], 1.2), drops::bathtub();

    // ---- Repairs.
    /// A pile of planks on the lawn, along X. The origin is on the ground.
    Planks: ([0.0, 0.0, 0.0], 1.2), repair::pile();
    /// Holds up a cracking room. It stands on its origin and is [`repair::SUPPORT`] metres high.
    Support: ([0.0, 1.2, 0.0], 1.4), repair::support();

    // ---- Cannon, laser and shields.
    /// Wheels and carriage of the potato cannon. The origin is on the ground.
    Cannon: ([0.0, 0.5, 0.4], 1.1), arms::cannon();
    /// Turns on the carriage. The origin is the pivot, [`arms::PIVOT`] metres above the lawn, and the
    /// mouth is [`arms::MOUTH`] metres ahead.
    CannonBarrel: ([0.0, 0.0, 0.0], 0.9), arms::cannon_barrel();
    Potato: ([0.0, 0.0, 0.0], 0.1), arms::potato();
    /// The stand of the laser. The origin is on the ground.
    Laser: ([0.0, 0.55, 0.0], 0.8), arms::laser();
    /// Turns on the stand. The origin is the pivot, [`arms::EYE`] metres above the lawn, and the lens
    /// is [`arms::LENS`] metres ahead.
    LaserHead: ([0.0, 0.0, 0.0], 0.65), arms::laser_head();
    /// A shot of the laser: one metre along +Y, to be stretched.
    Beam: ([0.0, 0.5, 0.0], 0.55), arms::beam();
    /// The thin line before a shot, made like the beam.
    BeamLine: ([0.0, 0.5, 0.0], 0.55), arms::beam_line();
    /// Where a beam ends.
    Glare: ([0.0, 0.0, 0.0], 0.16), arms::glare();
    /// The shields stand on the middle of their lower edge and look along -Z.
    Mattress: ([0.0, 0.95, 0.0], 1.3), arms::mattress();
    MattressTorn: ([0.0, 0.2, 0.5], 1.3), arms::mattress_torn();
    Mirror: ([0.0, 0.95, 0.0], 1.35), arms::mirror();
    MirrorBroken: ([0.0, 0.9, 0.0], 1.35), arms::mirror_broken();

    // ---- Animals.

    // ---- Garden tools.

    // ---- Tools from the house.
    TennisBall: ([0.0, 0.0, 0.0], 0.12), house::tennis_ball();
    TennisMachine: ([0.0, 0.8, 0.0], 1.4), house::tennis_machine();
    /// It turns about its origin.
    TennisBarrel: ([0.0, 0.0, 0.0], 0.8), house::tennis_barrel();
    /// The origin is the eye of whoever holds it.
    Vacuum: ([0.0, -0.3, -0.7], 1.0), house::vacuum();
    Washer: ([0.0, 0.8, 0.0], 1.4), house::washer();
    Magnet: ([0.0, 0.8, 0.0], 1.4), house::magnet();

    // ---- What comes by phone.
    /// Vehicles stand on their origin.
    WaterTruck: ([0.0, 1.4, 0.0], 3.6), calls::water_truck();
    /// A splash.
    Water: ([0.0, 0.5, 0.0], 1.0), calls::water();
    /// Without its arm, which is [`calls::ARM`] metres long.
    Crane: ([0.0, 1.4, 0.0], 3.6), calls::crane();
    CraneArm: ([0.0, 0.5 * calls::ARM, 0.0], 0.52 * calls::ARM), calls::crane_arm();
    /// 1 m long.
    Cable: ([0.0, 0.5, 0.0], 1.0), calls::cable();
    WreckingBall: ([0.0, 0.0, 0.0], 0.8), calls::wrecking_ball();
    Courier: ([0.0, 0.95, 0.0], 1.4), calls::courier();
}

impl ThingKind {
    /// Made of light: it throws no shadow and looks the same from far away.
    pub fn is_light(self) -> bool {
        matches!(self, Self::Beam | Self::BeamLine | Self::Glare)
    }
}

pub fn mesh(kind: ThingKind) -> Mesh {
    let mut mesh = kind.build();
    ao::bake(&mut mesh, 0.1, 0.8, 0.7);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_are_inside_their_ball() {
        for &kind in ThingKind::ALL {
            let (middle, radius) = kind.ball();
            for v in &mesh(kind).vertices {
                let far = v.position().distance(middle);
                assert!(far <= radius, "{kind:?} reaches {far} m");
            }
        }
    }
}
