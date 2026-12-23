//! The neighbour's body and memory: walking, aiming, dodging and carrying out a wish.

use std::f32::consts::{PI, TAU};

use crate::math::Rng;
use crate::mind::{Facts, Wish, choose};
use crate::nav::PathFinder;
use crate::tools::{Aim, Weapon, aim};
use crate::{
    Character, Doing, Event, Intent, Job, JobKind, NavGrid, STEP, Scene, Tool, Vec3, Yard,
};

const EYES: Vec3 = Vec3::new(0.0, 1.6, 0.0);
const CHEST: Vec3 = Vec3::new(0.0, 0.9, 0.0);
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
/// Seconds before they try a repair again that did not work.
const FORGET: f32 = 20.0;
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
/// Room to spare beside something that lands.
const CLEARANCE: f32 = 0.7;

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
    /// What the shot goes for, before the miss is added.
    target: Vec3,
    began: f32,
    /// When they arrived.
    acting: Option<f32>,
    shot: Option<Shot>,
}

#[derive(Clone, Copy, Debug)]
struct Shot {
    aim: Aim,
    /// When the button went down, and when it came up again.
    pressed: Option<f32>,
    released: Option<f32>,
}

/// Shots at one spot, which come closer each time.
#[derive(Clone, Copy, Debug, Default)]
struct Practice {
    spot: Vec3,
    shots: u32,
}

/// Something that is about to land, and when the neighbour reacts to it, if they do.
#[derive(Clone, Copy, Debug)]
struct Noticed {
    id: u32,
    react_at: Option<f32>,
}

/// The computer's side of a fight.
pub struct Rival {
    who: Character,
    start: Vec3,
    walls: Vec<(Vec3, Vec3)>,
    nav: NavGrid,
    finder: PathFinder,
    rng: Rng,
    events: Vec<Event>,
    steps: u32,

    at: Vec3,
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
    dodging: Option<Vec3>,
    noticed: Vec<Noticed>,
    seen_foe: Option<(Vec3, f32)>,
    house_practice: Practice,
    foe_practice: Practice,
    next_foe_rock: f32,
    next_call: f32,
    next_hole: f32,
    next_pride: f32,
    /// Repairs that did not work, and until when to leave them.
    given_up: Vec<(u32, f32)>,
    up_at: f32,
    last_hits: [f32; 2],
    /// Damage to the player's house and when it was noted.
    pride_mark: (f32, f32),
    /// The use key was down in the last step.
    acted: bool,
}

impl Rival {
    pub fn new(who: Character, yard: Yard, seed: u64) -> Self {
        let mut nav = NavGrid::new(yard.ground.0, yard.ground.1, 0.5);
        for &(min, max) in &yard.walls {
            nav.set_blocked(min, max, true);
        }
        Self {
            who,
            start: yard.start,
            walls: yard.walls,
            nav,
            finder: PathFinder::default(),
            rng: Rng::new(seed),
            events: Vec::new(),
            steps: 0,
            at: yard.start,
            yaw: PI,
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

    fn time(&self) -> f32 {
        self.steps as f32 * STEP
    }

    fn set_doing(&mut self, doing: Doing) {
        if self.doing != doing {
            self.doing = doing;
            self.doing_since = self.time();
        }
    }

    /// Moves the neighbour forward by one step and returns what they do with their hands.
    pub fn step(&mut self, scene: &Scene) -> Intent {
        let intent = self.live(scene);
        self.acted = intent.act;
        intent
    }

    fn live(&mut self, scene: &Scene) -> Intent {
        self.steps += 1;
        self.events.clear();
        self.look(scene);
        self.notice(scene);
        let now = self.time();
        if now < self.up_at {
            return self.intent();
        }

        let holds_button = self.task.is_some_and(|t| {
            t.shot
                .is_some_and(|s| s.pressed.is_some() && s.released.is_none())
        });
        // Lets go of the catapult before anything else.
        if scene.holds_catapult && self.task.is_none_or(|t| t.wish != Wish::Catapult) {
            return Intent {
                act: !self.acted,
                ..self.intent()
            };
        }
        if !holds_button && self.dodge(scene) {
            return self.intent();
        }
        if self.task.is_none() && now >= self.think_at {
            self.task = self.think(scene);
            // Nothing to do, so think again soon instead of in every step.
            self.think_at = now + 0.3;
        }
        let Some(mut task) = self.task.take() else {
            // Gets ready at the catapult, so the player sees what is coming.
            if let Some(machine) = scene.catapult.filter(|_| now < PEACE) {
                self.go_to(machine, false);
                if self.path_next < self.path.len() {
                    return self.intent();
                }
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
            if matches!(task.wish, Wish::RockAtHouse | Wish::RockAtFoe) {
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

    fn look(&mut self, scene: &Scene) {
        if !self.steps.is_multiple_of(LOOK_EVERY) {
            return;
        }
        let now = self.time();
        let foe = scene.foe.at;
        let eyes = self.at + EYES;
        if (scene.line_of_sight)(eyes, foe + EYES) || (scene.line_of_sight)(eyes, foe + CHEST) {
            self.seen_foe = Some((foe, now));
        }
        if scene.foe_damage - self.pride_mark.0 < PRIDE && now - self.pride_mark.1 > PRIDE_TIME {
            self.pride_mark = (scene.foe_damage, now);
        }
    }

    /// Decides once for each new threat whether the neighbour notices it.
    fn notice(&mut self, scene: &Scene) {
        self.noticed
            .retain(|n| scene.threats.iter().any(|t| t.id == n.id));
        for threat in scene.threats {
            if self.noticed.iter().all(|n| n.id != threat.id) {
                let alert = self.rng.unit() < self.who.alertness;
                self.noticed.push(Noticed {
                    id: threat.id,
                    react_at: alert.then(|| self.time() + self.who.reaction),
                });
            }
        }
    }

    // --- Decisions --------------------------------------------------------------------------

    fn think(&mut self, scene: &Scene) -> Option<Task> {
        let now = self.time();
        self.given_up.retain(|&(_, until)| now < until);
        let job = |kind| {
            let near = |j: &&Job| j.stand.ground_distance(self.at);
            scene
                .jobs
                .iter()
                .filter(|j| j.kind == kind && self.given_up.iter().all(|g| g.0 != j.id))
                .min_by(|a, b| near(a).total_cmp(&near(b)))
                .copied()
        };
        let (room, machine) = (job(JobKind::CrackingRoom), job(JobKind::BrokenCatapult));
        let hole = job(JobKind::Hole).filter(|_| now >= self.next_hole);
        let shaken = now - self.last_hits[0] < SHAKEN && self.last_hits[1] + DOWN + 0.5 > now;
        let cover = if shaken { self.cover(scene) } else { None };
        let foe = self
            .seen_foe
            .filter(|seen| now - seen.1 < MEMORY)
            .map(|seen| seen.0);
        let proud = scene.foe_damage - self.pride_mark.0 >= PRIDE && now >= self.next_pride;

        let facts = Facts {
            may_attack: now >= PEACE,
            has_targets: !scene.targets.is_empty(),
            sees_foe: foe.is_some(),
            foe_is_fair: !scene.foe.safe && now >= self.next_foe_rock,
            catapult_ready: scene.catapult.is_some() && scene.catapult_ready,
            can_call: scene.can_call && now >= self.next_call,
            plane_coming: scene.plane_coming,
            cracking_room: room.is_some(),
            broken_catapult: machine.is_some(),
            hole: hole.is_some(),
            planks: scene.planks > 0,
            shaken: cover.is_some(),
            proud,
            losing: losing(scene),
        };
        let wish = choose(facts, &self.who, self.last_wish, &mut self.rng)?;

        let mut task = Task {
            wish,
            stand: self.at,
            job: None,
            target: Vec3::ZERO,
            began: now,
            acting: None,
            shot: None,
        };
        match wish {
            Wish::RockAtHouse => {
                task.target = self.pick_target(scene)?;
                task.stand = self.throwing_spot(task.target, scene);
            }
            Wish::RockAtFoe => {
                self.next_foe_rock = now + self.who.player_pause;
                task.target = foe? + CHEST;
            }
            Wish::Catapult => {
                task.target = self.pick_target(scene)?;
                task.stand = scene.catapult?;
            }
            Wish::Phone => {
                self.next_call = now + self.who.call_pause;
                // The load falls from above, so the highest points are the best places.
                task.target = scene
                    .targets
                    .iter()
                    .copied()
                    .max_by(|a, b| a.y.total_cmp(&b.y))?;
            }
            Wish::SaveRoom | Wish::FixCatapult | Wish::FixHole => {
                task.job = match wish {
                    Wish::SaveRoom => room,
                    Wish::FixCatapult => machine,
                    _ => hole,
                };
                task.stand = task.job?.stand;
            }
            Wish::FetchPlanks => task.stand = scene.plank_pile,
            Wish::Hide => {
                task.stand = cover?;
                self.events.push(Event::Hides);
            }
            Wish::Gloat => {
                self.next_pride = now + PRIDE_PAUSE;
                self.events.push(Event::Gloats);
            }
        }
        Some(task)
    }

    /// The same spot again, or after some shots another one, mostly close by.
    fn pick_target(&mut self, scene: &Scene) -> Option<Vec3> {
        let old = self.house_practice;
        let nearest = scene
            .targets
            .iter()
            .copied()
            .min_by(|a, b| a.distance(old.spot).total_cmp(&b.distance(old.spot)))?;
        if (1..STUBBORN).contains(&old.shots) && nearest.distance(old.spot) < 0.5 {
            return Some(old.spot);
        }
        let spot = if old.shots > 0 && self.rng.unit() < 0.6 {
            // Leaves out the old spot itself.
            scene
                .targets
                .iter()
                .copied()
                .filter(|t| t.distance(old.spot) >= 0.5)
                .min_by(|a, b| a.distance(old.spot).total_cmp(&b.distance(old.spot)))
                .unwrap_or(nearest)
        } else {
            let i = (self.rng.unit() * scene.targets.len() as f32) as usize;
            scene.targets[i.min(scene.targets.len() - 1)]
        };
        self.house_practice = Practice { spot, shots: 0 };
        Some(spot)
    }

    /// Somewhere close by with a free view of the target.
    fn throwing_spot(&mut self, target: Vec3, scene: &Scene) -> Vec3 {
        for _ in 0..8 {
            let spot = self.rng.near(self.at, 5.0);
            let eyes = spot + EYES;
            // The wall around the target would block a view of the target itself.
            if self.nav.is_open(spot)
                && aim(Weapon::Rocks, eyes, target).is_some()
                && (scene.line_of_sight)(eyes, eyes.lerp(target, 0.93))
            {
                return spot;
            }
        }
        self.start
    }

    /// The nearest place beside a wall where the player can't see them.
    fn cover(&self, scene: &Scene) -> Option<Vec3> {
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
                        && !(scene.line_of_sight)(spot + CHEST, foe)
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
        let danger = scene.threats.iter().find(|t| {
            let reacts = |n: &Noticed| n.id == t.id && n.react_at.is_some_and(|at| now >= at);
            t.at.ground_distance(self.at) < t.radius + CLEARANCE && self.noticed.iter().any(reacts)
        });
        let Some(danger) = danger else {
            self.dodging = None;
            return false;
        };
        let goal = match self.dodging {
            Some(goal) => goal,
            None => {
                self.events.push(Event::Startled);
                self.task = None;
                self.think_at = now;
                self.escape(danger.at, danger.radius + CLEARANCE + 0.3)
            }
        };
        self.dodging = Some(goal);
        self.go_to(goal, true);
        true
    }

    /// The nearest open point this far from `danger`.
    fn escape(&self, danger: Vec3, distance: f32) -> Vec3 {
        (0..16)
            .map(|i| {
                let angle = i as f32 * TAU / 16.0;
                danger.on_ground() + Vec3::new(angle.cos(), 0.0, angle.sin()) * distance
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
            Wish::RockAtHouse | Wish::RockAtFoe => {
                self.shoot(Weapon::Rocks, task, scene, intent, arrived)
            }
            Wish::Catapult => self.shoot(Weapon::Catapult, task, scene, intent, arrived),
            Wish::Phone => self.shoot(Weapon::Phone, task, scene, intent, arrived),
            Wish::SaveRoom | Wish::FixCatapult | Wish::FixHole => {
                let Some(job) = task.job else { return false };
                if !scene.jobs.iter().any(|j| j.id == job.id) {
                    if task.wish == Wish::FixHole {
                        self.next_hole = now + self.who.repair_pause.unwrap_or(0.0);
                    }
                    return false;
                }
                if since > PATIENCE {
                    self.given_up.push((job.id, now + FORGET));
                    return false;
                }
                self.set_doing(Doing::Repairing);
                self.turn_to(job.at);
                intent.act = true;
                true
            }
            Wish::FetchPlanks => {
                self.set_doing(Doing::Standing);
                intent.act = true;
                scene.planks == 0 && since < 3.0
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
            intent.tool = Tool::Phone;
        }
        if weapon == Weapon::Catapult && !scene.holds_catapult {
            // It broke, or somebody else fired it.
            if scene.catapult.is_none() || !scene.catapult_ready {
                return false;
            }
            intent.act = !self.acted;
            return now - arrived < PATIENCE;
        }
        let mut shot = match task.shot {
            Some(shot) => shot,
            None => {
                let target = self.with_miss(task);
                let Some(aim) = aim(weapon, self.at + EYES, target) else {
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
        self.set_doing(Doing::Using(weapon));
        let aimed = self.turn(shot.aim.yaw, shot.aim.pitch);
        intent.yaw = self.yaw;
        intent.pitch = self.pitch;
        // The phone stays at the ear for a moment, so the player can see it.
        let hold = match weapon {
            Weapon::Phone => 1.0,
            _ => shot.aim.hold,
        };
        match (shot.pressed, shot.released) {
            (None, _) if aimed => {
                intent.fire = true;
                shot.pressed = Some(now);
            }
            (None, _) if now - arrived > PATIENCE => return false,
            (None, _) => {}
            (Some(pressed), None) => {
                intent.fire = now - pressed + STEP * 0.5 < hold;
                if !intent.fire {
                    shot.released = Some(now);
                }
            }
            (Some(_), Some(released)) => {
                return weapon == Weapon::Catapult && now - released < self.who.admires_machine;
            }
        }
        task.shot = Some(shot);
        true
    }

    /// Where the shot really goes. Every further shot at the same spot comes closer.
    fn with_miss(&mut self, task: &Task) -> Vec3 {
        let practice = match task.wish {
            Wish::Phone => return task.target,
            Wish::RockAtFoe => {
                if self.foe_practice.spot.ground_distance(task.target) > STILL {
                    self.foe_practice.shots = 0;
                }
                self.foe_practice.spot = task.target;
                &mut self.foe_practice
            }
            _ => &mut self.house_practice,
        };
        let size = self.who.spread * self.who.learning.powi(practice.shots as i32);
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
            self.turn(d.x.atan2(-d.z), 0.0);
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
                self.at = self.at + (point - self.at).on_ground().normalized() * reach;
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
