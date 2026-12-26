//! The neighbour's body and memory: walking, aiming, dodging and carrying out a wish.

use std::f32::consts::{PI, TAU};

use wars_core::Owner;
use wars_tools::{
    Aim, Control, Intent, Item, Job, JobKind, MOST_CARRIED, Person, Readiness, STEP, Supply,
    Threat, Tool, Use, Vec3, Way, Weapon, Who, World, aim::aim,
};

use crate::animals::{ANIMALS, Outing, can_scare};
use crate::guard::Guard;
use crate::math::{Ground, Rng};
use crate::mind::{Facts, Wish, choose};
use crate::nav::PathFinder;
use crate::orders::{AROUND, Command, rest_after};
use crate::roster::MOODS;
use crate::support::Memory;
use crate::{Character, Doing, Event, NavGrid, Scene, Yard};

pub(crate) const EYES: Vec3 = Vec3::new(0.0, 1.6, 0.0);
const CHEST: Vec3 = Vec3::new(0.0, 0.9, 0.0);
/// Height at which they aim at a wall to bring down what is above.
const WAIST: f32 = 1.2;
/// Both sides get this long to look around before the neighbour attacks.
const PEACE: f32 = 10.0;
/// Seconds on the ground after a hit, and then without being hit again.
const DOWN: f32 = 3.0;
/// A little less than in the simulation, which decides whether a hit counts.
const SAFE: f32 = 2.9;
/// The neighbour looks for the player in every sixth step.
const LOOK_EVERY: u32 = 6;
/// Seconds for which the neighbour believes the player is still where they were seen last.
const MEMORY: f32 = 1.0;
/// Fastest turn, in radians per second.
const TURN: f32 = 7.0;
const STRIDE: f32 = 0.75;
/// Longest walk and longest repair before they think of something else.
const PATIENCE: f32 = 12.0;
/// What comes down below this height lies on the lawn.
const LAWN: f32 = 0.5;
/// Longest wait for something that should work at once.
const MOMENT: f32 = 1.5;
/// Distance from a wall or a machine at which they work on it.
const ARM: f32 = 1.0;
/// Seconds before they try a repair again that did not work.
const FORGET: f32 = 20.0;
/// They run to a cracking room from this far away, in metres.
const RESCUE: f32 = 7.0;
/// Two hits within this many seconds send them into hiding.
const SHAKEN: f32 = 20.0;
/// Destroying this share of the player's house within `PRIDE_TIME` seconds makes them dance.
const PRIDE: f32 = 0.05;
const PRIDE_TIME: f32 = 3.0;
const PRIDE_PAUSE: f32 = 25.0;
/// Seconds that they crouch to pick something up for a machine, and share of the usual pause after
/// that.
const PICK_UP: f32 = 0.4;
const NEXT_ONE: f32 = 0.15;
/// Share of new targets that are a cardboard house, while one stands.
const FOOLED: f32 = 1.0 / 3.0;
/// From the fence to where they put up their own cardboard house, how far from the middle of the
/// plot, and how long until they try again, in metres and seconds.
const PUTS_UP: f32 = 5.4;
const MIDDLE: f32 = 2.5;
const TRIES_AGAIN: f32 = 15.0;
/// They reach what lies this close to where they stand, in metres.
const REACH: f32 = 0.9;
/// They leave a shield where it is for this many seconds.
const SHIELD_PAUSE: f32 = 45.0;
/// They run after something that landed at most this long ago, and not again for `FETCH_PAUSE`.
const TOY_LASTS: f32 = 4.0;
const FETCH_PAUSE: f32 = 16.0;
/// Seconds that they look at what they have fetched.
const FETCH: f32 = 1.2;
/// Share of the usual rest of somebody who helps and has eaten a good sausage.
const WELL_FED: f32 = 0.6;
/// Seconds until somebody who forgets a repair walks away from it.
const DISTRACTED: f32 = 1.0;
/// A player who moved less than this counts as standing still.
const STILL: f32 = 1.5;
/// Animals are this much harder to notice than something that falls.
const SMALL: f32 = 0.65;
/// What they throw is above everybody's head after so many metres, and until then it passes a friend
/// at this distance.
const FRIENDS: f32 = 9.0;
const ASIDE: f32 = 0.9;
/// Room to spare beside something that lands.
pub(crate) const CLEARANCE: f32 = 0.7;

/// How to draw the neighbour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Where the feet are.
    pub at: Vec3,
    /// Turn to the right, in radians. At 0 they look along -Z.
    pub yaw: f32,
    pub doing: Doing,
    /// How long they have been doing it.
    pub seconds: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Task {
    wish: Wish,
    stand: Vec3,
    pub(crate) job: Option<Job>,
    /// What the shot goes for, before the miss is added.
    target: Vec3,
    /// Planks they had at the start.
    planks: u32,
    began: f32,
    /// When they arrived.
    acting: Option<f32>,
    /// They will walk away from this repair.
    forgets: bool,
    shot: Option<Shot>,
    /// When the machine got what it needs.
    served: Option<f32>,
}

impl Task {
    pub fn new(wish: Wish, stand: Vec3, target: Vec3, planks: u32, now: f32) -> Self {
        Self {
            wish,
            stand,
            job: None,
            target,
            planks,
            began: now,
            acting: None,
            forgets: false,
            shot: None,
            served: None,
        }
    }

    /// They hold the button of a tool down.
    fn holds_button(&self) -> bool {
        let shot = self.shot.as_ref();
        shot.is_some_and(|shot| shot.pressed.is_some() && shot.released.is_none())
    }
}

#[derive(Clone, Copy, Debug)]
struct Shot {
    aim: Aim,
    /// When they looked at the target.
    aimed: Option<f32>,
    /// The step in which the button went down, and the one in which it came up again.
    pressed: Option<u32>,
    released: Option<u32>,
}

/// Shots at one spot, which come closer each time.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Practice {
    pub spot: Vec3,
    pub shots: u32,
}

/// Something that is about to land, and when the neighbour reacts to it, if they do.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Noticed {
    pub id: u32,
    pub react_at: Option<f32>,
}

/// The computer's side of a fight.
pub struct Rival {
    pub(crate) owner: Owner,
    pub(crate) me: Who,
    /// What somebody of your family was asked to do.
    pub(crate) command: Option<Command>,
    /// Where people of their own side are, who must not be hit.
    pub(crate) friends: Vec<Vec3>,
    /// Somebody who helps found nothing to do for what they were asked.
    pub(crate) idle: bool,
    /// How they are now, with the weak point of the moment.
    pub(crate) who: Character,
    /// How they always are.
    usual: Character,
    next_mood: f32,
    pub(crate) start: Vec3,
    walls: Vec<(Vec3, Vec3)>,
    nav: NavGrid,
    finder: PathFinder,
    pub(crate) rng: Rng,
    events: Vec<Event>,
    steps: u32,

    pub(crate) at: Vec3,
    pub(crate) yaw: f32,
    pitch: f32,
    /// Share of their usual speed. See [`wars_tools::Tools::pace`].
    pace: f32,
    doing: Doing,
    doing_since: f32,
    since_footstep: f32,
    path: Vec<Vec3>,
    path_next: usize,
    path_goal: Option<(Vec3, u32)>,

    task: Option<Task>,
    last_wish: Option<Wish>,
    think_at: f32,
    /// What they run from, and where to.
    dodging: Option<(u32, Vec3)>,
    pub(crate) noticed: Vec<Noticed>,
    /// Attacks that they have thought about, and the one that they want to stop.
    pub(crate) weighed: Vec<((bool, u32), Item)>,
    pub(crate) guards: Option<Guard>,
    pub(crate) seen_foe: Option<(Vec3, f32)>,
    pub(crate) house_practice: Practice,
    foe_practice: Practice,
    next_foe_rock: f32,
    next_call: f32,
    next_hole: f32,
    next_pride: f32,
    /// Attacks since the last break.
    attacks: u32,
    /// Something that landed on their lawn, and when.
    toy: Option<(Vec3, f32)>,
    next_fetch: f32,
    next_shield: f32,
    /// When they may use a rare tool again.
    rests: Vec<(Item, f32)>,
    /// What last came down on their side.
    last_landing: Option<Vec3>,
    /// Repairs that did not work, and until when to leave them.
    given_up: Vec<(Job, f32)>,
    up_at: f32,
    last_hits: [f32; 2],
    /// Damage to the player's house and when it was noted.
    pride_mark: (f32, f32),
    /// The use key was down in the last step, and the fire button.
    pub(crate) acted: bool,
    pub(crate) pressed: bool,
    pub(crate) memory: Memory,
}

impl Rival {
    /// The same `seed` gives the same fight.
    pub fn new(owner: Owner, who: Character, yard: Yard, seed: u64) -> Self {
        let mut nav = NavGrid::new(yard.ground.0, yard.ground.1, 0.5);
        for &(min, max) in &yard.walls {
            nav.set_blocked(min, max, true);
        }
        Self {
            owner,
            me: owner.into(),
            command: None,
            friends: Vec::new(),
            idle: false,
            usual: who.clone(),
            who,
            next_mood: 0.0,
            start: yard.start,
            walls: yard.walls,
            nav,
            finder: PathFinder::default(),
            rng: Rng::new(seed),
            events: Vec::new(),
            steps: 0,
            at: yard.start,
            // Looks over the fence.
            yaw: if owner.sign() > 0.0 { 0.0 } else { PI },
            pitch: 0.0,
            pace: 1.0,
            doing: Doing::Standing,
            doing_since: 0.0,
            since_footstep: 0.0,
            path: Vec::new(),
            path_next: 0,
            path_goal: None,
            task: None,
            last_wish: None,
            think_at: 0.0,
            dodging: None,
            noticed: Vec::new(),
            weighed: Vec::new(),
            guards: None,
            seen_foe: None,
            house_practice: Practice::default(),
            foe_practice: Practice::default(),
            next_foe_rock: 0.0,
            next_call: 0.0,
            next_hole: 0.0,
            next_pride: 0.0,
            attacks: 0,
            toy: None,
            next_fetch: 0.0,
            next_shield: 0.0,
            rests: Vec::new(),
            last_landing: None,
            given_up: Vec::new(),
            up_at: 0.0,
            last_hits: [f32::NEG_INFINITY; 2],
            pride_mark: (0.0, 0.0),
            acted: false,
            pressed: false,
            memory: Memory::default(),
        }
    }

    /// The walkable side of the plot. Block cells here when rubble lands, and the neighbour walks
    /// around it.
    pub fn nav_mut(&mut self) -> &mut NavGrid {
        &mut self.nav
    }

    pub fn view(&self) -> View {
        View {
            at: self.at,
            yaw: self.yaw,
            doing: self.doing,
            seconds: self.time() - self.doing_since,
        }
    }

    /// What happened in the last step.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Whether a hit would do nothing, because the neighbour is down or only just up again.
    pub fn is_safe(&self) -> bool {
        self.time() < self.up_at + SAFE && self.last_hits[1].is_finite()
    }

    /// Something hit the neighbour. Returns false when it does nothing.
    pub fn knock_over(&mut self) -> bool {
        if self.is_safe() {
            return false;
        }
        let now = self.time();
        self.last_hits = [self.last_hits[1], now];
        self.up_at = now + DOWN;
        self.think_at = self.up_at;
        self.task = None;
        self.dodging = None;
        self.path_goal = None;
        self.set_doing(Doing::Down);
        true
    }

    /// Puts them where their limp body lies. Without a `yaw` they look wherever they did.
    pub fn move_to(&mut self, at: Vec3, yaw: Option<f32>) {
        self.at = at.on_ground();
        self.yaw = yaw.unwrap_or(self.yaw);
        self.path_goal = None;
        if self.doing == Doing::Down {
            // They stay down for as long as their body does.
            self.up_at = self.up_at.max(self.time() + STEP);
            self.think_at = self.up_at;
        }
    }

    /// Something of the player's came down on the neighbour's side: on the lawn, or at the house.
    pub fn landed(&mut self, at: Vec3) {
        self.last_landing = Some(at);
        let lawn = at.y < LAWN;
        if lawn && self.who.fetches && self.time() >= self.next_fetch && self.nav.is_open(at) {
            self.toy = Some((at.on_ground(), self.time()));
        }
    }

    pub(crate) fn time(&self) -> f32 {
        self.steps as f32 * STEP
    }

    pub(crate) fn set_doing(&mut self, doing: Doing) {
        if self.doing != doing {
            self.doing = doing;
            self.doing_since = self.time();
        }
    }

    /// Moves the neighbour forward by one step. Returns what the tools need to know about them.
    pub fn step(&mut self, scene: &Scene, world: &impl World) -> Person {
        let intent = self.live(scene, world);
        self.acted = intent.act;
        self.pressed = intent.fire;
        Person {
            intent,
            eye: self.at + EYES,
            down: self.doing == Doing::Down,
            coins: scene.coins,
        }
    }

    fn live(&mut self, scene: &Scene, world: &impl World) -> Intent {
        self.steps += 1;
        self.events.clear();
        self.pace = scene.tools.pace(self.me);
        self.change_mood();
        self.look(scene, world);
        self.notice(scene);
        let now = self.time();
        if now < self.up_at {
            return self.intent();
        }

        if let Some(intent) = self.dance(scene, world) {
            return intent;
        }
        let holds_button = self.task.is_some_and(|task| task.holds_button());
        if !holds_button && let Some(intent) = self.guard(scene) {
            return intent;
        }
        // A room falls soon after it cracks, so this can't wait for the end of a task.
        if !holds_button && self.steps.is_multiple_of(LOOK_EVERY) && self.room_is_urgent(scene) {
            self.task = None;
            self.think_at = now;
        }
        // Nor can a sausage.
        let cooks = self.task.is_some_and(|task| task.wish == Wish::Cook);
        if !holds_button && !cooks && self.sausage_calls(scene) {
            self.task = None;
            self.think_at = now;
        }
        // A toy can't wait either.
        if !holds_button && self.wants_toy() && self.task.is_none_or(|t| t.wish != Wish::Fetch) {
            self.task = None;
            self.think_at = now;
        }
        // Lets go of a machine before anything else.
        if let Some(held) = scene.tools.holds(self.me)
            && self
                .task
                .is_none_or(|t| t.wish != Wish::Use(held) && t.wish != Wish::Shield(held))
        {
            return Intent {
                act: !self.acted,
                ..self.intent()
            };
        }
        if !holds_button && self.dodge(scene) {
            return self.intent();
        }
        if self.task.is_none() && now >= self.think_at {
            self.task = if self.helps() {
                let task = self.obey(scene, world);
                self.idle = task.is_none();
                task
            } else {
                self.think(scene, world)
            };
            // Nothing to do, so think again soon instead of in every step.
            self.think_at = now + 0.3;
        }
        let Some(mut task) = self.task.take() else {
            if self.helps() {
                self.wait_for_orders();
                return self.intent();
            }
            // Gets ready at the best machine, so the player sees what is coming.
            if now < PEACE
                && let Some(best) = self.best_machine(scene)
                && let Some(spot) = self.machine_spot(scene, best)
                && !self.go_to(spot, false)
            {
                return self.intent();
            }
            self.stand_ready();
            return self.intent();
        };
        let mut intent = self.intent();
        if self.carry_out(&mut task, scene, &mut intent) {
            self.task = Some(task);
        } else {
            self.last_wish = Some(task.wish);
            let (calm, angry) = self.who.rest;
            let mut rest = calm + (angry - calm) * losing(scene);
            rest *= match task.wish {
                wish if self.helps() => rest_after(wish),
                Wish::RockAtHouse | Wish::RockAtFoe | Wish::ScareAnimals => 0.5,
                Wish::Gather(_) => NEXT_ONE,
                _ => 1.0,
            };
            if self.helps() && scene.tools.fed(self.owner) > 0.0 {
                rest *= WELL_FED;
            }
            self.think_at = now + rest * (0.7 + 0.6 * self.rng.unit());
        }
        intent
    }

    pub(crate) fn intent(&self) -> Intent {
        Intent {
            yaw: self.yaw,
            pitch: self.pitch,
            // What lies around is yours, unless you asked them to look after the machines.
            leaves: self.helps() && self.command != Some(Command::Machines),
            ..Intent::default()
        }
    }

    pub(crate) fn stand_ready(&mut self) {
        self.set_doing(Doing::Standing);
        if let Some((foe, _)) = self.seen_foe {
            self.turn_to(foe);
        }
    }

    /// Stops what they do, but a shot that has begun leaves first.
    pub(crate) fn drop_task(&mut self) {
        if !self.task.is_some_and(|task| task.holds_button()) {
            self.task = None;
        }
        self.think_at = self.up_at.max(self.time());
    }

    /// Somebody moody gets another weak point from time to time.
    fn change_mood(&mut self) {
        let now = self.time();
        if let Some(lasts) = self.usual.moods
            && now >= self.next_mood
        {
            self.next_mood = now + lasts;
            let mood = (self.rng.unit() * MOODS as f32) as usize;
            self.who = self.usual.in_mood(mood);
            self.attacks = 0;
            self.toy = None;
        }
    }

    fn wants_toy(&self) -> bool {
        self.toy
            .is_some_and(|(_, since)| self.time() - since < TOY_LASTS)
    }

    /// A shield that they can carry to a better place now.
    fn misplaced_shield(&self, scene: &Scene) -> Option<Item> {
        if self.time() < self.next_shield {
            return None;
        }
        let place = self.weak_place(scene)?;
        let mut shields = scene.tools.kit(self.owner).items();
        shields.find(|&item| {
            let body = scene.tools.body(self.owner, item);
            item.way() == Way::Shield
                && self.who.likes(item) > 0.0
                && body.is_some_and(|b| !b.broken() && b.at.ground_distance(place) > 2.5)
        })
    }

    /// Where a shield helps most: before the wall that was hit last.
    fn weak_place(&self, scene: &Scene) -> Option<Vec3> {
        let (min, max) = *self.walls.first()?;
        let front = if self.owner.sign() > 0.0 {
            min.z
        } else {
            max.z
        };
        let holes = scene.tools.jobs(self.owner);
        let hole = holes.filter(|j| j.kind == JobKind::Hole).last();
        let hit = hole.map(|j| j.at).or(self.last_landing);
        let x = hit?.x.clamp(min.x + 0.8, max.x - 0.8);
        // They stand behind it, and it needs a metre.
        Some(Vec3::new(x, 0.0, front - self.owner.sign() * 1.2))
    }

    /// Picks a shield up, walks to where it belongs and puts it down towards the fence.
    fn carry_shield(
        &mut self,
        item: Item,
        task: &mut Task,
        scene: &Scene,
        intent: &mut Intent,
        since: f32,
    ) -> bool {
        self.set_doing(Doing::Standing);
        let carries = scene.tools.holds(self.me) == Some(item);
        let there = self.at.ground_distance(task.target) < 0.3;
        if carries && !there {
            task.stand = task.target;
            task.acting = None;
            task.began = self.time();
            return true;
        }
        if carries {
            let ahead = if self.owner.sign() > 0.0 { 0.0 } else { PI };
            intent.act = self.turn(ahead, 0.0) && !self.acted;
            intent.yaw = self.yaw;
            return true;
        }
        let offered = scene.tools.offer(self.me) == Some(Use::TakeHold(item));
        intent.act = offered && !there && !self.acted;
        !there && since < MOMENT
    }

    // --- Senses -----------------------------------------------------------------------------

    fn look(&mut self, scene: &Scene, world: &impl World) {
        if !self.steps.is_multiple_of(LOOK_EVERY) {
            return;
        }
        let now = self.time();
        let foe = scene.foe.at;
        let eyes = self.at + EYES;
        if sees(world, eyes, foe + EYES) || sees(world, eyes, foe + CHEST) {
            self.seen_foe = Some((foe, now));
        }
        if scene.foe_damage - self.pride_mark.0 < PRIDE && now - self.pride_mark.1 > PRIDE_TIME {
            self.pride_mark = (scene.foe_damage, now);
        }
    }

    /// Decides once for each new threat whether the neighbour notices it.
    fn notice(&mut self, scene: &Scene) {
        // Without a radius it is only news, except for animals.
        let matters = |t: &Threat| t.radius > 0.0 || can_scare(t.item);
        let threats = || scene.tools.threats(self.owner).filter(matters);
        self.noticed.retain(|n| threats().any(|t| t.id == n.id));
        for threat in threats() {
            if self.noticed.iter().all(|n| n.id != threat.id) {
                let size = if can_scare(threat.item) { SMALL } else { 1.0 };
                let alert = self.rng.unit() < self.who.alertness * size;
                self.noticed.push(Noticed {
                    id: threat.id,
                    react_at: alert.then_some(self.steps as f32 * STEP + self.who.reaction),
                });
            }
        }
    }

    // --- Decisions --------------------------------------------------------------------------

    fn think(&mut self, scene: &Scene, world: &impl World) -> Option<Task> {
        let now = self.time();
        self.given_up.retain(|&(_, until)| now < until);
        let room = self.close_room(scene);
        let machine = self.nearest_job(scene, JobKind::Machine);
        let hole = self
            .nearest_job(scene, JobKind::Hole)
            .filter(|_| now >= self.next_hole);
        // The older of the hits that count.
        let first = self.last_hits[if self.who.nerves > 1 { 0 } else { 1 }];
        let shaken = now - first < SHAKEN && self.last_hits[1] + DOWN + 0.5 > now;
        let cover = if shaken { self.cover(world) } else { None };
        let foe = self
            .seen_foe
            .filter(|seen| now - seen.1 < MEMORY)
            .map(|seen| seen.0);
        let proud = scene.foe_damage - self.pride_mark.0 >= PRIDE && now >= self.next_pride;

        let animals = self.intruders(scene, world);
        let planks = scene.tools.planks(self.me);
        let mut outings = self.outings(scene, world);
        outings.retain(|one| self.rested(one.item));
        let mut tools = self.usable(scene);
        tools.extend(outings.iter().map(|one| one.item));
        let broken_machine = machine.and_then(|_| self.best_machine(scene));
        let mut errands = self.errands(scene);
        errands.extend(self.support(scene, world));
        let facts = Facts {
            may_attack: now >= PEACE,
            has_targets: !scene.targets.is_empty(),
            sees_foe: foe.is_some(),
            foe_is_fair: !scene.foe.safe && now >= self.next_foe_rock,
            tools: &tools,
            errands: &errands,
            shield: self.misplaced_shield(scene),
            cracking_room: room.is_some(),
            broken_machine: broken_machine.map(|item| self.who.likes(item)),
            hole: hole.is_some(),
            planks: planks > 0,
            shaken: cover.is_some(),
            proud,
            tired: self
                .who
                .breaks
                .is_some_and(|(after, _)| self.attacks >= after),
            toy: self.wants_toy(),
            doorbell: scene.coins > 0 && self.doorbell(scene).is_some(),
            animals: animals.is_some(),
            losing: losing(scene),
        };
        let wish = choose(facts, &self.who, self.last_wish, &mut self.rng)?;

        let mut task = Task::new(wish, self.at, Vec3::ZERO, planks, now);
        match wish {
            Wish::RockAtHouse => {
                task.target = self.pick_target(scene)?;
                task.stand = self.throwing_spot(Weapon::Rocks, task.target, world);
            }
            Wish::RockAtFoe => {
                self.next_foe_rock = now + self.who.player_pause;
                task.target = foe? + CHEST;
            }
            Wish::Use(item) if ANIMALS.contains(&item) => {
                let outing: Outing = outings.into_iter().find(|one| one.item == item)?;
                (task.stand, task.target) = (outing.stand, outing.target);
            }
            Wish::Use(item) if item.way() == Way::Machine => {
                task.target = self.pick_target(scene)?;
                task.stand = self.machine_spot(scene, item)?;
            }
            Wish::Gather(supply) => task.stand = self.nearest_supply(scene, supply)?,
            Wish::Load(item) | Wish::SwitchOn(item) => {
                task.stand = self.machine_spot(scene, item)?;
            }
            Wish::PutUp(item) => {
                self.rests.retain(|(other, _)| *other != item);
                self.rests.push((item, now + TRIES_AGAIN));
                let x = (self.rng.unit() * 2.0 - 1.0) * MIDDLE;
                let place = Vec3::new(x, 0.0, PUTS_UP * self.owner.sign());
                task.stand = self.nav.nearest_open_point(place)?;
            }
            Wish::Cook | Wish::Drive | Wish::Play => {
                task.stand = self.support_spot(wish, scene)?;
            }
            Wish::Use(item) if item.way() == Way::Hand => {
                task.target = self.pick_target(scene)?;
                task.stand = self.throwing_spot(weapon(item)?, task.target, world);
            }
            Wish::Use(item) => {
                // Soon again if this call does not work out.
                self.next_call = now + 5.0;
                (task.stand, task.target) = self.place_to_mark(item, scene, world)?;
            }
            Wish::Shield(item) => {
                self.next_shield = now + SHIELD_PAUSE;
                let at = scene.tools.body(self.owner, item)?.at;
                task.stand = self.nav.nearest_open_point(at)?;
                task.target = self.nav.nearest_open_point(self.weak_place(scene)?)?;
            }
            Wish::SaveRoom | Wish::FixMachine | Wish::FixHole => {
                task.forgets = wish != Wish::SaveRoom
                    && self.who.forgets > 0.0
                    && self.rng.unit() < self.who.forgets;
                let (job, spot) = match wish {
                    Wish::SaveRoom => room,
                    Wish::FixMachine => machine,
                    _ => hole,
                }?;
                task.job = Some(job);
                task.stand = spot;
            }
            Wish::FetchPlanks => {
                task.stand = self.nav.nearest_open_point(scene.tools.pile(self.owner))?
            }
            Wish::Hide => {
                task.stand = cover?;
                self.events.push(Event::Hides);
            }
            Wish::ScareAnimals => task.target = self.ahead_of_car(scene, animals?),
            Wish::Gloat => {
                self.next_pride = now + PRIDE_PAUSE;
                self.events.push(Event::Gloats);
            }
            Wish::Rest => {
                self.attacks = 0;
                task.stand = self.start;
            }
            Wish::Stroll => {
                let spot = self.rng.near(self.at, 5.0);
                task.stand = if self.nav.is_open(spot) {
                    spot
                } else {
                    self.start
                };
            }
            Wish::Answer => {
                task.stand = self.nav.nearest_open_point(self.doorbell(scene)?)?;
            }
            Wish::Fetch => {
                task.stand = self.nav.nearest_open_point(self.toy.take()?.0)?;
                self.next_fetch = now + FETCH_PAUSE;
            }
        }
        Some(task)
    }

    /// The same spot again, or after some shots another one, mostly close by. Now and then it is
    /// the player's catapult instead of the house.
    fn pick_target(&mut self, scene: &Scene) -> Option<Vec3> {
        if let Some(spot) = self.painted(scene) {
            if self.house_practice.spot != spot {
                self.house_practice = Practice { spot, shots: 0 };
            }
            return Some(spot);
        }
        let old = self.house_practice;
        let machines = foe_machines(scene, self.owner.other());
        let nearest = |away: f32| {
            let far = |t: &Vec3| t.distance(old.spot);
            let others = scene.targets.iter().copied().filter(|t| far(t) >= away);
            others.min_by(|a, b| far(a).total_cmp(&far(b)))
        };
        let decoy = scene.tools.decoy(self.owner.other());
        let stands = machines.contains(&old.spot)
            || decoy == Some(old.spot)
            || nearest(0.0)?.distance(old.spot) < 0.5;
        if (1..self.who.stubborn).contains(&old.shots) && stands {
            return Some(old.spot);
        }
        let spot = if let Some(decoy) = self.fooled(scene) {
            decoy
        } else if !machines.is_empty() && self.rng.unit() < self.who.spite {
            let i = (self.rng.unit() * machines.len() as f32) as usize;
            machines[i.min(machines.len() - 1)]
        } else if old.shots > 0 && self.rng.unit() < 0.6 {
            nearest(0.5).or(nearest(0.0))?
        } else if self.rng.unit() < self.who.cunning {
            self.weak_corner(scene.targets)?
        } else {
            let i = (self.rng.unit() * scene.targets.len() as f32) as usize;
            scene.targets[i.min(scene.targets.len() - 1)]
        };
        self.house_practice = Practice { spot, shots: 0 };
        Some(spot)
    }

    /// The part of the other house that their own side has just painted.
    pub(crate) fn painted(&self, scene: &Scene) -> Option<Vec3> {
        let paint = scene.tools.paint(self.owner).filter(|p| p.is_fresh())?;
        let far = |target: &Vec3| target.distance(paint.at);
        let targets = scene.targets.iter().copied();
        targets
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .filter(|target| far(target) < AROUND)
    }

    /// Where the courier rings for them.
    fn doorbell(&self, scene: &Scene) -> Option<Vec3> {
        let mut threats = scene.tools.threats(self.owner);
        threats.find(|t| t.item == Item::Pizza).map(|t| t.at)
    }

    /// Where to stand for a call, and what to point the phone at.
    fn place_to_mark(
        &mut self,
        item: Item,
        scene: &Scene,
        world: &impl World,
    ) -> Option<(Vec3, Vec3)> {
        if !item.needs_mark() {
            return Some((self.at, scene.targets.first().copied()?));
        }
        if item == Item::Plane
            && let Some(decoy) = self.fooled(scene)
            && sees(world, self.at + EYES, decoy)
        {
            return Some((self.at, decoy));
        }
        let corner = self.weak_corner(scene.targets)?;
        let out = Vec3::new(corner.x.signum(), 0.0, 0.0) + Vec3::Z * self.owner.sign();
        // How good each place is, the best one first.
        let mut places: Vec<(f32, Vec3)> = match item {
            // Soft ground does the most below a corner.
            Item::WaterTruck => [corner, corner * Vec3::new(-1.0, 1.0, 1.0)]
                .iter()
                .zip([0.0, 1.0])
                .map(|(c, turn)| (turn, (*c + out * 0.4).with_y(0.05)))
                .collect(),
            // The ball swings against walls.
            Item::Crane => {
                let walls = scene.targets.iter().filter(|t| (1.0..5.0).contains(&t.y));
                walls.map(|t| (t.distance(corner), *t)).collect()
            }
            // Wind and ice reach the whole house, so the middle of it is best.
            _ if item.storm().is_some() => {
                let middle = |t: &Vec3| Vec3::new(t.x, 0.0, 0.0).length();
                scene.targets.iter().map(|t| (middle(t), *t)).collect()
            }
            // The load of the plane falls from above.
            _ => scene.targets.iter().map(|t| (-t.y, *t)).collect(),
        };
        places.sort_by(|a, b| a.0.total_cmp(&b.0));
        [self.at, self.start].into_iter().find_map(|spot| {
            let mut places = places.iter().map(|place| place.1);
            let seen = places.find(|&place| sees_wall(world, spot + EYES, place))?;
            Some((spot, seen))
        })
    }

    /// The lowest wall at one of the two front corners. The rooms above come down with it.
    pub(crate) fn weak_corner(&mut self, targets: &[Vec3]) -> Option<Vec3> {
        let low = targets.iter().copied().reduce(Vec3::min)?;
        let high = targets.iter().copied().reduce(Vec3::max)?;
        let x = if self.rng.unit() < 0.5 { low.x } else { high.x };
        // The front is the side near the fence, which is at z = 0.
        let z = if low.z > 0.0 { low.z } else { high.z };
        let corner = Vec3::new(x, WAIST, z);
        let far = |t: &Vec3| t.distance(corner);
        let nearest = targets.iter().copied();
        nearest.min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Somewhere close by with a free view of the target.
    pub(crate) fn throwing_spot(
        &mut self,
        weapon: Weapon,
        target: Vec3,
        world: &impl World,
    ) -> Vec3 {
        for _ in 0..8 {
            let spot = self.rng.near(self.at, 5.0);
            if self.nav.is_open(spot) && self.can_hit(weapon, spot, target, world) {
                return spot;
            }
        }
        self.start
    }

    /// Whether they reach the target from there, with free sight and no friend in the way.
    pub(crate) fn can_hit(
        &self,
        weapon: Weapon,
        stand: Vec3,
        target: Vec3,
        world: &impl World,
    ) -> bool {
        let eyes = stand + EYES;
        self.is_clear(stand, target)
            && aim(weapon, eyes, low(weapon, target)).is_some()
            && sees_wall(world, eyes, target)
    }

    /// Whether none of their own side stands before them.
    fn is_clear(&self, stand: Vec3, target: Vec3) -> bool {
        let way = (target - stand).on_ground().normalize_or_zero();
        self.friends.iter().all(|friend| {
            let friend = (*friend - stand).on_ground();
            let ahead = friend.dot(way);
            !(0.0..FRIENDS).contains(&ahead) || (friend - way * ahead).length() > ASIDE
        })
    }

    /// Whether they can stand there.
    pub(crate) fn is_open(&self, at: Vec3) -> bool {
        self.nav.is_open(at)
    }

    /// Whether they look at a place, seen from above.
    pub(crate) fn looks_at(&self, at: Vec3) -> bool {
        let way = at - self.at;
        let left = (libm::atan2f(way.x, -way.z) - self.yaw + PI).rem_euclid(TAU) - PI;
        left.abs() < 0.05
    }

    /// The cardboard house of the other side, if they take it for the real one now.
    pub(crate) fn fooled(&mut self, scene: &Scene) -> Option<Vec3> {
        let decoy = scene.tools.decoy(self.owner.other())?;
        (self.rng.unit() < FOOLED).then_some(decoy)
    }

    /// The closest place to this one where they can stand.
    pub(crate) fn nav_point(&self, at: Vec3) -> Option<Vec3> {
        self.nav.nearest_open_point(at)
    }

    /// Tools that they can use now. While something large is on its way, that is none, so the player
    /// never has to run from two of them.
    fn usable(&self, scene: &Scene) -> Vec<Item> {
        let (tools, owner) = (scene.tools, self.owner);
        let kit = || tools.kit(owner).items();
        let coming = |item: Item| {
            item.way() == Way::Phone
                && item.needs_mark()
                && matches!(tools.readiness(owner, item), Readiness::OnItsWay(_))
        };
        if kit().any(coming) {
            return Vec::new();
        }
        let ready = |item: &Item| {
            let paid = item.way() != Way::Phone
                || scene.coins >= tools.price(owner, *item) && self.time() >= self.next_call;
            let ready = tools.readiness(owner, *item) == Readiness::Ready;
            let elsewhere = ANIMALS.contains(item);
            paid && ready && !elsewhere && self.rested(*item) && weapon(*item).is_some()
        };
        kit().filter(ready).collect()
    }

    /// What their machines need: something to shoot, or somebody to switch them on.
    pub(crate) fn errands(&self, scene: &Scene) -> Vec<(Wish, f32)> {
        let (tools, owner) = (scene.tools, self.owner);
        let carried: u32 = Supply::ALL.iter().map(|s| tools.carries(self.me, *s)).sum();
        let mut found = Vec::new();
        for item in tools.kit(owner).items() {
            let like = self.who.likes(item);
            let away = tools.body(owner, item).is_some_and(|body| body.away);
            let works = tools.readiness(owner, item) != Readiness::Broken && !away;
            if like <= 0.0 || !works {
                continue;
            }
            if matches!(item, Item::CardboardHouse | Item::Barbecue) {
                let ready = tools.readiness(owner, item) == Readiness::Ready;
                if ready && tools.lies(owner, item).is_none() && self.rested(item) {
                    found.push((Wish::PutUp(item), like + 0.3));
                }
                continue;
            }
            match item.control() {
                Control::Automatic if !tools.is_on(owner, item) => {
                    found.push((Wish::SwitchOn(item), like + 0.4));
                }
                Control::Loaded(supply) => {
                    let Some([loads, most]) = tools.ammo(owner, item) else {
                        continue;
                    };
                    let has = tools.carries(self.me, supply);
                    // They set out when it is nearly empty, and then make the way worth it.
                    let more = (loads <= 1 || has > 0)
                        && carried < MOST_CARRIED
                        && loads + has < most
                        && self.nearest_supply(scene, supply).is_some();
                    // The emptier it is, the more it matters.
                    let empty = 1.0 - loads as f32 / most as f32;
                    if more {
                        found.push((Wish::Gather(supply), like - 0.2 + 0.4 * empty));
                    }
                    // Not every single stone is worth the way.
                    if has > 0 && loads < most && (!more || loads == 0 && has > 1) {
                        found.push((Wish::Load(item), like + 0.3 * empty));
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// Where to stand to pick up the closest thing of this kind.
    pub(crate) fn nearest_supply(&self, scene: &Scene, supply: Supply) -> Option<Vec3> {
        let lying = scene.tools.lying(self.owner).iter();
        let spots = lying.filter(|one| one.supply == supply).filter_map(|one| {
            let spot = self.nav.nearest_open_point(one.at)?;
            (spot.ground_distance(one.at) < REACH).then_some(spot)
        });
        let far = |spot: &Vec3| spot.ground_distance(self.at);
        spots.min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Whether enough time passed since they used this rare tool.
    fn rested(&self, item: Item) -> bool {
        let mut rests = self.rests.iter();
        rests.all(|(other, until)| *other != item || self.time() >= *until)
    }

    /// The machine they like best of those they brought.
    fn best_machine(&self, scene: &Scene) -> Option<Item> {
        let machines = scene.tools.kit(self.owner).items();
        machines
            .filter(|item| item.way() == Way::Machine)
            .filter(|item| self.who.likes(*item) > 0.0)
            .max_by(|a, b| self.who.likes(*a).total_cmp(&self.who.likes(*b)))
    }

    /// Where to stand to use a machine: behind it, seen from the fence.
    pub(crate) fn machine_spot(&self, scene: &Scene, item: Item) -> Option<Vec3> {
        let at = match item {
            Item::Catapult => scene.tools.catapult(self.owner).at,
            _ => scene.tools.body(self.owner, item)?.at,
        };
        let behind = Vec3::Z * (self.owner.sign() * ARM);
        self.nav.nearest_open_point(at + behind)
    }

    /// Where to stand for a repair, or `None` when it is out of reach from the garden.
    fn work_spot(&self, job: &Job) -> Option<Vec3> {
        let spot = self.nav.nearest_open_point(job.at + job.out * ARM)?;
        // A little closer than needed, so a small step aside does not matter.
        ((spot + EYES).distance(job.at) < job.reach() - 0.2).then_some(spot)
    }

    /// Whether they should drop everything for a room that cracks close by.
    fn room_is_urgent(&self, scene: &Scene) -> bool {
        let repairs = match self.command {
            Some(command) => command == Command::Repair,
            None => !self.helps() && self.who.repair_pause.is_some(),
        };
        repairs
            && self.task.is_none_or(|t| t.wish != Wish::SaveRoom)
            && self.close_room(scene).is_some()
    }

    /// The nearest cracking room that they may still reach in time, and where to stand.
    fn close_room(&self, scene: &Scene) -> Option<(Job, Vec3)> {
        self.nearest_job(scene, JobKind::Cracking)
            .filter(|(_, spot)| spot.ground_distance(self.at) < RESCUE)
    }

    pub(crate) fn nearest_job(&self, scene: &Scene, kind: JobKind) -> Option<(Job, Vec3)> {
        let far = |spot: Vec3| spot.ground_distance(self.at);
        scene
            .tools
            .jobs(self.owner)
            .filter(|j| j.kind == kind && !self.given_up.iter().any(|g| same(&g.0, j)))
            .filter_map(|j| Some((*j, self.work_spot(j)?)))
            .min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
    }

    /// The nearest place beside a wall where the player can't see them.
    pub(crate) fn cover(&self, world: &impl World) -> Option<Vec3> {
        let foe = self.seen_foe?.0 + EYES;
        let mut best: Option<Vec3> = None;
        for &(min, max) in &self.walls {
            let middle = min.lerp(max, 0.5);
            let xs = [min.x - 0.8, middle.x, max.x + 0.8];
            let zs = [min.z - 0.8, middle.z, max.z + 0.8];
            for (i, x) in xs.into_iter().enumerate() {
                for (j, z) in zs.into_iter().enumerate() {
                    let spot = Vec3::new(x, 0.0, z);
                    let nearer = best
                        .is_none_or(|b| spot.ground_distance(self.at) < b.ground_distance(self.at));
                    if (i, j) != (1, 1)
                        && nearer
                        && self.nav.is_open(spot)
                        && !sees(world, spot + CHEST, foe)
                    {
                        best = Some(spot);
                    }
                }
            }
        }
        best
    }

    // --- Actions ----------------------------------------------------------------------------

    /// Runs from anything they noticed. Returns whether they are running.
    pub(crate) fn dodge(&mut self, scene: &Scene) -> bool {
        let blind = self.task.is_some_and(|t| match t.wish {
            Wish::Load(_) | Wish::SwitchOn(_) => self.who.admires_machine > 0.0,
            Wish::Rest => true,
            _ => false,
        });
        if blind && self.task.is_some_and(|t| t.acting.is_some()) {
            return false;
        }
        let now = self.time();
        let danger = scene.tools.threats(self.owner).find(|t| {
            let reacts = |n: &Noticed| n.id == t.id && n.react_at.is_some_and(|at| now >= at);
            // Once outside they wait there until it has landed, and don't walk back into it.
            let waits = self.dodging.is_some_and(|(id, _)| id == t.id);
            let near = t.at.ground_distance(self.at) < t.radius + CLEARANCE;
            let inside = near && t.radius > 0.0;
            waits && !self.has_lost(t) || inside && self.noticed.iter().any(reacts)
        });
        let Some(danger) = danger else {
            self.dodging = None;
            return false;
        };
        let goal = match self.dodging {
            // Bees come along, so there is a next place to run to.
            Some((id, goal)) if id == danger.id && !self.is_caught_up(goal, &danger) => goal,
            old => {
                if old.is_none_or(|(id, _)| id != danger.id) {
                    self.events.push(Event::Startled);
                }
                self.task = None;
                self.think_at = now;
                self.escape(danger.at, danger.radius + CLEARANCE + 0.3)
            }
        };
        self.dodging = Some((danger.id, goal));
        if self.go_to(goal, true) {
            self.set_doing(Doing::Standing);
            self.turn_to(danger.at);
        }
        true
    }

    /// The nearest open point this far from `danger`.
    fn escape(&self, danger: Vec3, distance: f32) -> Vec3 {
        (0..16)
            .map(|i| {
                let (sin, cos) = libm::sincosf(i as f32 * TAU / 16.0);
                danger.on_ground() + Vec3::new(cos, 0.0, sin) * distance
            })
            .filter(|&p| self.nav.is_open(p))
            .min_by(|a, b| {
                a.ground_distance(self.at)
                    .total_cmp(&b.ground_distance(self.at))
            })
            .unwrap_or(self.start)
    }

    /// Goes on with a task for one step. Returns false when it is over.
    fn carry_out(&mut self, task: &mut Task, scene: &Scene, intent: &mut Intent) -> bool {
        let now = self.time();
        let Some(arrived) = task.acting else {
            let hurries = matches!(task.wish, Wish::SaveRoom | Wish::Hide | Wish::Fetch);
            if self.go_to(task.stand, hurries) {
                task.acting = Some(now);
            }
            return now - task.began < PATIENCE;
        };
        let since = now - arrived;
        match task.wish {
            Wish::RockAtHouse | Wish::RockAtFoe | Wish::ScareAnimals => {
                self.shoot(Weapon::Rocks, task, scene, intent, arrived)
            }
            Wish::Use(item) => match weapon(item) {
                Some(weapon) => self.shoot(weapon, task, scene, intent, arrived),
                None => false,
            },
            Wish::Gather(_) => {
                self.set_doing(Doing::Fetching);
                since < PICK_UP
            }
            Wish::Load(item) | Wish::SwitchOn(item) => self.serve(item, task, scene, intent, since),
            Wish::Shield(item) => self.carry_shield(item, task, scene, intent, since),
            Wish::PutUp(item) => {
                self.set_doing(Doing::Loading);
                intent.tool = Tool::Item(item);
                let ahead = if self.owner.sign() > 0.0 { 0.0 } else { PI };
                intent.fire = self.turn(ahead, 0.0) && !self.pressed;
                intent.yaw = self.yaw;
                scene.tools.lies(self.owner, item).is_none() && since < MOMENT
            }
            Wish::Cook => self.cook(scene, intent, since),
            Wish::Drive => self.drive(scene, intent, since),
            Wish::Play => self.play(scene, intent, since),
            Wish::SaveRoom | Wish::FixMachine | Wish::FixHole => {
                let Some(job) = task.job else { return false };
                if !scene.tools.jobs(self.owner).any(|j| same(j, &job)) {
                    if task.wish == Wish::FixHole {
                        self.next_hole = now + self.who.repair_pause.unwrap_or(0.0);
                    }
                    return false;
                }
                if since > PATIENCE || task.forgets && since > DISTRACTED {
                    self.given_up.push((job, now + FORGET));
                    return false;
                }
                self.set_doing(Doing::Repairing);
                self.turn_to(job.at);
                // Nothing else that is close by may answer to the key.
                intent.act = matches!(scene.tools.offer(self.me), Some(Use::Repair(_)));
                true
            }
            Wish::FetchPlanks => {
                self.set_doing(Doing::Standing);
                let offered = scene.tools.offer(self.me) == Some(Use::TakePlanks);
                intent.act = offered && !self.acted;
                scene.tools.planks(self.me) <= task.planks && since < MOMENT
            }
            Wish::Hide => {
                self.set_doing(Doing::Hiding);
                since < self.who.hide
            }
            Wish::Gloat => {
                self.set_doing(Doing::Gloating);
                if let Some((foe, _)) = self.seen_foe {
                    self.turn_to(foe);
                }
                since < self.who.gloat
            }
            Wish::Rest => {
                self.set_doing(Doing::Resting);
                since < self.who.breaks.map_or(0.0, |(_, seconds)| seconds)
            }
            Wish::Stroll => false,
            Wish::Answer => {
                self.set_doing(Doing::Standing);
                let door = self.doorbell(scene);
                if let Some(door) = door {
                    self.turn_to(door);
                }
                door.is_some() && since < PATIENCE
            }
            Wish::Fetch => {
                self.set_doing(Doing::Fetching);
                since < FETCH
            }
        }
    }

    /// Loads a machine or switches it on, and may stay to watch it.
    fn serve(
        &mut self,
        item: Item,
        task: &mut Task,
        scene: &Scene,
        intent: &mut Intent,
        since: f32,
    ) -> bool {
        let now = self.time();
        self.set_doing(Doing::Loading);
        if let Some(served) = task.served {
            return now - served < self.who.admires_machine;
        }
        let key = match task.wish {
            Wish::Load(_) => Use::Load(item),
            _ => Use::SwitchOn(item),
        };
        let machine = scene.tools.body(self.owner, item).map(|body| body.at);
        self.turn_to(machine.unwrap_or(scene.tools.catapult(self.owner).at));
        if self.acted {
            task.served = Some(now);
            self.attacks += 1;
            return true;
        }
        intent.act = scene.tools.offer(self.me) == Some(key);
        since < MOMENT
    }

    /// Turns to the target, holds the button for as long as the distance needs, and lets go.
    fn shoot(
        &mut self,
        weapon: Weapon,
        task: &mut Task,
        scene: &Scene,
        intent: &mut Intent,
        arrived: f32,
    ) -> bool {
        let now = self.time();
        let item = match task.wish {
            Wish::Use(item) => Some(item),
            _ => None,
        };
        let machine = item.filter(|item| item.way() == Way::Machine);
        intent.tool = item.and_then(Item::held).unwrap_or(Tool::Rocks);
        if machine.is_some() && scene.tools.holds(self.me) != machine {
            // It broke, or it does not answer to the key here.
            let offered = scene.tools.offer(self.me) == machine.map(Use::TakeHold);
            intent.act = offered && !self.acted;
            return task.shot.is_none() && now - arrived < MOMENT;
        }
        let mut shot = match task.shot {
            Some(shot) => shot,
            None => {
                let target = self.with_miss(task);
                let body = machine.and_then(|item| scene.tools.body(self.owner, item));
                let from = body.map_or(self.at + EYES, |body| weapon.muzzle(body.at));
                let target = low(weapon, target);
                let Some(aim) = aim(weapon, from, target) else {
                    // Out of reach, so aim somewhere else next time.
                    self.house_practice.shots = self.who.stubborn;
                    return false;
                };
                Shot {
                    aim,
                    aimed: None,
                    pressed: None,
                    released: None,
                }
            }
        };
        let sends = item.is_some_and(|item| ANIMALS.contains(&item));
        self.set_doing(if sends {
            Doing::Standing
        } else {
            Doing::Using(weapon)
        });
        let aimed = self.turn(shot.aim.yaw, shot.aim.pitch);
        intent.yaw = self.yaw;
        intent.pitch = self.pitch;
        if aimed && shot.aimed.is_none() {
            shot.aimed = Some(now);
        }
        // The phone stays at the ear for a moment, so the player can see it.
        let hold = if weapon == Weapon::Phone {
            1.0
        } else {
            shot.aim.hold
        };
        let hold = ((hold / STEP).round() as u32).max(1);
        let ready = weapon != Weapon::Phone || scene.tools.can_mark(self.me);
        match (shot.pressed, shot.released) {
            (None, _) if !self.is_clear(self.at, task.target) => return false,
            (None, _) if aimed && ready => {
                intent.fire = true;
                shot.pressed = Some(self.steps);
                self.attacks += 1;
                if weapon == Weapon::Phone && !sends {
                    self.next_call = now + self.who.call_pause;
                }
                if let Some(rare) = item.filter(|item| pause(*item) > 0.0) {
                    self.rests.retain(|(other, _)| *other != rare);
                    self.rests.push((rare, now + pause(rare)));
                }
            }
            (None, _) if now - arrived > 2.0 * MOMENT => return false,
            (None, _) => {}
            (Some(pressed), None) => {
                intent.fire = self.steps - pressed < hold;
                if !intent.fire {
                    shot.released = Some(self.steps);
                }
            }
            (Some(_), Some(_)) => return false,
        }
        task.shot = Some(shot);
        true
    }

    /// Where the shot really goes. Every further shot at the same spot comes closer.
    fn with_miss(&mut self, task: &Task) -> Vec3 {
        let practice = match task.wish {
            Wish::Use(item) if item.marks() => return task.target,
            Wish::RockAtFoe | Wish::ScareAnimals => {
                if self.foe_practice.spot.ground_distance(task.target) > STILL {
                    self.foe_practice.shots = 0;
                }
                self.foe_practice.spot = task.target;
                &mut self.foe_practice
            }
            _ => &mut self.house_practice,
        };
        let size = self.who.spread * libm::powf(self.who.learning, practice.shots as f32);
        practice.shots += 1;
        let miss = self.rng.near(Vec3::ZERO, size);
        let up = (self.rng.unit() - 0.5) * size;
        let y = (task.target.y + up).max(0.2);
        Vec3::new(task.target.x + miss.x, y, task.target.z + miss.z)
    }

    // --- Movement ---------------------------------------------------------------------------

    /// Turns towards a direction. Returns true once there.
    pub(crate) fn turn(&mut self, yaw: f32, pitch: f32) -> bool {
        let most = TURN * STEP;
        let left = (yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw += left.clamp(-most, most);
        let up = pitch - self.pitch;
        self.pitch += up.clamp(-most, most);
        left.abs() <= most && up.abs() <= most
    }

    pub(crate) fn turn_to(&mut self, target: Vec3) {
        let d = target - self.at;
        if d.on_ground().length() > 0.05 {
            self.turn(libm::atan2f(d.x, -d.z), 0.0);
        }
    }

    /// Moves one step towards `goal`. Returns true once as close as it can get.
    pub(crate) fn go_to(&mut self, goal: Vec3, run: bool) -> bool {
        let fresh = self.path_goal.is_some_and(|(old, version)| {
            old.ground_distance(goal) < 0.01 && version == self.nav.version()
        });
        if !fresh {
            self.path_goal = Some((goal, self.nav.version()));
            self.path_next = 0;
            self.finder
                .find(&mut self.nav, self.at, goal, &mut self.path);
        }
        let speed = if run { self.who.run } else { self.who.walk };
        let mut reach = speed * self.pace * STEP;
        let start = self.at;
        while let Some(&point) = self.path.get(self.path_next) {
            let distance = self.at.ground_distance(point);
            if distance > reach {
                self.turn_to(point);
                self.at = self.at + (point - self.at).on_ground().normalize_or_zero() * reach;
                break;
            }
            self.at = point;
            reach -= distance;
            self.path_next += 1;
        }
        self.since_footstep += start.ground_distance(self.at);
        if self.since_footstep >= STRIDE {
            self.since_footstep = 0.0;
            let strength = if run { 0.8 } else { 0.5 };
            self.events.push(Event::Footstep { strength });
        }
        let there = self.path_next >= self.path.len();
        if !there {
            self.set_doing(if run { Doing::Running } else { Doing::Walking });
        }
        there
    }
}

/// How far the neighbour is behind, from 0 to 1.
fn losing(scene: &Scene) -> f32 {
    ((scene.damage - scene.foe_damage) / 0.3).clamp(0.0, 1.0)
}

/// Whether nothing blocks the view between two points.
pub(crate) fn sees(world: &impl World, from: Vec3, to: Vec3) -> bool {
    world.ray(from, to).is_none()
}

/// The same for a point on a house, which would block the view of itself.
pub(crate) fn sees_wall(world: &impl World, from: Vec3, to: Vec3) -> bool {
    sees(world, from, from.lerp(to, 0.93))
}

fn same(a: &Job, b: &Job) -> bool {
    (a.id, a.kind) == (b.id, b.kind)
}

/// Seconds in which they leave a tool alone after they used it, however ready it is. Moles below two
/// corners soon end a fight.
fn pause(item: Item) -> f32 {
    match item {
        Item::Moles => 240.0,
        _ => 0.0,
    }
}

/// How to aim a tool. `None` for a machine that aims by itself, and for a tool that the neighbour
/// has not learnt yet.
pub(crate) fn weapon(item: Item) -> Option<Weapon> {
    const KNOWN: [Weapon; 5] = [
        Weapon::Gnomes,
        Weapon::PaintBalloon,
        Weapon::BowlingBall,
        Weapon::Slingshot,
        Weapon::Hose,
    ];
    // They point at a place with the hand, just as with the phone.
    if item.marks() {
        return Some(Weapon::Phone);
    }
    KNOWN.into_iter().find(|w| w.item() == Some(item))
}

/// What rolls or drives goes for the foot of the wall below a target.
fn low(weapon: Weapon, target: Vec3) -> Vec3 {
    match weapon {
        Weapon::BowlingBall => target.with_y(target.y.min(0.8)),
        _ => target,
    }
}

/// The middles of the machines in the other garden that still work.
fn foe_machines(scene: &Scene, foe: Owner) -> Vec<Vec3> {
    let tools = scene.tools;
    let there = |item: &Item| {
        item.way() == Way::Machine && tools.readiness(foe, *item) != Readiness::Broken
    };
    let middle = |item| match item {
        Item::Catapult => Some(tools.catapult(foe).middle()),
        _ => Some(tools.body(foe, item)?.middle()),
    };
    tools
        .kit(foe)
        .items()
        .filter(there)
        .filter_map(middle)
        .collect()
}
