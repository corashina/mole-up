//! What the neighbour does about the player's animals: a rock beside them sends them home, and
//! bees are something to run from.

use mole_core::Owner;
use mole_tools::{AnimalKind, Threat, ThreatKind, Vec3, World};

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
        let threat = scene.tools.threats(self.owner).find(
            |threat| matches!(threat.kind, ThreatKind::Animal(kind) if kind != AnimalKind::Bees),
        )?;
        let reacts = |at: f32| now >= at;
        let mut noticed = self.noticed.iter().filter(|one| one.id == threat.id);
        noticed.find(|one| one.react_at.is_some_and(reacts))?;
        let at = scene.tools.animals(self.owner.other())?.at;
        let here = Owner::of_side(at.z) == self.owner;
        let eyes = self.at + EYES;
        // A little above the grass, or the lawn itself would hide them.
        let seen = sees(world, eyes, at.with_y(0.3));
        (here && seen && at.ground_distance(self.at) < THROW).then_some(at.on_ground())
    }

    /// Whether bees are too far behind to run from them any longer.
    pub(crate) fn has_lost(&self, danger: &Threat) -> bool {
        danger.kind == ThreatKind::Animal(AnimalKind::Bees)
            && danger.at.ground_distance(self.at) > FAR_BEHIND
    }

    /// Whether a danger that moves has come to the place where the neighbour ran to.
    pub(crate) fn is_caught_up(&self, goal: Vec3, danger: &Threat) -> bool {
        danger.kind == ThreatKind::Animal(AnimalKind::Bees)
            && danger.at.ground_distance(goal) < danger.radius + CLEARANCE
    }
}
