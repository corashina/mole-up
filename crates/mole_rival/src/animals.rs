//! What the neighbour does about the player's animals: a rock beside them sends them home, and
//! bees are something to run from.

use mole_tools::{Item, Threat, Vec3, World};

use crate::math::Ground;
use crate::rival::{CLEARANCE, EYES, sees};
use crate::{Rival, Scene};

/// They throw at animals up to this far away, in metres.
const THROW: f32 = 16.0;
/// Bees this far behind are forgotten.
const FAR_BEHIND: f32 = 5.0;

impl Rival {
    /// Where animals of the player are now that the neighbour has noticed and can see. A rock does
    /// nothing to bees.
    pub(crate) fn intruders(&self, scene: &Scene, world: &impl World) -> Option<Vec3> {
        let now = self.time();
        let noticed = |threat: &Threat| {
            let mut all = self.noticed.iter();
            all.any(|one| one.id == threat.id && one.react_at.is_some_and(|at| now >= at))
        };
        // A little above the grass, or the lawn itself would hide them.
        let sees = |threat: &Threat| sees(world, self.at + EYES, threat.at.with_y(0.3));
        let mut threats = scene.tools.threats(self.owner);
        let animals = threats.find(|threat| {
            matches!(threat.item, Item::Moles | Item::Dog | Item::Goats)
                && threat.at.ground_distance(self.at) < THROW
                && noticed(threat)
                && sees(threat)
        })?;
        Some(animals.at.on_ground())
    }

    /// Whether bees are too far behind to run from them any longer.
    pub(crate) fn has_lost(&self, danger: &Threat) -> bool {
        danger.item == Item::Bees && danger.at.ground_distance(self.at) > FAR_BEHIND
    }

    /// Whether a danger that moves has come to the place where the neighbour ran to.
    pub(crate) fn is_caught_up(&self, goal: Vec3, danger: &Threat) -> bool {
        danger.item == Item::Bees && danger.at.ground_distance(goal) < danger.radius + CLEARANCE
    }
}
