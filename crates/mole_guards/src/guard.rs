//! One guard: what it senses, what it decides and how it moves.

use crate::events::{Action, Activity, GuardId, GuardKind, Happening, Mood};
use crate::hazard::{Cloud, CloudKind, Trap};
use crate::math::Rng;
use crate::profile::{
    ALERT, CALM_DELAY, CALM_RATE, CLOUD_PAUSE, CURIOUS, DIG_FOLLOW_SPEED, DIG_SCENT, MAX_TRAPS,
    MOUND_DEPTH, NOTICE_SECONDS, SMOKE, STILL_SPEED, TRAP_ARM_SECONDS, WATER,
};
use crate::squad::{STEP, Shared};
use crate::{Mole, NavGrid, Noise, Vec3, World};

/// Senses run every third step.
const SENSE_SECONDS: f32 = 3.0 * STEP;
/// Certainty at which a guard acts as if it knows where the mole is.
const KNOWN: f32 = 0.75;
const SEARCH_SECONDS: f32 = 6.0;
const LOOK_AROUND_SECONDS: f32 = 1.0;
/// How close a guard stays to a mole it sees but may not strike yet. Within reach of the broom.
const WATCH_DISTANCE: f32 = 1.2;
const PATROL_PAUSE: f32 = 2.0;
const CALLOUT_PAUSE: f32 = 6.0;
const GAWK_SECONDS: f32 = 2.5;
const GAWK_PAUSE: f32 = 15.0;
const STUN_SECONDS: f32 = 3.5;
/// Seconds between two blasts that can stun the same guard, so explosives never lock one down.
const STUN_PAUSE: f32 = 10.0;
/// Seconds after which a clue is worth nothing.
const CLUE_SECONDS: f32 = 20.0;
/// A clue this young still tells which way the mole is heading.
const FRESH_SECONDS: f32 = 0.5;
/// Guards run this much further ahead than they need to, to have time for a warning.
const WARNING_SECONDS: f32 = 1.0;
const MOST_AHEAD_SECONDS: f32 = 2.0;
/// Furthest a wall may push a swing away from where it was meant to land.
const STRAY: f32 = 1.0;
/// How far a clue under the house must move before a guard walks round to another wall.
const SAME_WALL: f32 = 2.5;

/// A guard of the level and where it starts.
#[derive(Clone, Debug)]
pub struct GuardSpawn {
    pub kind: GuardKind,
    pub at: Vec3,
    /// Points it walks between while calm. Empty means it stays at its start.
    pub patrol: Vec<Vec3>,
    /// House alarm from 0 to 1 at which it comes out. 0 means it is there from the start.
    pub joins_at: f32,
}

impl GuardSpawn {
    pub fn new(kind: GuardKind, at: Vec3) -> Self {
        Self {
            kind,
            at,
            patrol: Vec::new(),
            joins_at: 0.0,
        }
    }

    pub fn patrolling(mut self, points: impl IntoIterator<Item = Vec3>) -> Self {
        self.patrol = points.into_iter().collect();
        self
    }

    pub fn joining_at(mut self, alarm: f32) -> Self {
        self.joins_at = alarm;
        self
    }
}

/// What the game needs to draw a guard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuardView {
    pub id: GuardId,
    pub kind: GuardKind,
    pub at: Vec3,
    /// Unit direction it looks in, flat on the ground.
    pub facing: Vec3,
    pub mood: Mood,
    pub acting: Option<Action>,
    pub dazed: bool,
}

/// Where a guard believes the mole is.
#[derive(Clone, Copy, Debug)]
struct Clue {
    at: Vec3,
    /// 0 to 1. Hearing gives a rough idea, seeing gives 1.
    certainty: f32,
    since: f32,
    /// Already went there to look.
    checked: bool,
}

impl Clue {
    fn age(&self, now: f32) -> f32 {
        now - self.since
    }

    /// Certainty that fades as the clue gets old.
    fn trust(&self, now: f32) -> f32 {
        (self.certainty - 0.1 * self.age(now)).max(0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    WindUp,
    Active,
    Recover,
}

#[derive(Clone, Copy, Debug)]
enum Mode {
    Patrol {
        pause: f32,
    },
    /// Stops and listens, so the player sees the guard has noticed.
    Notice {
        left: f32,
    },
    /// Goes to the clue.
    Pursue,
    /// Pokes around where the clue was.
    Search {
        left: f32,
        spot: Option<Vec3>,
    },
    Act {
        action: Action,
        target: Vec3,
        phase: Phase,
        left: f32,
    },
    /// Drawn away to fix something, and deaf to the mole meanwhile.
    Errand {
        at: Vec3,
        left: f32,
    },
    Dazed {
        left: f32,
    },
}

pub(crate) struct Guard {
    id: GuardId,
    kind: GuardKind,
    present: bool,
    joins_at: f32,
    home: Vec3,
    patrol: Vec<Vec3>,
    patrol_next: usize,

    at: Vec3,
    before: Vec3,
    facing: Vec3,
    path: Vec<Vec3>,
    path_next: usize,
    path_goal: Option<Vec3>,
    path_version: u32,
    repath_at: f32,
    since_footstep: f32,

    mode: Mode,
    mood: Mood,
    suspicion: f32,
    quiet_for: f32,
    clue: Option<Clue>,
    /// Best noise since the last hearing step: suspicion it adds, strength, where.
    heard: Option<(f32, f32, Vec3)>,
    sight: f32,
    scent: f32,
    ready_at: [f32; 7],
    next_callout: f32,
    next_gawk: f32,
    next_stun: f32,
    /// The clue it last set out for, so small shifts don't send it running round the house.
    headed_for: Option<Vec3>,
    /// Where it got to on that trip, the middle of its search when the clue is out of reach.
    arrived_at: Vec3,
    /// Seconds left of looking around at the current search spot.
    look_around: f32,
    burrow: f32,
    activity: Option<Activity>,
    /// Somewhere to be as soon as the current action ends, and for how long.
    errand: Option<(Vec3, f32)>,
}

impl Guard {
    pub fn new(id: GuardId, spawn: &GuardSpawn) -> Self {
        let at = spawn.at.on_ground();
        Self {
            id,
            kind: spawn.kind,
            present: spawn.joins_at <= 0.0,
            joins_at: spawn.joins_at,
            home: at,
            patrol: spawn.patrol.clone(),
            patrol_next: 0,
            at,
            before: at,
            facing: Vec3::new(0.0, 0.0, 1.0),
            path: Vec::new(),
            path_next: 0,
            path_goal: None,
            path_version: 0,
            repath_at: 0.0,
            since_footstep: 0.0,
            mode: Mode::Patrol { pause: 0.0 },
            mood: Mood::Calm,
            suspicion: 0.0,
            quiet_for: 0.0,
            clue: None,
            heard: None,
            sight: 0.0,
            scent: 0.0,
            ready_at: [0.0; 7],
            next_callout: 0.0,
            next_gawk: 0.0,
            next_stun: 0.0,
            headed_for: None,
            arrived_at: at,
            look_around: 0.0,
            burrow: 0.0,
            activity: None,
            errand: None,
        }
    }

    pub fn id(&self) -> GuardId {
        self.id
    }

    pub fn kind(&self) -> GuardKind {
        self.kind
    }

    pub fn at(&self) -> Vec3 {
        self.at
    }

    pub fn is_present(&self) -> bool {
        self.present
    }

    pub fn suspicion(&self) -> f32 {
        self.suspicion
    }

    pub fn is_striking(&self) -> bool {
        matches!(self.mode, Mode::Act { action, phase, .. }
            if action.is_strike() && phase != Phase::Recover)
    }

    pub fn view(&self, blend: f32) -> GuardView {
        let acting = match self.mode {
            Mode::Act { action, .. } => Some(action),
            _ => None,
        };
        GuardView {
            id: self.id,
            kind: self.kind,
            at: self.before.lerp(self.at, blend),
            facing: self.facing,
            mood: self.mood,
            acting,
            dazed: matches!(self.mode, Mode::Dazed { .. }),
        }
    }

    /// Pushes the guard aside unless that would put it in a wall or spoil its aim.
    pub fn nudge(&mut self, by: Vec3, nav: &NavGrid) {
        if !matches!(self.mode, Mode::Act { .. }) && nav.is_open(self.at + by) {
            self.at = self.at + by;
        }
    }

    // --- Senses -----------------------------------------------------------------------------

    pub fn hear(&mut self, noise: &Noise, sharpness: f32) {
        let profile = self.kind.profile();
        let strength =
            noise.strength_at(self.at, profile.ears * sharpness, profile.feet * sharpness);
        let score = strength * noise.impact();
        if score > self.heard.map_or(0.0, |(best, ..)| best) {
            self.heard = Some((score, strength, noise.at));
        }
    }

    /// Turns the loudest recent noise into suspicion and a rough clue. Returns what it added.
    pub fn take_in_noise(&mut self, rng: &mut Rng, now: f32) -> f32 {
        let Some((score, strength, from)) = self.heard.take() else {
            return 0.0;
        };
        self.raise_suspicion(self.suspicion + score);
        let blur = self.at.distance(from) * 0.3 * (1.0 - strength);
        self.learn(rng.near(from, blur), 0.2 + 0.3 * strength, now);
        score
    }

    /// The falling house makes everyone stop and stare, but says nothing about the mole.
    pub fn watch_collapse(&mut self, noise: &Noise, sharpness: f32, shared: &mut Shared) {
        let profile = self.kind.profile();
        let strength =
            noise.strength_at(self.at, profile.ears * sharpness, profile.feet * sharpness);
        if strength < 0.3 || shared.time < self.next_gawk {
            return;
        }
        self.next_gawk = shared.time + GAWK_PAUSE;
        self.raise_suspicion(self.suspicion + strength * noise.impact());
        self.face(noise.at);
        self.daze(GAWK_SECONDS, shared);
    }

    pub fn be_told(&mut self, mole: Vec3, now: f32) {
        self.raise_suspicion(self.suspicion.max(0.7));
        self.learn(mole, 0.6, now);
    }

    fn raise_suspicion(&mut self, to: f32) {
        self.suspicion = to.min(1.0);
        self.quiet_for = 0.0;
    }

    /// Takes a new clue unless a better one is still fresh.
    fn learn(&mut self, at: Vec3, certainty: f32, now: f32) {
        if self.clue.is_some_and(|old| old.trust(now) > certainty) {
            return;
        }
        let checked = self
            .clue
            .is_some_and(|old| old.checked && old.at.ground_distance(at) < 1.0);
        self.clue = Some(Clue {
            at,
            certainty,
            since: now,
            checked,
        });
    }

    fn look_and_sniff(&mut self, mole: Mole, world: &impl World, shared: &mut Shared) {
        let profile = self.kind.profile();
        let distance = self.at.distance(mole.at);
        let stirring = shared.mole_speed > STILL_SPEED;
        let mound = !mole.surfaced && stirring && mole.at.depth() < MOUND_DEPTH;
        let sight = profile.sight * shared.visibility;
        let range = if mole.surfaced { sight } else { sight * 0.4 };
        let sees = (mole.surfaced || mound) && distance <= range && {
            let toward = (mole.at.on_ground() - self.at).normalized();
            let spot = mole.at.on_ground() + Vec3::new(0.0, mole.at.y.max(0.0) + 0.15, 0.0);
            (distance < 1.5 || self.facing.dot(toward) > 0.5)
                && world.line_of_sight(self.eye(), spot)
        };
        // Being seen takes a moment, longer from far away, so the mole can duck back down.
        self.sight = if sees {
            (self.sight + SENSE_SECONDS / (0.25 + 0.05 * distance)).min(1.0)
        } else {
            (self.sight - 2.0 * SENSE_SECONDS).max(0.0)
        };
        let scent_distance = self.at.ground_distance(mole.at) + 1.5 * mole.at.depth();
        let nose_down = matches!(self.mode, Mode::Pursue | Mode::Search { .. });
        self.scent = if nose_down && scent_distance <= profile.smell {
            (self.scent + SENSE_SECONDS / 1.2).min(1.0)
        } else {
            (self.scent - SENSE_SECONDS).max(self.scent.min(0.0))
        };

        if sees && self.sight >= 1.0 {
            self.raise_suspicion(1.0);
            self.learn(mole.at, 1.0, shared.time);
            self.call_out(mole.at, shared);
        } else if self.scent >= 1.0 {
            // The nose needs a rest after each find, so a dog cannot pin the mole down forever.
            self.scent = -2.0;
            self.raise_suspicion(self.suspicion.max(0.8));
            self.learn(mole.at, 0.85, shared.time);
            self.call_out(mole.at, shared);
        }
    }

    fn eye(&self) -> Vec3 {
        let height = if self.kind == GuardKind::Dog {
            0.6
        } else {
            1.6
        };
        self.at + Vec3::new(0.0, height, 0.0)
    }

    fn call_out(&mut self, mole: Vec3, shared: &mut Shared) {
        if shared.time >= self.next_callout {
            self.next_callout = shared.time + CALLOUT_PAUSE;
            shared.emit(self.id, self.kind, self.at, Happening::CalledOut);
            shared.callouts.push((self.id, self.at, mole));
        }
    }

    // --- Mood -------------------------------------------------------------------------------

    fn update_mood(&mut self, shared: &mut Shared) {
        self.quiet_for += STEP;
        self.clue = self.clue.filter(|c| c.age(shared.time) < CLUE_SECONDS);
        if self.quiet_for > CALM_DELAY {
            let floor = shared.alarm * CURIOUS.1;
            self.suspicion = (self.suspicion - CALM_RATE * STEP).max(floor.min(self.suspicion));
        }
        let above = |(enter, leave): (f32, f32), mood: Mood| {
            self.suspicion >= if self.mood >= mood { leave } else { enter }
        };
        let hunting = self
            .clue
            .is_some_and(|c| c.certainty >= KNOWN && c.age(shared.time) < 1.5);
        let mood = if hunting {
            Mood::Hunting
        } else if above(ALERT, Mood::Alert) {
            Mood::Alert
        } else if above(CURIOUS, Mood::Curious) {
            Mood::Curious
        } else {
            Mood::Calm
        };
        if mood != self.mood {
            self.mood = mood;
            shared.emit(self.id, self.kind, self.at, Happening::MoodChanged(mood));
        }
    }

    // --- Decisions --------------------------------------------------------------------------

    pub fn step(&mut self, mole: Mole, world: &impl World, senses_due: bool, shared: &mut Shared) {
        if !self.present {
            if shared.alarm < self.joins_at {
                return;
            }
            self.present = true;
            shared.emit(self.id, self.kind, self.at, Happening::Joined);
        }
        self.before = self.at;
        if senses_due && !matches!(self.mode, Mode::Dazed { .. }) {
            self.look_and_sniff(mole, world, shared);
        }
        self.update_mood(shared);
        if senses_due
            && !matches!(
                self.mode,
                Mode::Act { .. } | Mode::Dazed { .. } | Mode::Notice { .. } | Mode::Errand { .. }
            )
            && let Some((action, target)) = self.choose_action(world, shared)
        {
            self.begin(action, target, shared);
        }
        self.mode = self.run_mode(mole, shared);
        self.update_activity(shared);
    }

    /// Does this step's work for the current mode and returns the mode for the next step.
    fn run_mode(&mut self, mole: Mole, shared: &mut Shared) -> Mode {
        let search = Mode::Search {
            left: SEARCH_SECONDS * (1.0 + shared.alarm),
            spot: None,
        };
        // Under the house, a clue has to move a fair way before another wall is worth the walk.
        let same_place = |clue: Vec3| {
            let slack = if shared.nav.is_open(clue) {
                0.7
            } else {
                SAME_WALL
            };
            self.headed_for
                .is_some_and(|h| h.ground_distance(clue) <= slack)
        };
        let news = self
            .clue
            .filter(|c| !c.checked && self.mood >= Mood::Curious);
        let moved_on = news.is_some_and(|c| !same_place(c.at));
        let busy = matches!(self.mode, Mode::Act { .. } | Mode::Dazed { .. });
        if !busy && let Some((at, left)) = self.errand.take() {
            return Mode::Errand { at, left };
        }
        match self.mode {
            // Seeing the mole beats any chore.
            Mode::Errand { .. } if self.mood == Mood::Hunting => Mode::Pursue,
            Mode::Errand { at, left } if left > 0.0 => {
                self.go_to(at, shared);
                Mode::Errand {
                    at,
                    left: left - STEP,
                }
            }
            Mode::Errand { .. } => Mode::Patrol { pause: 0.0 },
            Mode::Dazed { left } if left > STEP => Mode::Dazed { left: left - STEP },
            Mode::Dazed { .. } => search,
            Mode::Act {
                action,
                target,
                phase,
                left,
            } => self.run_action(action, target, phase, left - STEP, mole, shared),
            Mode::Patrol { pause } => {
                self.headed_for = None;
                if let Some(clue) = news {
                    self.face(clue.at);
                    return Mode::Notice {
                        left: NOTICE_SECONDS,
                    };
                }
                if pause > 0.0 {
                    return Mode::Patrol {
                        pause: pause - STEP,
                    };
                }
                let goal = self
                    .patrol
                    .get(self.patrol_next)
                    .copied()
                    .unwrap_or(self.home);
                if !self.go_to(goal, shared) {
                    return Mode::Patrol { pause: 0.0 };
                }
                self.patrol_next = (self.patrol_next + 1) % self.patrol.len().max(1);
                Mode::Patrol {
                    pause: PATROL_PAUSE,
                }
            }
            Mode::Notice { left } if left > STEP => Mode::Notice { left: left - STEP },
            Mode::Notice { .. } => Mode::Pursue,
            Mode::Pursue => {
                let Some(clue) = self.clue else { return search };
                if moved_on || self.headed_for.is_none() {
                    self.headed_for = Some(clue.at);
                }
                let goal = self.headed_for.unwrap_or(clue.at) + self.head_start(clue, shared);
                let there = self.at.ground_distance(goal) < 0.6 || self.go_to(goal, shared);
                if !there {
                    return Mode::Pursue;
                }
                self.face(clue.at);
                self.arrived_at = self.at;
                if let Some(clue) = &mut self.clue {
                    clue.checked = true;
                }
                search
            }
            Mode::Search { left, spot } => {
                if moved_on {
                    return Mode::Pursue;
                }
                if left <= 0.0 {
                    self.suspicion = self.suspicion.min(CURIOUS.1 * 0.9);
                    return Mode::Patrol { pause: 0.0 };
                }
                let left = if self.quiet_for < 0.3 {
                    left.max(SEARCH_SECONDS / 2.0)
                } else {
                    left - STEP
                };
                // Never wanders off from a mole in plain sight, even while it is safe after a hit.
                if let Some(clue) = self.clue.filter(|_| self.sight >= 1.0) {
                    if self.at.ground_distance(clue.at) > WATCH_DISTANCE {
                        self.go_to(clue.at, shared);
                    }
                    self.face(clue.at);
                    return Mode::Search { left, spot: None };
                }
                if self.look_around > 0.0 {
                    self.look_around -= STEP;
                    // Not back the way it came, but to where the mole was last.
                    if let Some(clue) = self.clue {
                        self.face(clue.at);
                    }
                    return Mode::Search { left, spot };
                }
                let goal = spot.unwrap_or_else(|| {
                    let clue = self.clue.map(|c| c.at.on_ground());
                    match clue.filter(|&at| shared.nav.is_open(at)) {
                        Some(clue) => shared.rng.near(clue, 3.0),
                        None => shared.rng.near(self.arrived_at, 1.5),
                    }
                });
                let there = self.go_to(goal, shared);
                if there {
                    self.look_around = LOOK_AROUND_SECONDS;
                }
                let spot = (!there).then_some(goal);
                Mode::Search { left, spot }
            }
        }
    }

    /// How far ahead of a moving mole to run, so the guard cuts it off instead of trailing it.
    fn head_start(&self, clue: Clue, shared: &Shared) -> Vec3 {
        if clue.age(shared.time) > FRESH_SECONDS {
            return Vec3::ZERO;
        }
        let run = self.at.ground_distance(clue.at) / self.kind.profile().run;
        let seconds = (run + WARNING_SECONDS).min(MOST_AHEAD_SECONDS);
        self.expected_way(seconds, shared)
    }

    /// Where this guard thinks the mole gets to in this time, seen from where it is now. The
    /// homeowner is no hunter: they expect it to go straight on, even in a curve.
    fn expected_way(&self, seconds: f32, shared: &Shared) -> Vec3 {
        match self.kind {
            GuardKind::Homeowner => shared.mole_heading.on_ground() * seconds,
            _ => shared.mole_way(seconds),
        }
    }

    fn choose_action(&self, world: &impl World, shared: &Shared) -> Option<(Action, Vec3)> {
        let now = shared.time;
        let clue = self.clue.filter(|_| self.mood >= Mood::Curious);
        let ready = |action: Action, target: Vec3| {
            now >= self.ready_at[action as usize]
                && (self.at.ground_distance(target) <= action.moveset().range
                    || action.is_cloud() && self.is_as_close_as_it_gets(target))
                && !(action.is_strike() && (shared.strike_busy || shared.mole_is_safe()))
                && !(action.is_cloud() && now < shared.next_cloud)
        };
        let age = clue.map_or(f32::MAX, |c| c.age(now));
        let trust = clue.map_or(0.0, |c| c.trust(now));
        let target = clue.map_or(self.at, |c| c.at);
        let fresh = clue.is_some_and(|c| c.certainty >= KNOWN) && age < 0.6;
        let depth = target.depth();

        // Aims where the mole will be when the action lands, so a mole that ignores the warning
        // runs into it at any speed, and one that turns away escapes.
        let aim = |action: Action| {
            let moves = action.moveset();
            let digging = if action == Action::DigDown {
                moves.active * (depth / moves.depth).min(1.0)
            } else {
                0.0
            };
            let known = age < FRESH_SECONDS && action != Action::SetTrap;
            let lead = if known { moves.windup + digging } else { 0.0 };
            target + self.expected_way(lead, shared)
        };
        // A broom or a leap needs open air. Digging, water and smoke do not.
        // At a wall they strike the lawn just outside it, which the mole feels a little way under.
        let swing = |action: Action| {
            let spot = self.outside(aim(action), &shared.nav);
            let near = spot.ground_distance(aim(action)) <= STRAY;
            let open = spot.on_ground() + Vec3::new(0.0, 0.15, 0.0);
            (near && world.line_of_sight(self.eye(), open)).then_some(spot)
        };

        let choice = match self.kind {
            // Also thumps the ground where the digging sounds close, which often misses.
            GuardKind::Homeowner
                if trust >= 0.4
                    && age < 1.5
                    && depth <= Action::Whack.moveset().depth
                    && swing(Action::Whack).is_some() =>
            {
                Action::Whack
            }
            GuardKind::Dog
                if fresh
                    && depth <= Action::Pounce.moveset().depth
                    && swing(Action::Pounce).is_some() =>
            {
                Action::Pounce
            }
            GuardKind::Dog
                if trust >= 0.4 && age < 1.0 && depth <= Action::DigDown.moveset().depth =>
            {
                Action::DigDown
            }
            // Water when fairly sure where the mole is, a trap when it is only a hunch.
            GuardKind::Gardener if trust >= 0.45 && ready(Action::Hose, aim(Action::Hose)) => {
                Action::Hose
            }
            GuardKind::Gardener if trust > 0.0 && self.trap_fits(target, shared) => Action::SetTrap,
            GuardKind::PestController
                if trust >= 0.5 && ready(Action::Smoke, aim(Action::Smoke)) =>
            {
                Action::Smoke
            }
            // Scans on patrol too, just not as often.
            GuardKind::PestController
                if shared.scanner_works
                    && (clue.is_some() || now >= self.ready_at[Action::Scan as usize] + 7.0) =>
            {
                return ready(Action::Scan, self.at).then_some((Action::Scan, self.at));
            }
            _ => return None,
        };
        let spot = match choice {
            Action::Whack | Action::Pounce => swing(choice)?,
            _ => aim(choice),
        };
        ready(choice, spot).then_some((choice, spot))
    }

    /// Stands where the walls stopped it on the way to this spot.
    fn is_as_close_as_it_gets(&self, target: Vec3) -> bool {
        matches!(self.mode, Mode::Search { .. })
            && self
                .headed_for
                .is_some_and(|h| h.ground_distance(target) <= SAME_WALL)
    }

    /// The same spot, or the last one before the wall on the way to it.
    fn outside(&self, spot: Vec3, nav: &NavGrid) -> Vec3 {
        const TRIES: usize = 16;
        (0..=TRIES)
            .map(|i| {
                spot.lerp(
                    Vec3::new(self.at.x, spot.y, self.at.z),
                    i as f32 / TRIES as f32,
                )
            })
            .find(|&p| nav.is_open(p))
            .unwrap_or(spot)
    }

    fn trap_fits(&self, target: Vec3, shared: &Shared) -> bool {
        target.depth() <= Action::SetTrap.moveset().depth
            && shared
                .traps
                .iter()
                .all(|t| t.at.ground_distance(target) > 2.5)
    }

    // --- Actions ----------------------------------------------------------------------------

    fn begin(&mut self, action: Action, target: Vec3, shared: &mut Shared) {
        // A worked-up house gives slightly shorter warnings, never less than 80%.
        let seconds = action.moveset().windup * (1.0 - 0.2 * shared.alarm);
        self.face(target);
        self.burrow = 0.0;
        shared.strike_busy |= action.is_strike();
        if action.is_cloud() {
            let lasts = if action == Action::Hose {
                WATER.0
            } else {
                SMOKE.0
            };
            shared.next_cloud = shared.time + seconds + lasts + CLOUD_PAUSE;
        }
        shared.emit(
            self.id,
            self.kind,
            self.at,
            Happening::WindingUp {
                action,
                target,
                seconds,
            },
        );
        self.mode = Mode::Act {
            action,
            target,
            phase: Phase::WindUp,
            left: seconds,
        };
    }

    fn run_action(
        &mut self,
        action: Action,
        mut target: Vec3,
        phase: Phase,
        left: f32,
        mole: Mole,
        shared: &mut Shared,
    ) -> Mode {
        let moves = action.moveset();
        if action == Action::DigDown
            && phase == Phase::Active
            && target.ground_distance(mole.at) <= DIG_SCENT
        {
            let toward = (mole.at - target).on_ground();
            target = target + toward.normalized() * toward.length().min(DIG_FOLLOW_SPEED * STEP);
        }
        let next = |phase, left| Mode::Act {
            action,
            target,
            phase,
            left,
        };
        match phase {
            Phase::WindUp if left > 0.0 => next(phase, left),
            Phase::WindUp => {
                shared.emit(
                    self.id,
                    self.kind,
                    self.at,
                    Happening::Acted { action, target },
                );
                self.land(action, target, mole, shared);
                next(Phase::Active, moves.active)
            }
            Phase::Active => {
                let mut done = left <= 0.0;
                if action == Action::DigDown {
                    done |= self.dig_down(target, 1.0 - left / moves.active, mole, shared);
                }
                if !done {
                    return next(phase, left);
                }
                if action == Action::Scan {
                    self.finish_scan(mole, shared);
                }
                self.ready_at[action as usize] = shared.time + moves.cooldown;
                next(Phase::Recover, moves.recover)
            }
            Phase::Recover if left > 0.0 => next(phase, left),
            Phase::Recover => Mode::Search {
                left: SEARCH_SECONDS,
                spot: None,
            },
        }
    }

    /// The moment the warning ends.
    fn land(&mut self, action: Action, target: Vec3, mole: Mole, shared: &mut Shared) {
        let moves = action.moveset();
        let under_it = target.ground_distance(mole.at) <= moves.radius;
        match action {
            Action::Whack | Action::Pounce => {
                if under_it && (mole.surfaced || mole.at.depth() <= moves.depth) {
                    shared.hit_mole(self.id, self.kind, mole.at);
                }
            }
            Action::Hose => shared
                .clouds
                .push(Cloud::new(CloudKind::Water, target, self.id)),
            Action::Smoke => shared
                .clouds
                .push(Cloud::new(CloudKind::Smoke, target, self.id)),
            Action::SetTrap => {
                if shared.traps.len() >= MAX_TRAPS {
                    // Digs up the oldest one, so traps cannot be used up in a useless corner.
                    let old = shared.traps.remove(0);
                    let what = Happening::TrapDestroyed { trap: old.id };
                    shared.emit(old.placed_by, self.kind, old.at, what);
                }
                let id = shared.new_trap_id();
                shared.traps.push(Trap {
                    id,
                    at: target,
                    placed_by: self.id,
                    arming: TRAP_ARM_SECONDS,
                });
                shared.emit(
                    self.id,
                    self.kind,
                    target,
                    Happening::TrapPlaced { trap: id },
                );
            }
            Action::DigDown | Action::Scan => {}
        }
    }

    /// Opens the ground a bit further. Returns true once the dog got the mole.
    fn dig_down(&mut self, target: Vec3, share: f32, mole: Mole, shared: &mut Shared) -> bool {
        const BITE: f32 = 0.3;
        let moves = Action::DigDown.moveset();
        let depth = moves.depth * share.clamp(0.0, 1.0);
        if depth - self.burrow >= BITE || share >= 1.0 {
            self.burrow = depth;
            let hole = target.on_ground();
            shared.emit(self.id, self.kind, hole, Happening::Burrowed { depth });
        }
        let caught = target.ground_distance(mole.at) <= moves.radius
            && mole.at.depth() <= self.burrow
            && !shared.mole_is_safe();
        if caught {
            shared.hit_mole(self.id, self.kind, mole.at);
        }
        caught
    }

    fn finish_scan(&mut self, mole: Mole, shared: &mut Shared) {
        let moves = Action::Scan.moveset();
        let found = shared.mole_speed > STILL_SPEED
            && self.at.ground_distance(mole.at) <= moves.radius
            && mole.at.depth() <= moves.depth;
        shared.emit(
            self.id,
            self.kind,
            self.at,
            Happening::ScanFinished { found },
        );
        if found {
            self.raise_suspicion(self.suspicion.max(0.9));
            self.learn(mole.at, 0.95, shared.time);
            self.call_out(mole.at, shared);
        }
    }

    /// Knocked silly by a blast close by.
    pub fn stun(&mut self, shared: &mut Shared) {
        if shared.time >= self.next_stun {
            self.next_stun = shared.time + STUN_PAUSE;
            self.daze(STUN_SECONDS, shared);
        }
    }

    /// Stops whatever the guard was doing. Cooldowns of interrupted actions still count.
    fn daze(&mut self, seconds: f32, shared: &mut Shared) {
        if matches!(self.mode, Mode::Dazed { left } if left >= seconds) {
            return;
        }
        if let Mode::Act { action, .. } = self.mode {
            self.ready_at[action as usize] = shared.time + action.moveset().cooldown;
        }
        self.mode = Mode::Dazed { left: seconds };
        shared.emit(self.id, self.kind, self.at, Happening::Dazed { seconds });
    }

    /// Sends the guard off to fix something for a while.
    pub fn send_away(&mut self, at: Vec3, seconds: f32) {
        self.errand = Some((at, seconds));
    }

    fn update_activity(&mut self, shared: &mut Shared) {
        let now = match self.mode {
            Mode::Act {
                action: Action::Scan,
                phase: Phase::WindUp | Phase::Active,
                ..
            } => Some(Activity::Scanner),
            Mode::Act {
                action,
                phase: Phase::Active,
                ..
            } => match action {
                Action::Hose => Some(Activity::Hose),
                Action::Smoke => Some(Activity::Smoke),
                Action::DigDown => Some(Activity::Digging),
                _ => None,
            },
            Mode::Search { .. } if self.kind == GuardKind::Dog => Some(Activity::Sniffing),
            _ => None,
        };
        if now == self.activity {
            return;
        }
        self.stop_activity(shared);
        if let Some(new) = now {
            shared.emit(self.id, self.kind, self.at, Happening::ActivityStarted(new));
        }
        self.activity = now;
    }

    pub fn stop_activity(&mut self, shared: &mut Shared) {
        if let Some(old) = self.activity.take() {
            shared.emit(self.id, self.kind, self.at, Happening::ActivityStopped(old));
        }
    }

    // --- Movement ---------------------------------------------------------------------------

    fn face(&mut self, target: Vec3) {
        let toward = (target - self.at).on_ground().normalized();
        if toward != Vec3::ZERO {
            self.facing = toward;
        }
    }

    /// Walks one step towards `goal`. Returns true once as close as it can get.
    fn go_to(&mut self, goal: Vec3, shared: &mut Shared) -> bool {
        let pushed_off = self.path_next >= self.path.len()
            && self
                .path
                .last()
                .is_some_and(|end| end.ground_distance(self.at) > 0.6);
        let mut stale = pushed_off
            || self.path_version != shared.nav.version()
            || self
                .path_goal
                .is_none_or(|old| old.ground_distance(goal) > 1.0);
        if stale && shared.time >= self.repath_at && shared.searches_left > 0 {
            stale = false;
            shared.searches_left -= 1;
            self.repath_at = shared.time + 0.4;
            self.path_version = shared.nav.version();
            self.path_goal = Some(goal);
            self.path_next = 0;
            shared
                .finder
                .find(&mut shared.nav, self.at, goal, &mut self.path);
        }

        let profile = self.kind.profile();
        let pace = match self.mood {
            Mood::Calm => profile.walk,
            Mood::Curious => profile.walk * 1.3,
            Mood::Alert | Mood::Hunting => profile.run,
        };
        let mut reach = pace * (1.0 + 0.2 * shared.alarm) * STEP;
        let start = self.at;
        while let Some(&point) = self.path.get(self.path_next) {
            let distance = self.at.ground_distance(point);
            if distance > reach {
                self.face(point);
                self.at = self.at + self.facing * reach;
                break;
            }
            self.at = point;
            reach -= distance;
            self.path_next += 1;
        }
        self.leave_footsteps(start.ground_distance(self.at), shared);
        !stale && self.path_next >= self.path.len()
    }

    fn leave_footsteps(&mut self, walked: f32, shared: &mut Shared) {
        let profile = self.kind.profile();
        self.since_footstep += walked;
        if self.since_footstep >= profile.stride {
            self.since_footstep = 0.0;
            let effort = if self.mood >= Mood::Alert { 1.0 } else { 0.6 };
            let strength = profile.footfall * effort;
            shared.emit(
                self.id,
                self.kind,
                self.at,
                Happening::Footstep { strength },
            );
        }
    }
}
