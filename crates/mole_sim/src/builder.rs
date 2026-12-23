//! Builds a level in parts, so that a browser can draw a picture between them.

use mole_levels::{House, Rules};
use rapier3d::parry::shape::Voxels;

use crate::{
    Sim, Soil,
    collapse::{Collapse, Ground},
    structure::Structure,
};

/// A level that is not ready yet. The largest part is the shape of the soil for the physics.
pub struct SimBuilder(Stage);

/// What is there so far.
enum Stage {
    Nothing,
    /// With the shape of the soil if an earlier level has left it.
    House(Structure, Option<Voxels>),
    Soil(Structure, Option<Voxels>, Soil),
    Ground(Structure, Soil, Box<Ground>),
    Unsettled(Box<Collapse>, Soil),
}

impl Default for SimBuilder {
    fn default() -> Self {
        Self(Stage::Nothing)
    }
}

impl SimBuilder {
    /// Builds the house of an old level afresh. It keeps what takes long: the pieces and the
    /// shape of the soil. The result is the same as that of a new builder.
    #[must_use]
    pub fn again(old: Sim) -> Self {
        let (structure, untouched) = old.into_start();
        Self(Stage::House(structure, Some(untouched)))
    }

    /// Builds the next part. Returns the level once all are there. Call it with the same house
    /// every time.
    ///
    /// # Panics
    /// If the house names a soil or material that `rules` does not have.
    /// `mole_levels::problems` finds that.
    pub fn step(&mut self, house: &House, rules: &Rules) -> Option<Sim> {
        self.0 = match std::mem::replace(&mut self.0, Stage::Nothing) {
            Stage::Nothing => Stage::House(Structure::new(house, rules), None),
            Stage::House(structure, untouched) => {
                let soil = Soil::new(&house.ground, rules, &structure.hollows);
                Stage::Soil(structure, untouched, soil)
            }
            Stage::Soil(structure, untouched, soil) => {
                let ground = Ground::new(&soil, untouched);
                Stage::Ground(structure, soil, Box::new(ground))
            }
            Stage::Ground(structure, soil, ground) => {
                Stage::Unsettled(Box::new(Collapse::new(structure, *ground)), soil)
            }
            Stage::Unsettled(mut collapse, soil) => {
                collapse.settle(&soil);
                return Some(Sim::from_parts(soil, *collapse, house, rules));
            }
        };
        None
    }
}

#[cfg(test)]
mod tests {
    use mole_levels::campaign;
    use rapier3d::math::{Pose, Vector};

    use super::*;
    use crate::{Claws, Intent};

    /// Digs the footings away and returns where every piece ends up.
    fn fall(sim: &mut Sim) -> Vec<Pose> {
        let claws = Claws {
            speed: 60.0,
            hardness: 9,
            radius: 1.0,
        };
        let feet: Vec<Vector> = sim.footings().collect();
        for foot in feet {
            sim.dig_at(foot - Vector::Y * 0.5, &claws);
        }
        // The shed takes up to 300 steps to fall. How fast it goes differs between processors.
        for _ in 0..300 {
            sim.step(&Intent::default());
        }
        (0..sim.pieces().len()).map(|i| sim.piece_pose(i)).collect()
    }

    #[test]
    fn a_house_built_again_falls_like_the_first() {
        let campaign = campaign().expect("levels load");
        let (house, rules) = (&campaign.houses[0], &campaign.rules);
        let mut first = Sim::new(house, rules);
        let fallen = fall(&mut first);
        assert!(first.damage_share() > 0.5, "{}", first.damage_share());

        let mut builder = SimBuilder::again(first);
        let mut again = loop {
            if let Some(sim) = builder.step(house, rules) {
                break sim;
            }
        };
        assert_eq!(again.damage_share(), 0.0);
        assert_eq!(fall(&mut again), fallen);
    }
}
