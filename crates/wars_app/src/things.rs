//! Turns what the tools show into models of the renderer.

use wars_render::{GRILL_SIDE, Thing, ThingKind};
use wars_sim::{MissileKind, Sim, Vector};
use wars_tools::{Model, Part};

/// Each [`Model`] gets a line here, with its `ThingKind`.
pub fn thing(part: &Part) -> Thing {
    let mut position = part.at.to_array();
    if part.model == Model::Grill {
        // It turns about its feet, and lies on the edge of its kettle.
        position[1] += GRILL_SIDE * part.roll.sin().abs();
    }
    Thing {
        kind: match part.model {
            Model::Planks => ThingKind::Planks,
            Model::WaterTruck => ThingKind::WaterTruck,
            Model::Water => ThingKind::Water,
            Model::Crane => ThingKind::Crane,
            Model::CraneArm => ThingKind::CraneArm,
            Model::Cable => ThingKind::Cable,
            Model::WreckingBall => ThingKind::WreckingBall,
            Model::Courier => ThingKind::Courier,
            Model::LyingStone => ThingKind::Stone,
            Model::Potato => ThingKind::Potato,
            Model::LyingPiano => ThingKind::Piano,
            Model::LyingBathtub => ThingKind::Bathtub,
            Model::Slingshot => ThingKind::Slingshot,
            Model::Band => ThingKind::Band,
            Model::FireworkBox => ThingKind::FireworkBox,
            Model::Lawnmower => ThingKind::Lawnmower,
            Model::FlowerPot => ThingKind::FlowerPot,
            Model::Jet => ThingKind::Jet,
            Model::Splash => ThingKind::Splash,
            Model::Gust => ThingKind::Gust,
            Model::FryingPan => ThingKind::FryingPan,
            Model::Rocket => ThingKind::Rocket,
            Model::Cannon => ThingKind::Cannon,
            Model::CannonBarrel => ThingKind::CannonBarrel,
            Model::Laser => ThingKind::Laser,
            Model::LaserHead => ThingKind::LaserHead,
            Model::Beam => ThingKind::Beam,
            Model::BeamLine => ThingKind::BeamLine,
            Model::Glare => ThingKind::Glare,
            Model::Mattress => ThingKind::Mattress,
            Model::MattressTorn => ThingKind::MattressTorn,
            Model::Mirror => ThingKind::Mirror,
            Model::MirrorBroken => ThingKind::MirrorBroken,
            Model::TennisMachine => ThingKind::TennisMachine,
            Model::TennisBarrel => ThingKind::TennisBarrel,
            Model::Vacuum => ThingKind::Vacuum,
            Model::Washer => ThingKind::Washer,
            Model::Magnet => ThingKind::Magnet,
            Model::Molehill => ThingKind::Molehill,
            Model::Trampoline => ThingKind::Trampoline,
            Model::Spring => ThingKind::Spring,
            Model::Paint => ThingKind::Paint,
            Model::ButterflyNet => ThingKind::ButterflyNet,
            Model::Caught(load) => flies(crate::fight::kind(load)),
            Model::CaughtBees => ThingKind::CaughtBees,
            Model::RugRolled => ThingKind::RugRolled,
            Model::Rug => ThingKind::Rug,
            Model::Cord => ThingKind::Cord,
            Model::CardboardHouse => ThingKind::CardboardHouse,
            Model::CardboardTorn => ThingKind::CardboardTorn,
            Model::CardboardFolded => ThingKind::CardboardFolded,
            Model::Grill => ThingKind::Grill,
            Model::GrillFolded => ThingKind::GrillFolded,
            Model::SausagePale => ThingKind::SausagePale,
            Model::SausageGolden => ThingKind::SausageGolden,
            Model::SausageBlack => ThingKind::SausageBlack,
            Model::ToyCar => ThingKind::ToyCar,
            Model::RemoteControl => ThingKind::RemoteControl,
            Model::Plank => ThingKind::Plank,
            Model::PartySpeaker => ThingKind::PartySpeaker,
        },
        position,
        rotation: turned([part.yaw, part.pitch, part.roll]),
        stretch: part.stretch,
    }
}

/// Paint lies this far out, so that it covers the frames of windows too, in metres.
const COVERS: f32 = 0.04;

/// Lays paint flat onto the wall or the slope of the roof on which it is. The rules know only straight
/// directions, and the middle of the balloon.
pub fn laid(sim: &Sim, paint: Part) -> Part {
    let (tilt, turn) = (paint.pitch.sin_cos(), paint.yaw.sin_cos());
    let out = Vector::new(-tilt.0 * turn.0, tilt.1, tilt.0 * turn.1);
    let Some(seen) = sim.look_at(paint.at + out * 0.6, -out, 1.0) else {
        return paint;
    };
    let normal = seen.normal;
    let level = normal.with_y(0.0).length() < 0.05;
    Part {
        at: seen.at + normal * COVERS,
        yaw: if level {
            paint.yaw
        } else {
            normal.x.atan2(-normal.z)
        },
        pitch: -normal.y.clamp(-1.0, 1.0).acos(),
        ..paint
    }
}

/// What the simulation lets fly.
pub fn flies(kind: MissileKind) -> ThingKind {
    match kind {
        MissileKind::Rock => ThingKind::Rock,
        MissileKind::Potato => ThingKind::Potato,
        MissileKind::Stone => ThingKind::Stone,
        MissileKind::Piano => ThingKind::Piano,
        MissileKind::Bathtub => ThingKind::Bathtub,
        MissileKind::Gnome => ThingKind::Gnome,
        MissileKind::Shard => ThingKind::Shard,
        MissileKind::BowlingBall => ThingKind::BowlingBall,
        MissileKind::FlowerPot => ThingKind::FlowerPot,
        MissileKind::FryingPan => ThingKind::FryingPan,
        MissileKind::Rocket => ThingKind::Rocket,
        MissileKind::Mower => ThingKind::Lawnmower,
        MissileKind::TennisBall => ThingKind::TennisBall,
        MissileKind::Balloon => ThingKind::Balloon,
        MissileKind::Hailstone => ThingKind::Hailstone,
        // Its house draws furniture, so this is never seen.
        MissileKind::Furniture(_) => ThingKind::Stone,
    }
}

/// The turn of a [`Part`], as x, y, z, w.
fn turned([yaw, pitch, roll]: [f32; 3]) -> [f32; 4] {
    let ((ys, yc), (xs, xc), (zs, zc)) = (
        (-yaw / 2.0).sin_cos(),
        (pitch / 2.0).sin_cos(),
        (-roll / 2.0).sin_cos(),
    );
    [
        yc * xs * zc + ys * xc * zs,
        ys * xc * zc - yc * xs * zs,
        yc * xc * zs - ys * xs * zc,
        yc * xc * zc + ys * xs * zs,
    ]
}
