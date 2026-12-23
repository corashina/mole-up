//! Turns what the tools show into models of the renderer.

use mole_render::{Thing, ThingKind};
use mole_sim::MissileKind;
use mole_tools::{Model, Part};

/// Each [`Model`] gets a line here, with its `ThingKind`.
pub fn thing(part: &Part) -> Thing {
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
            Model::LyingPiano => ThingKind::Piano,
            Model::LyingBathtub => ThingKind::Bathtub,
            // Stand-ins until these have models of their own.
            Model::Slingshot => ThingKind::Support,
            Model::FireworkBox => ThingKind::Planks,
            Model::Lawnmower => ThingKind::Bathtub,
            Model::FlowerPot | Model::Splash => ThingKind::Stone,
            Model::FryingPan | Model::Rocket => ThingKind::Rock,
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
        },
        position: part.at.to_array(),
        rotation: turned([part.yaw, part.pitch, part.roll]),
        stretch: part.stretch,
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
        MissileKind::TennisBall => ThingKind::TennisBall,
        // Stand-ins until these have models of their own.
        MissileKind::BowlingBall
        | MissileKind::FlowerPot
        | MissileKind::Mower
        // Its house draws furniture, so this is never seen.
        | MissileKind::Furniture(_) => ThingKind::Stone,
        MissileKind::Gnome | MissileKind::Shard | MissileKind::FryingPan | MissileKind::Rocket => {
            ThingKind::Rock
        }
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

#[cfg(test)]
mod tests {
    use mole_sim::Vector;
    use mole_tools::Intent;

    use super::*;

    /// Turns a direction by a rotation.
    fn turn([x, y, z, w]: [f32; 4], v: Vector) -> Vector {
        let axis = Vector::new(x, y, z);
        v + axis.cross(axis.cross(v) + v * w) * 2.0
    }

    #[test]
    fn a_part_faces_where_a_person_with_the_same_turn_looks() {
        for (yaw, pitch) in [(0.0, 0.0), (0.7, 0.0), (0.0, 0.5), (-2.0, 0.4), (3.0, -0.3)] {
            let front = turn(turned([yaw, pitch, 0.0]), -Vector::Z);
            let look = Intent {
                yaw,
                pitch,
                ..Intent::default()
            }
            .look();
            assert!(front.distance(look) < 1e-5, "{yaw} {pitch}: {front} {look}");
        }
        let side = turn(turned([0.0, 0.0, 1.0]), Vector::X);
        assert!(side.y < -0.8, "its right side goes down: {side}");
    }
}
