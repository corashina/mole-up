//! What the neighbour does with animals. A rock beside the player's animals sends them home, and
//! bees are something to run from. Their own animals go where they do the most harm.

use wars_core::Owner;
use wars_tools::{Item, Readiness, Threat, Vec3, World};

use crate::math::Ground;
use crate::rival::{CLEARANCE, EYES, sees, sees_wall};
use crate::{Rival, Scene};

/// They throw at animals up to this far away, in metres.
const THROW: f32 = 16.0;
/// Bees this far behind are forgotten.
const FAR_BEHIND: f32 = 5.0;

/// All animals that can be sent.
pub(crate) const ANIMALS: [Item; 4] = [Item::Moles, Item::Dog, Item::Goats, Item::Bees];

/// Animals to send now.
pub(crate) struct Outing {
    pub item: Item,
    /// Where to stand for that.
    pub stand: Vec3,
    /// The place to point at.
    pub target: Vec3,
}

/// Whether a rock beside them sends these animals home, or turns the car over.
pub(crate) fn can_scare(item: Item) -> bool {
    matches!(
        item,
        Item::Moles | Item::Dog | Item::Goats | Item::RemoteCar
    )
}

impl Rival {
    /// All their animals that are at home and have something to do.
    pub(crate) fn outings(&mut self, scene: &Scene, world: &impl World) -> Vec<Outing> {
        let owner = self.owner;
        let mut found = Vec::new();
        for item in ANIMALS {
            let there = scene.tools.kit(owner).has(item)
                && scene.tools.readiness(owner, item) == Readiness::Ready;
            if !there || self.who.likes(item) <= 0.0 {
                continue;
            }
            let Some(target) = self.prey(item, scene, world) else {
                continue;
            };
            let sees = |spot: &Vec3| sees_wall(world, *spot + EYES, target);
            if let Some(stand) = [self.at, self.start].into_iter().find(sees) {
                found.push(Outing {
                    item,
                    stand,
                    target,
                });
            }
        }
        found
    }

    /// What these animals should go for.
    fn prey(&mut self, item: Item, scene: &Scene, world: &impl World) -> Option<Vec3> {
        let foe = self.owner.other();
        match item {
            Item::Moles => self.weak_corner(scene.targets),
            Item::Goats => {
                let corner = self.weak_corner(scene.targets)?;
                let wall = world.wood(foe, corner).map(|wall| wall.at);
                // At a brick house they eat the planks, so the player can't repair for a while.
                let mut loot = scene.tools.loot().iter().filter(|loot| loot.owner == foe);
                let pile = || Some(loot.find(|loot| loot.item.is_none())?.at);
                wall.or_else(pile)
            }
            // Without a machine they can't attack, and without planks they can't repair.
            Item::Dog => {
                let loot = scene.tools.loot().iter().filter(|loot| loot.owner == foe);
                let best = loot.max_by_key(|loot| loot.item.is_some())?;
                Some(best.at)
            }
            _ => (!scene.foe.safe && Owner::of_side(scene.foe.at.z) == foe).then_some(scene.foe.at),
        }
    }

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
            can_scare(threat.item)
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
