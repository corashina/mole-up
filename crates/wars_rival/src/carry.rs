//! Carrying machines from the shed to the front garden, where they work.

use std::f32::consts::PI;

use wars_tools::{AHEAD, Intent, Item, Spot, Use, Vec3};

use crate::mind::Wish;
use crate::rival::{MOMENT, Rival, Task};
use crate::{Doing, Scene};

/// How much more they want this than their next attack, so that the machines come first.
const FIRST: f32 = 1.2;
/// How they stand at a machine in the shed, on the open side, in metres.
const BEFORE: f32 = 1.2;

impl Rival {
    /// Machines that they like and have not set up yet, and how much they want to.
    pub(crate) fn unpacks<'a>(
        &'a self,
        scene: &'a Scene,
    ) -> impl Iterator<Item = (Wish, f32)> + 'a {
        let waiting = scene.tools.waiting(self.owner);
        let likes = waiting.map(|item| (item, self.who.likes(item)));
        likes
            .filter(|(_, like)| *like > 0.0)
            .map(|(item, like)| (Wish::SetUp(item), like + FIRST))
    }

    /// Where they go first: to the machine, or with it to its place.
    pub(crate) fn way_to_set_up(&self, item: Item, scene: &Scene) -> Option<Vec3> {
        let back = Vec3::Z * self.owner.sign();
        let spot = if scene.tools.moves(self.owner) == Some(item) {
            scene.tools.usual_place(self.owner, item)? + back * AHEAD
        } else {
            scene.tools.place(self.owner, item)? - back * BEFORE
        };
        self.nav.nearest_open_point(spot)
    }

    /// Takes the machine, brings it to its place and puts it down towards the fence.
    pub(crate) fn set_up(
        &mut self,
        item: Item,
        task: &mut Task,
        scene: &Scene,
        intent: &mut Intent,
        since: f32,
    ) -> bool {
        self.set_doing(Doing::Loading);
        let offer = scene.tools.offer(self.owner);
        if scene.tools.moves(self.owner) != Some(item) {
            if !scene.tools.waits(self.owner, item) {
                // It stands in its place.
                return false;
            }
            intent.act = offer == Some(Use::Carry(item)) && !self.acted;
            return since < MOMENT;
        }
        let there = task.target != Vec3::ZERO;
        if !there {
            // The second half of the way, with the machine.
            let Some(goal) = self.way_to_set_up(item, scene) else {
                return false;
            };
            (task.target, task.stand) = (goal, goal);
            task.acting = None;
            task.began = self.time();
            return true;
        }
        let ahead = if self.owner.sign() > 0.0 { 0.0 } else { PI };
        let turned = self.turn(ahead, 0.0);
        intent.yaw = self.yaw;
        if offer == Some(Use::SetUp(item, Spot::Crowded)) && since > MOMENT / 2.0 {
            // Something else is there by now, so they look for room close by.
            let near = self.rng.near(task.target, 4.0);
            if let Some(goal) = self.nav.nearest_open_point(near) {
                task.stand = goal;
                task.acting = None;
            }
            return true;
        }
        intent.act = turned && offer == Some(Use::SetUp(item, Spot::Ready)) && !self.acted;
        since < 2.0 * MOMENT
    }
}
