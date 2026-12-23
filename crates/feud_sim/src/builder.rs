//! Builds a fight in parts, so that a browser can draw a picture between them.

use feud_levels::{House, Plot, Rules};
use rapier3d::parry::shape::Voxels;

use crate::{
    Sim, Soil,
    collapse::{Collapse, Ground},
    structure::Structure,
};

/// A fight that is not ready yet. The largest part is the shape of the soil for the physics.
pub struct SimBuilder(Stage);

/// What is there so far.
enum Stage {
    Nothing,
    /// With the shape of the soil if an earlier fight has left it.
    Houses(Structure, Option<Voxels>),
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
    /// Builds the houses of an old fight afresh. It keeps what takes long: the pieces and the
    /// shape of the soil. The result is the same as that of a new builder.
    #[must_use]
    pub fn again(old: Sim) -> Self {
        let (structure, untouched) = old.into_start();
        Self(Stage::Houses(structure, Some(untouched)))
    }

    /// Builds the next part. Returns the fight once all are there. Call it with the same
    /// houses every time: yours and the neighbour's.
    ///
    /// # Panics
    /// If a house names a material that `rules` does not have.
    /// `feud_levels::problems` finds that.
    pub fn step(&mut self, houses: [&House; 2], rules: &Rules) -> Option<Sim> {
        let plot = Plot::new(houses, rules);
        self.0 = match std::mem::replace(&mut self.0, Stage::Nothing) {
            Stage::Nothing => Stage::Houses(Structure::new(houses, &plot, rules), None),
            Stage::Houses(structure, untouched) => {
                let soil = Soil::new(&plot, &structure.hollows);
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
                return Some(Sim::from_parts(soil, *collapse, &plot));
            }
        };
        None
    }
}

#[cfg(test)]
mod tests {
    use feud_levels::campaign;
    use rapier3d::math::{Pose, Vector};

    use super::*;
    use crate::{Intent, Owner};

    /// Digs the footings away and returns where every piece ends up.
    fn fall(sim: &mut Sim) -> Vec<Pose> {
        let feet: Vec<Vector> = Owner::BOTH
            .iter()
            .flat_map(|owner| sim.footings(*owner))
            .collect();
        for foot in feet {
            sim.dig_at(foot - Vector::Y * 0.5, 1.0);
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
        let (houses, rules) = ([&campaign.houses[0]; 2], &campaign.rules);
        let mut first = Sim::new(houses, rules);
        let fallen = fall(&mut first);
        for owner in Owner::BOTH {
            let down = first.damage_share(owner);
            assert!(down > 0.5, "{down}");
        }

        let mut builder = SimBuilder::again(first);
        let mut again = loop {
            if let Some(sim) = builder.step(houses, rules) {
                break sim;
            }
        };
        assert_eq!(again.damage_share(Owner::You), 0.0);
        assert_eq!(fall(&mut again), fallen);
    }
}
