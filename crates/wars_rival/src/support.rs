//! How the neighbour cooks, drives the remote-controlled car and plays the party speaker, and what
//! they do when somebody else's music makes them dance.

use std::f32::consts::{PI, TAU};

use wars_core::Owner;
use wars_tools::{Cooking, Cue, Intent, Item, Readiness, STEP, Sent, Tool, Use, Vec3, World};

use crate::math::Ground;
use crate::mind::Wish;
use crate::rival::sees;
use crate::{Doing, Rival, Scene};

/// They stand this far from the grill, in metres, and on the side of their house.
const BESIDE: f32 = 1.1;
/// They go back to the grill when a sausage is this close to golden.
const CALLS: f32 = 0.6;
/// The longest that they stay at the grill and at the remote control, in seconds.
const COOKS: f32 = 12.0;
const DRIVES: f32 = 45.0;
/// The car goes home with so many things, or after this long, in seconds.
const ENOUGH: usize = 2;
const LONG: f32 = 18.0;
/// The car is home this far behind the fence, in metres.
const HOME: f32 = 2.5;
/// A car that drives less than this in [`STUCK`] seconds backs up for a moment.
const CRAWLS: f32 = 0.25;
const STUCK: f32 = 0.8;
const BACKS: f32 = 0.7;
/// They play when the other person is this close, in metres. The music reaches a little farther.
const NEAR: f32 = 12.0;

/// What they keep in mind while they cook, drive or play.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Memory {
    /// They will take the sausage off in time.
    watches: bool,
    /// Where the car was when they last looked, and when that was.
    car: Option<(Vec3, f32)>,
    backs_until: f32,
    /// When it set out.
    left_at: f32,
    /// Whether they click on this beat, once they know.
    beat: Option<bool>,
    /// Where they dance to.
    dances_to: Option<Vec3>,
}

impl Rival {
    /// Everything that they could do with their support tools now, and how much they want to.
    pub(crate) fn support(&self, scene: &Scene, world: &impl World) -> Vec<(Wish, f32)> {
        let (tools, owner) = (scene.tools, self.owner);
        let mut found = Vec::new();
        if self.helps() {
            return found;
        }
        let ready = |item| tools.readiness(owner, item) == Readiness::Ready;
        let like = |item| self.who.likes(item) * f32::from(u8::from(tools.kit(owner).has(item)));
        let grill = like(Item::Barbecue);
        if grill > 0.0 && tools.lies(owner, Item::Barbecue).is_some() {
            if self.sausage_calls(scene) {
                found.push((Wish::Cook, grill + 1.5));
            } else if tools.cooks(owner).is_none() && ready(Item::Barbecue) {
                found.push((Wish::Cook, grill + 0.3));
            }
        }
        let car = like(Item::RemoteCar);
        if car > 0.0 {
            if tools.out(owner, Item::RemoteCar).is_some() {
                found.push((Wish::Drive, car + 0.6));
            } else if ready(Item::RemoteCar) && self.loot(scene, self.at).is_some() {
                found.push((Wish::Drive, car));
            }
        }
        let party = like(Item::PartySpeaker);
        if party > 0.0 && ready(Item::PartySpeaker) && self.is_heard(scene, world) {
            found.push((Wish::Play, party));
        }
        found
    }

    /// Whether they should be at the grill now, because the sausage is nearly golden.
    pub(crate) fn sausage_calls(&self, scene: &Scene) -> bool {
        let cooks = scene.tools.cooks(self.owner);
        let soon = |cue: Cue| cue.close > CALLS;
        !self.helps() && self.memory.watches && cooks.is_some_and(|(_, cue)| soon(cue))
    }

    fn is_heard(&self, scene: &Scene, world: &impl World) -> bool {
        let eyes = crate::rival::EYES;
        !scene.foe.safe
            && scene.foe.at.distance(self.at) < NEAR
            && sees(world, self.at + eyes, scene.foe.at + eyes)
    }

    /// Where they stand for it.
    pub(crate) fn support_spot(&self, wish: Wish, scene: &Scene) -> Option<Vec3> {
        match wish {
            Wish::Cook => {
                let grill = scene.tools.lies(self.owner, Item::Barbecue)?;
                self.nav_point(grill + Vec3::Z * (BESIDE * self.owner.sign()))
            }
            _ => Some(self.at),
        }
    }

    /// Goes on at the grill. Returns false when they are done.
    pub(crate) fn cook(&mut self, scene: &Scene, intent: &mut Intent, since: f32) -> bool {
        let tools = scene.tools;
        let Some(grill) = tools.lies(self.owner, Item::Barbecue) else {
            return false;
        };
        self.turn_to(grill);
        self.set_doing(Doing::Loading);
        if since > COOKS {
            return false;
        }
        let Some(Use::Cook(does)) = tools.offer(self.me) else {
            // Out of reach, or the grill rests.
            return since < STEP * 10.0;
        };
        let now = match does {
            Cooking::PutOn | Cooking::SetUp => {
                let (perfect, near) = self.who.timing;
                self.memory.watches = self.rng.unit() < perfect + near;
                true
            }
            // They do something else until it is nearly done, or forget it.
            Cooking::TakeOff if !self.sausage_calls(scene) => return false,
            Cooking::TakeOff => {
                let cooks = tools.cooks(self.owner);
                cooks.is_some_and(|(_, cue)| cue.perfect)
            }
        };
        intent.act = now && !self.acted;
        true
    }

    /// What the car should fetch next, seen from a place.
    fn loot(&self, scene: &Scene, from: Vec3) -> Option<Vec3> {
        let (tools, foe) = (scene.tools, self.owner.other());
        let lying = tools.lying(foe).iter().map(|one| one.at);
        let pile = tools.has_pile(foe).then(|| tools.pile(foe));
        let far = |at: &Vec3| at.ground_distance(from);
        let nearest = lying.min_by(|a, b| far(a).total_cmp(&far(b)));
        nearest.or(pile)
    }

    /// Drives the car. Returns false when it is home, or lost.
    pub(crate) fn drive(&mut self, scene: &Scene, intent: &mut Intent, since: f32) -> bool {
        let (tools, now) = (scene.tools, self.time());
        intent.tool = Tool::Item(Item::RemoteCar);
        self.set_doing(Doing::Standing);
        let Some(car) = tools.out(self.owner, Item::RemoteCar) else {
            let ahead = if self.owner.sign() > 0.0 { 0.0 } else { PI };
            self.memory.car = None;
            self.memory.left_at = now;
            intent.fire = self.turn(ahead, 0.0) && !self.pressed;
            intent.yaw = self.yaw;
            return tools.readiness(self.owner, Item::RemoteCar) == Readiness::Ready && since < 1.5;
        };
        if !tools.drives(self.me) {
            intent.fire = !self.pressed;
            return since < DRIVES;
        }
        self.turn_to(car.at);
        intent.steer = self.steer(scene, car);
        since < DRIVES
    }

    fn steer(&mut self, scene: &Scene, car: Sent) -> [f32; 2] {
        let now = self.time();
        if now < self.memory.backs_until {
            return [-1.0, 0.6];
        }
        match self.memory.car {
            Some((at, since)) if now - since > STUCK => {
                self.memory.car = Some((car.at, now));
                if at.distance(car.at) < CRAWLS {
                    self.memory.backs_until = now + BACKS;
                }
            }
            None => self.memory.car = Some((car.at, now)),
            Some(_) => {}
        }
        let home = Vec3::new(car.at.x.clamp(-6.0, 6.0), 0.0, HOME * self.owner.sign());
        let full = car.cargo >= ENOUGH || car.cargo > 0 && now - self.memory.left_at > LONG;
        let goal = match self.loot(scene, car.at) {
            Some(loot) if !full => loot,
            _ => home,
        };
        let way = goal - car.at;
        let aside = (libm::atan2f(way.x, -way.z) - car.yaw + PI).rem_euclid(TAU) - PI;
        // Slowly around a corner, or it would drive in circles.
        let forward = if aside.abs() < 0.7 { 1.0 } else { 0.35 };
        [forward, (aside * 2.5).clamp(-1.0, 1.0)]
    }

    /// Plays the speaker. Returns false when the music is over.
    pub(crate) fn play(&mut self, scene: &Scene, intent: &mut Intent, since: f32) -> bool {
        let tools = scene.tools;
        intent.tool = Tool::Item(Item::PartySpeaker);
        self.set_doing(Doing::Standing);
        self.turn_to(scene.foe.at);
        intent.yaw = self.yaw;
        let ready = tools.readiness(self.owner, Item::PartySpeaker) == Readiness::Ready;
        if ready {
            self.memory.beat = None;
            intent.fire = !self.pressed;
            return since < 0.5;
        }
        let Some(Cue { perfect, .. }) = tools.cue(self.me) else {
            return false;
        };
        if !perfect {
            self.memory.beat = None;
            return true;
        }
        let (best, near) = self.who.timing;
        let luck = self.rng.unit();
        let hits = *self.memory.beat.get_or_insert(luck < best + near);
        intent.fire = hits && !self.pressed;
        true
    }

    /// Dances away to where no music is. `None` while there is none.
    pub(crate) fn dance(&mut self, scene: &Scene, world: &impl World) -> Option<Intent> {
        if self.helps() || !scene.tools.dances(self.me) {
            self.memory.dances_to = None;
            return None;
        }
        if !self.dodge(scene) {
            self.drop_task();
            let goal = self.memory.dances_to.or_else(|| self.cover(world));
            let goal = goal.unwrap_or(self.start);
            self.memory.dances_to = Some(goal);
            if self.go_to(goal, true) {
                self.set_doing(Doing::Standing);
            }
        }
        Some(self.intent())
    }

    /// Where a rock should land so that it meets the car of the other side.
    pub(crate) fn ahead_of_car(&self, scene: &Scene, at: Vec3) -> Vec3 {
        /// How long a rock is in the air, more or less, in seconds.
        const FLIES: f32 = 0.9;
        let movers = scene.tools.movers(self.owner);
        let mut near = movers.iter().filter(|one| one.at.ground_distance(at) < 0.1);
        let ahead = near.next().map_or(at, |one| at + one.velocity * FLIES);
        if Owner::of_side(ahead.z) == self.owner {
            ahead
        } else {
            at
        }
    }
}
