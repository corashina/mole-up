//! The neighbour's body and memory: walking, aiming, dodging and carrying out a wish.

use std::f32::consts::{PI, TAU};

use mole_core::Owner;
use mole_tools::{
    Aim, CatapultState, Intent, Item, Job, JobKind, Person, STEP, Threat, Tool, Use, Vec3, Weapon,
    World, aim::aim,
};

use crate::animals::can_scare;
use crate::math::{Ground, Rng};
use crate::mind::{Facts, Wish, choose};
use crate::nav::PathFinder;
use crate::{Character, Doing, Event, NavGrid, Scene, Yard};

pub(crate) const EYES: Vec3 = Vec3::new(0.0, 1.6, 0.0);
const CHEST: Vec3 = Vec3::new(0.0, 0.9, 0.0);
/// Height at which they aim at a wall to bring down what is above.
const WAIST: f32 = 1.2;
/// Both sides get this long to look around before the neighbour attacks.
const PEACE: f32 = 10.0;
/// Seconds on the ground after a hit, and then without being hit again.
const DOWN: f32 = 3.0;
const SAFE: f32 = 3.0;
/// The neighbour looks for the player in every sixth step.
const LOOK_EVERY: u32 = 6;
/// Seconds for which the neighbour believes the player is still where they were seen last.
const MEMORY: f32 = 1.0;
/// Fastest turn, in radians per second.
const TURN: f32 = 7.0;
const STRIDE: f32 = 0.75;
/// Longest walk and longest repair before they think of something else.
const PATIENCE: f32 = 12.0;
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
/// Shots at one spot before they try another.
const STUBBORN: u32 = 5;
/// A player who moved less than this counts as standing still.
const STILL: f32 = 1.5;
/// Animals are this much harder to notice than something that falls.
const SMALL: f32 = 0.65;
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
struct Task {
    wish: Wish,
    stand: Vec3,
    job: Option<Job>,
    /// The animals to let go, when that is what they do.
    sends: Option<Item>,
    /// What the shot goes for, before the miss is added.
    target: Vec3,
    /// Planks they had at the start.
    planks: u32,
    began: f32,
    /// When they arrived.
    acting: Option<f32>,
    shot: Option<Shot>,
}

#[derive(Clone, Copy, Debug)]
struct Shot {
    aim: Aim,
    /// The step in which the button went down, and the one in which it came up again.
    pressed: Option<u32>,
    released: Option<u32>,
}

/// Shots at one spot, which come closer each time.
#[derive(Clone, Copy, Debug, Default)]
struct Practice {
    spot: Vec3,
    shots: u32,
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
    who: Character,
    pub(crate) start: Vec3,
    walls: Vec<(Vec3, Vec3)>,
    nav: NavGrid,
    finder: PathFinder,
    pub(crate) rng: Rng,
    events: Vec<Event>,
    steps: u32,

    pub(crate) at: Vec3,
    yaw: f32,
    pitch: f32,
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
    seen_foe: Option<(Vec3, f32)>,
    house_practice: Practice,
    foe_practice: Practice,
    next_foe_rock: f32,
    next_call: f32,
    next_hole: f32,
    next_pride: f32,
    /// Repairs that did not work, and until when to leave them.
    given_up: Vec<(Job, f32)>,
    up_at: f32,
    last_hits: [f32; 2],
    /// Damage to the player's house and when it was noted.
    pride_mark: (f32, f32),
    /// The use key was down in the last step.
    acted: bool,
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
            who,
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
            seen_foe: None,
            house_practice: Practice::default(),
            foe_practice: Practice::default(),
            next_foe_rock: 0.0,
            next_call: 0.0,
            next_hole: 0.0,
            next_pride: 0.0,
            given_up: Vec::new(),
            up_at: 0.0,
            last_hits: [f32::NEG_INFINITY; 2],
            pride_mark: (0.0, 0.0),
            acted: false,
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

    pub(crate) fn time(&self) -> f32 {
        self.steps as f32 * STEP
    }

    fn set_doing(&mut self, doing: Doing) {
        if self.doing != doing {
            self.doing = doing;
            self.doing_since = self.time();
        }
    }

    /// Moves the neighbour forward by one step. Returns what the tools need to know about them.
    pub fn step(&mut self, scene: &Scene, world: &impl World) -> Person {
        let intent = self.live(scene, world);
        self.acted = intent.act;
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
        self.look(scene, world);
        self.notice(scene);
        let now = self.time();
        if now < self.up_at {
            return self.intent();
        }

        let holds_button = self.task.is_some_and(|t| {
            t.shot
                .is_some_and(|s| s.pressed.is_some() && s.released.is_none())
        });
        // A room falls soon after it cracks, so this can't wait for the end of a task.
        if !holds_button && self.steps.is_multiple_of(LOOK_EVERY) && self.room_is_urgent(scene) {
            self.task = None;
            self.think_at = now;
        }
        // Lets go of the catapult before anything else.
        if scene.tools.on_catapult(self.owner) && self.task.is_none_or(|t| t.wish != Wish::Catapult)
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
            self.task = self.think(scene, world);
            // Nothing to do, so think again soon instead of in every step.
            self.think_at = now + 0.3;
        }
        let Some(mut task) = self.task.take() else {
            // Gets ready at the catapult, so the player sees what is coming.
            if now < PEACE
                && let Some(spot) = self.machine_spot(scene)
                && !self.go_to(spot, false)
            {
                return self.intent();
            }
            self.set_doing(Doing::Standing);
            if let Some((foe, _)) = self.seen_foe {
                self.turn_to(foe);
            }
            return self.intent();
        };
        let mut intent = self.intent();
        if self.carry_out(&mut task, scene, &mut intent) {
            self.task = Some(task);
        } else {
            self.last_wish = Some(task.wish);
            let (calm, angry) = self.who.rest;
            let mut rest = calm + (angry - calm) * losing(scene);
            if matches!(
                task.wish,
                Wish::RockAtHouse | Wish::RockAtFoe | Wish::ScareAnimals
            ) {
                rest *= 0.5;
            }
            self.think_at = now + rest * (0.7 + 0.6 * self.rng.unit());
        }
        intent
    }

    fn intent(&self) -> Intent {
        Intent {
            yaw: self.yaw,
            pitch: self.pitch,
            ..Intent::default()
        }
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
        let shaken = now - self.last_hits[0] < SHAKEN && self.last_hits[1] + DOWN + 0.5 > now;
        let cover = if shaken { self.cover(world) } else { None };
        let foe = self
            .seen_foe
            .filter(|seen| now - seen.1 < MEMORY)
            .map(|seen| seen.0);
        let proud = scene.foe_damage - self.pride_mark.0 >= PRIDE && now >= self.next_pride;

        let animals = self.intruders(scene, world);
        let outing = self.outing(scene, world);
        let planks = scene.tools.planks(self.owner);
        let kit = scene.tools.kit(self.owner);
        let facts = Facts {
            may_attack: now >= PEACE,
            has_targets: !scene.targets.is_empty(),
            sees_foe: foe.is_some(),
            foe_is_fair: !scene.foe.safe && now >= self.next_foe_rock,
            catapult_ready: kit.has(Item::Catapult)
                && scene.tools.catapult(self.owner).state == CatapultState::Ready,
            can_call: kit.has(Item::Plane)
                && scene.coins >= scene.tools.price(self.owner, Item::Plane)
                && scene.tools.plane(self.owner).is_none()
                && now >= self.next_call,
            plane_coming: scene.tools.plane(self.owner).is_some_and(|p| p.left > 0.0),
            cracking_room: room.is_some(),
            broken_catapult: machine.is_some(),
            hole: hole.is_some(),
            planks: planks > 0,
            shaken: cover.is_some(),
            proud,
            animals: animals.is_some(),
            can_send: outing.is_some(),
            losing: losing(scene),
        };
        let wish = choose(facts, &self.who, self.last_wish, &mut self.rng)?;

        let mut task = Task {
            wish,
            stand: self.at,
            job: None,
            sends: None,
            target: Vec3::ZERO,
            planks,
            began: now,
            acting: None,
            shot: None,
        };
        match wish {
            Wish::RockAtHouse => {
                task.target = self.pick_target(scene)?;
                task.stand = self.throwing_spot(task.target, world);
            }
            Wish::RockAtFoe => {
                self.next_foe_rock = now + self.who.player_pause;
                task.target = foe? + CHEST;
            }
            Wish::Catapult => {
                task.target = self.pick_target(scene)?;
                task.stand = self.machine_spot(scene)?;
            }
            Wish::Phone => {
                // Soon again if this call does not work out.
                self.next_call = now + 5.0;
                // The highest spot they can point at, because the load falls from above.
                (task.stand, task.target) = [self.at, self.start].into_iter().find_map(|spot| {
                    let targets = scene.targets.iter().copied();
                    targets
                        .filter(|&t| sees_wall(world, spot + EYES, t))
                        .max_by(|a, b| a.y.total_cmp(&b.y))
                        .map(|t| (spot, t))
                })?;
            }
            Wish::SaveRoom | Wish::FixCatapult | Wish::FixHole => {
                let (job, spot) = match wish {
                    Wish::SaveRoom => room,
                    Wish::FixCatapult => machine,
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
            Wish::ScareAnimals => task.target = animals?,
            Wish::SendAnimals => {
                let (item, stand, target) = outing?;
                (task.sends, task.stand, task.target) = (Some(item), stand, target);
            }
            Wish::Gloat => {
                self.next_pride = now + PRIDE_PAUSE;
                self.events.push(Event::Gloats);
            }
        }
        Some(task)
    }

    /// The same spot again, or after some shots another one, mostly close by. Now and then it is
    /// the player's catapult instead of the house.
    fn pick_target(&mut self, scene: &Scene) -> Option<Vec3> {
        let old = self.house_practice;
        let foe = self.owner.other();
        let machine = scene.tools.catapult(foe);
        let there = scene.tools.kit(foe).has(Item::Catapult);
        let machine = (there && machine.state != CatapultState::Broken).then(|| machine.middle());
        let nearest = |away: f32| {
            let far = |t: &Vec3| t.distance(old.spot);
            let others = scene.targets.iter().copied().filter(|t| far(t) >= away);
            others.min_by(|a, b| far(a).total_cmp(&far(b)))
        };
        let stands = machine == Some(old.spot) || nearest(0.0)?.distance(old.spot) < 0.5;
        if (1..STUBBORN).contains(&old.shots) && stands {
            return Some(old.spot);
        }
        let spot = if let Some(machine) = machine.filter(|_| self.rng.unit() < self.who.spite) {
            machine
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
    fn throwing_spot(&mut self, target: Vec3, world: &impl World) -> Vec3 {
        for _ in 0..8 {
            let spot = self.rng.near(self.at, 5.0);
            let eyes = spot + EYES;
            if self.nav.is_open(spot)
                && aim(Weapon::Rocks, eyes, target).is_some()
                && sees_wall(world, eyes, target)
            {
                return spot;
            }
        }
        self.start
    }

    /// Where to stand to use the catapult: behind it, seen from the fence.
    fn machine_spot(&self, scene: &Scene) -> Option<Vec3> {
        let behind = Vec3::Z * (self.owner.sign() * ARM);
        self.nav
            .nearest_open_point(scene.tools.catapult(self.owner).at + behind)
    }

    /// Where to stand for a repair, or `None` when it is out of reach from the garden.
    fn work_spot(&self, job: &Job) -> Option<Vec3> {
        let spot = self.nav.nearest_open_point(job.at + job.out * ARM)?;
        // A little closer than needed, so a small step aside does not matter.
        ((spot + EYES).distance(job.at) < job.reach() - 0.2).then_some(spot)
    }

    /// Whether they should drop everything for a room that cracks close by.
    fn room_is_urgent(&self, scene: &Scene) -> bool {
        self.who.repair_pause.is_some()
            && self.task.is_none_or(|t| t.wish != Wish::SaveRoom)
            && self.close_room(scene).is_some()
    }

    /// The nearest cracking room that they may still reach in time, and where to stand.
    fn close_room(&self, scene: &Scene) -> Option<(Job, Vec3)> {
        self.nearest_job(scene, JobKind::Cracking)
            .filter(|(_, spot)| spot.ground_distance(self.at) < RESCUE)
    }

    fn nearest_job(&self, scene: &Scene, kind: JobKind) -> Option<(Job, Vec3)> {
        let far = |spot: Vec3| spot.ground_distance(self.at);
        scene
            .tools
            .jobs(self.owner)
            .filter(|j| j.kind == kind && !self.given_up.iter().any(|g| same(&g.0, j)))
            .filter_map(|j| Some((*j, self.work_spot(j)?)))
            .min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
    }

    /// The nearest place beside a wall where the player can't see them.
    fn cover(&self, world: &impl World) -> Option<Vec3> {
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
    fn dodge(&mut self, scene: &Scene) -> bool {
        let at_machine = self
            .task
            .is_some_and(|t| t.wish == Wish::Catapult && t.acting.is_some());
        if self.who.admires_machine > 0.0 && at_machine {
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
            let hurries = matches!(task.wish, Wish::SaveRoom | Wish::Hide);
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
            Wish::Catapult => self.shoot(Weapon::Catapult, task, scene, intent, arrived),
            // They point at a place with the hand, just as with the phone.
            Wish::Phone | Wish::SendAnimals => {
                self.shoot(Weapon::Phone, task, scene, intent, arrived)
            }
            Wish::SaveRoom | Wish::FixCatapult | Wish::FixHole => {
                let Some(job) = task.job else { return false };
                if !scene.tools.jobs(self.owner).any(|j| same(j, &job)) {
                    if task.wish == Wish::FixHole {
                        self.next_hole = now + self.who.repair_pause.unwrap_or(0.0);
                    }
                    return false;
                }
                if since > PATIENCE {
                    self.given_up.push((job, now + FORGET));
                    return false;
                }
                self.set_doing(Doing::Repairing);
                self.turn_to(job.at);
                // Nothing else that is close by may answer to the key.
                intent.act = matches!(scene.tools.offer(self.owner), Some(Use::Repair(_)));
                true
            }
            Wish::FetchPlanks => {
                self.set_doing(Doing::Standing);
                let offered = scene.tools.offer(self.owner) == Some(Use::TakePlanks);
                intent.act = offered && !self.acted;
                scene.tools.planks(self.owner) <= task.planks && since < MOMENT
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
        }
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
        if weapon == Weapon::Phone {
            intent.tool = task.sends.map_or(Tool::PLANE, Tool::Item);
        }
        if weapon == Weapon::Catapult && !scene.tools.on_catapult(self.owner) {
            // It broke, or it does not answer to the key here.
            let offered = scene.tools.offer(self.owner) == Some(Use::TakeHold(Item::Catapult));
            intent.act = offered && !self.acted;
            return task.shot.is_none() && now - arrived < MOMENT;
        }
        let mut shot = match task.shot {
            Some(shot) => shot,
            None => {
                let target = self.with_miss(task);
                let from = match weapon {
                    Weapon::Catapult => scene.tools.catapult(self.owner).muzzle(),
                    Weapon::Rocks | Weapon::Phone | Weapon::Cannon | Weapon::Laser => {
                        self.at + EYES
                    }
                };
                let Some(aim) = aim(weapon, from, target) else {
                    // Out of reach, so aim somewhere else next time.
                    self.house_practice.shots = STUBBORN;
                    return false;
                };
                Shot {
                    aim,
                    pressed: None,
                    released: None,
                }
            }
        };
        self.set_doing(match task.sends {
            Some(_) => Doing::Standing,
            None => Doing::Using(weapon),
        });
        let aimed = self.turn(shot.aim.yaw, shot.aim.pitch);
        intent.yaw = self.yaw;
        intent.pitch = self.pitch;
        // The phone stays at the ear for a moment, so the player can see it.
        let hold = match weapon {
            Weapon::Phone => 1.0,
            _ => shot.aim.hold,
        };
        let hold = ((hold / STEP).round() as u32).max(1);
        let ready = weapon != Weapon::Phone || scene.tools.can_mark(self.owner);
        match (shot.pressed, shot.released) {
            (None, _) if aimed && ready => {
                intent.fire = true;
                shot.pressed = Some(self.steps);
                if task.wish == Wish::Phone {
                    self.next_call = now + self.who.call_pause;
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
            (Some(_), Some(released)) => {
                let since = (self.steps - released) as f32 * STEP;
                return weapon == Weapon::Catapult && since < self.who.admires_machine;
            }
        }
        task.shot = Some(shot);
        true
    }

    /// Where the shot really goes. Every further shot at the same spot comes closer.
    fn with_miss(&mut self, task: &Task) -> Vec3 {
        let practice = match task.wish {
            Wish::Phone | Wish::SendAnimals => return task.target,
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
    fn turn(&mut self, yaw: f32, pitch: f32) -> bool {
        let most = TURN * STEP;
        let left = (yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw += left.clamp(-most, most);
        let up = pitch - self.pitch;
        self.pitch += up.clamp(-most, most);
        left.abs() <= most && up.abs() <= most
    }

    fn turn_to(&mut self, target: Vec3) {
        let d = target - self.at;
        if d.on_ground().length() > 0.05 {
            self.turn(libm::atan2f(d.x, -d.z), 0.0);
        }
    }

    /// Moves one step towards `goal`. Returns true once as close as it can get.
    fn go_to(&mut self, goal: Vec3, run: bool) -> bool {
        let fresh = self.path_goal.is_some_and(|(old, version)| {
            old.ground_distance(goal) < 0.01 && version == self.nav.version()
        });
        if !fresh {
            self.path_goal = Some((goal, self.nav.version()));
            self.path_next = 0;
            self.finder
                .find(&mut self.nav, self.at, goal, &mut self.path);
        }
        let mut reach = if run { self.who.run } else { self.who.walk } * STEP;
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
