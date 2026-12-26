//! Stiff things that fly through a fight or stand in the gardens for it. The machines and the hands
//! have joints and stay in [`crate::tools`].

use crate::animals;
use crate::ao;
use crate::mesh::Mesh;
use crate::tools::support::Roast;
use crate::tools::{arms, calls, drops, garden, guard, house, repair, rock, storm, support, toys};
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
    /// A single one along X. The origin is its middle.
    Plank: ([0.0, 0.0, 0.0], 0.8), repair::plank();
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
    /// A heap of soil, 1 m across. A mole of [`animals::AnimalKind::Mole`] fits into it.
    Molehill: ([0.0, 0.1, 0.0], 0.75), animals::hill();
    /// What a dog tears off a machine: a wheel on a broken board.
    MachinePart: ([0.0, 0.0, 0.0], 0.6), repair::machine_part();

    // ---- Garden tools.
    /// Up to 0.35 m high. What flies has its origin in its middle.
    Gnome: ([0.0, 0.0, 0.0], 0.2), garden::gnome();
    /// A little gnome with a lit fuse.
    Shard: ([0.0, 0.0, 0.0], 0.23), garden::shard();
    BowlingBall: ([0.0, 0.0, 0.0], 0.12), garden::bowling_ball();
    FlowerPot: ([0.0, 0.0, 0.0], 0.32), garden::flower_pot();
    /// Lies flat, with the handle to +Z.
    FryingPan: ([0.0, 0.0, 0.0], 0.32), garden::frying_pan();
    /// The fork without its rubber. The origin is on the ground.
    Slingshot: ([0.0, 0.8, 0.0], 1.15), garden::slingshot();
    /// A strap of rubber, one metre along +Y, to be stretched. It starts at [`garden::PRONGS`].
    Band: ([0.0, 0.5, 0.0], 0.55), garden::band();
    FireworkBox: ([0.0, 0.4, 0.0], 0.75), garden::firework_box();
    Rocket: ([0.0, 0.0, 0.05], 0.3), garden::rocket();
    Lawnmower: ([0.0, 0.4, 0.05], 0.8), garden::lawnmower();
    /// The thin jet of the garden hose, one metre along +Y, to be stretched.
    Jet: ([0.0, 0.5, 0.0], 0.65), garden::jet();
    /// Where a jet of water lands. The origin is on the ground.
    Splash: ([0.0, 0.1, 0.0], 0.5), garden::splash();
    /// These two are held in the hand, by a grip along Y at the origin.
    Nozzle: ([0.0, -0.1, 0.1], 0.6), garden::nozzle();
    LeafBlower: ([0.0, 0.05, -0.23], 0.45), garden::leaf_blower();
    /// One metre of wind with leaves along +Y, to be stretched.
    Gust: ([0.0, 0.5, 0.0], 0.62), garden::gust();

    // ---- Tools from the house.
    TennisBall: ([0.0, 0.0, 0.0], 0.12), house::tennis_ball();
    TennisMachine: ([0.0, 0.8, 0.0], 1.4), house::tennis_machine();
    /// It turns about its origin.
    TennisBarrel: ([0.0, 0.0, 0.0], 0.8), house::tennis_barrel();
    /// The origin is the eye of whoever holds it.
    Vacuum: ([0.0, -0.3, -0.7], 1.0), house::vacuum();
    Washer: ([0.0, 0.8, 0.0], 1.4), house::washer();
    Magnet: ([0.0, 0.8, 0.0], 1.4), house::magnet();

    // ---- Toys.
    /// It lies flat, and its origin is the middle of the mat.
    Trampoline: ([0.0, -0.05, 0.0], 0.6), toys::trampoline();
    /// The long spring below it, one metre along +Y, to be stretched.
    Spring: ([0.0, 0.5, 0.0], 0.55), toys::spring();
    /// Paint on a house. +Y points out of the wall, and it runs down towards -Z.
    Paint: ([0.0, 0.0, -0.1], 0.75), toys::paint();
    Balloon: ([0.0, 0.02, 0.0], 0.17), toys::balloon();

    // ---- What stops things before they hit.
    /// The origin is the middle of its hoop, with the handle to +Z and the bag below.
    ButterflyNet: ([0.0, -0.1, 0.4], 0.8), guard::net();
    CaughtBees: ([0.0, 0.0, 0.0], 0.22), guard::caught_bees();
    /// It lies flat around its origin, 2 m wide and 3 m long. A stretch makes it longer.
    Rug: ([0.0, 0.0, 0.0], 1.85), guard::rug();
    /// Lies along X in the arms. The origin is its middle.
    RugRolled: ([0.0, 0.0, 0.0], 0.68), guard::rug_rolled();
    /// The string to pull it, one metre along +Y, to be stretched.
    Cord: ([0.0, 0.5, 0.0], 0.55), guard::cord();
    /// The painted front of a house looks along -Z. The origin is on the ground.
    CardboardHouse: ([0.0, 1.25, 0.2], 2.0), guard::cardboard_house();
    CardboardTorn: ([0.0, 1.25, 0.2], 2.0), guard::cardboard_torn();
    /// Stands upright in the arms. The origin is its middle.
    CardboardFolded: ([0.0, 0.0, 0.0], 0.67), guard::cardboard_folded();

    // ---- What helps its owner.
    /// It stands on its origin, and its grate is 0.85 m high. The cook stands on +Z.
    Grill: ([0.0, 0.5, 0.0], 0.8), support::grill();
    /// With its lid on, in both arms. The origin is its middle.
    GrillFolded: ([0.0, 0.0, 0.0], 0.55), support::grill_folded();
    /// In a row on a grate at their origin.
    SausagePale: ([0.0, 0.05, 0.0], 0.28), support::sausages(Roast::Pale);
    SausageGolden: ([0.0, 0.05, 0.0], 0.28), support::sausages(Roast::Golden);
    SausageBlack: ([0.0, 0.05, 0.0], 0.28), support::sausages(Roast::Black);
    /// A jeep of 0.9 m with a flag. It stands on its origin.
    ToyCar: ([0.0, 0.5, 0.0], 0.78), support::toy_car();
    /// In both hands. The origin is its middle, and its aerial points ahead.
    RemoteControl: ([0.0, 0.1, 0.0], 0.38), support::remote_control();
    /// It stands on its origin and looks along -Z. A stretch lets it hop.
    PartySpeaker: ([0.0, 0.22, 0.0], 0.46), support::party_speaker();

    // ---- What comes by phone. Vehicles stand on their origin.
    WaterTruck: ([0.0, 1.4, 0.0], 3.6), calls::water_truck();
    /// The thick jet of the truck, one metre along +Y, to be stretched.
    Water: ([0.0, 0.5, 0.0], 0.75), calls::water();
    /// Without its arm, which is [`calls::ARM`] metres long.
    Crane: ([0.0, 1.4, 0.0], 3.6), calls::crane();
    CraneArm: ([0.0, 0.5 * calls::ARM, 0.0], 0.52 * calls::ARM), calls::crane_arm();
    /// 1 m long.
    Cable: ([0.0, 0.5, 0.0], 0.55), calls::cable();
    WreckingBall: ([0.0, 0.0, 0.0], 0.8), calls::wrecking_ball();
    Courier: ([0.0, 0.95, 0.0], 1.4), calls::courier();
    /// A ball of ice, larger than any real one.
    Hailstone: ([0.0, 0.0, 0.0], 0.24), storm::hailstone();
}

impl ThingKind {
    /// Light, water, wind, paint, crumbs and what lies flat throw no shadow, and nothing of them can be
    /// left out from afar. They come in rows, so this saves many draw calls.
    pub fn is_thin(self) -> bool {
        matches!(
            self,
            Self::Beam
                | Self::BeamLine
                | Self::Glare
                | Self::Gust
                | Self::Water
                | Self::Jet
                | Self::Splash
                | Self::Shard
                | Self::Hailstone
                | Self::Band
                | Self::Spring
                | Self::Paint
                | Self::Rug
                | Self::Cord
        )
    }

    /// Of the thicker things, these have the shadow of a person or of a grill below them already.
    pub fn throws_shadow(self) -> bool {
        !self.is_thin()
            && !matches!(
                self,
                Self::SausagePale
                    | Self::SausageGolden
                    | Self::SausageBlack
                    | Self::RemoteControl
                    | Self::PartySpeaker
                    | Self::GrillFolded
            )
    }

    /// How a stretch changes its size: upwards, or lengthwise for what lies flat.
    pub fn stretched(self, by: f32) -> Vec3 {
        match self {
            Self::Rug => Vec3::new(1.0, 1.0, by),
            _ => Vec3::new(1.0, by, 1.0),
        }
    }
}

pub fn mesh(kind: ThingKind) -> Mesh {
    let mut mesh = kind.build();
    ao::bake(&mut mesh, 0.1, 0.8, 0.7);
    mesh
}
