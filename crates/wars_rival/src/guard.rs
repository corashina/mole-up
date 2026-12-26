//! Stopping an attack at the right moment, by the rules of the player.

use wars_tools::{Attack, Intent, Item, Readiness, Tool};

use crate::math::Ground;
use crate::{Character, Doing, Rival, Scene};

/// They stand this close to where something comes down, in metres. The trampoline reaches a little
/// farther.
const CLOSE: f32 = 4.0;
/// They get there this long before the hit, in seconds.
const SPARE: f32 = 0.3;
/// They only look at what comes down this soon, in seconds.
const SOON: f32 = 4.0;
/// Seconds before the hit in which a perfect click and one that still helps fall.
const PERFECT: (f32, f32) = (0.15, 0.45);
const NEAR: (f32, f32) = (0.6, 0.95);

/// An attack that they want to stop.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Guard {
    id: u32,
    /// When they see it.
    begins: f32,
    /// They click this long before the hit, in seconds.
    click: f32,
    clicked: bool,
}

impl Character {
    /// When they would click before a hit, or `None` if they get it wrong.
    fn click(&self, luck: f32, when: f32) -> Option<f32> {
        let (perfect, near) = self.timing;
        let (first, last) = if luck < perfect {
            PERFECT
        } else if luck < perfect + near {
            NEAR
        } else {
            return None;
        };
        Some(first + (last - first) * when)
    }
}

impl Rival {
    /// Decides once for each new attack whether they will try to stop it, and does so. `None` while
    /// there is nothing to stop.
    pub(crate) fn guard(&mut self, scene: &Scene) -> Option<Intent> {
        const TOOL: Item = Item::Trampoline;
        let tools = scene.tools;
        if self.helps() || self.who.likes(TOOL) <= 0.0 || !tools.kit(self.owner).has(TOOL) {
            return None;
        }
        let attacks = tools.attacks(self.owner);
        self.weighed
            .retain(|id| attacks.iter().any(|a| a.flyer.id == *id));
        for attack in attacks.iter().filter(|a| a.is_steep() && a.left < SOON) {
            if !self.weighed.contains(&attack.flyer.id) {
                self.weighed.push(attack.flyer.id);
                self.weigh(attack, tools.readiness(self.owner, TOOL));
            }
        }
        let guard = self.guards.filter(|_| !tools.tied(self.me))?;
        let attack = attacks.iter().find(|a| a.flyer.id == guard.id);
        let Some(attack) = attack.filter(|_| tools.holds(self.me).is_none()) else {
            self.guards = None;
            return None;
        };
        if self.time() < guard.begins {
            return None;
        }
        self.drop_task();
        self.set_doing(Doing::Blocking);
        if self.at.ground_distance(attack.lands) > CLOSE
            && let Some(stand) = self.nav_point(attack.lands)
        {
            self.go_to(stand, true);
        } else {
            self.turn_to(attack.lands);
        }
        let clicks = !guard.clicked && attack.left <= guard.click;
        self.guards = Some(Guard {
            clicked: guard.clicked || clicks,
            ..guard
        });
        Some(Intent {
            tool: Tool::Item(TOOL),
            fire: clicks,
            ..self.intent()
        })
    }

    fn weigh(&mut self, attack: &Attack, readiness: Readiness) {
        let (sees, luck, when) = (self.rng.unit(), self.rng.unit(), self.rng.unit());
        let begins = self.time() + self.who.reaction;
        let way = (self.at.ground_distance(attack.lands) - CLOSE).max(0.0);
        let in_time = self.who.reaction + way / self.who.run + SPARE < attack.left;
        let free = self.guards.is_none() && readiness == Readiness::Ready;
        if !free || !in_time || sees >= self.who.alertness {
            return;
        }
        let click = self.who.click(luck, when);
        self.guards = click.map(|click| Guard {
            id: attack.flyer.id,
            begins,
            click,
            clicked: false,
        });
    }
}
