//! All guards of one house together: shared alarm, shared hazards and the mole's three hits.

use crate::events::{GuardEvent, GuardId, GuardKind, Happening, Mood, TrapId};
use crate::guard::{Guard, GuardSpawn, GuardView};
use crate::hazard::{Cloud, Trap};
use crate::math::Rng;
use crate::nav::PathFinder;
use crate::profile::{
    ALARM_FADE, ALARM_FROM_DAMAGE, ALARM_PER_HIT, ALARM_SHARE, MAX_HITS, MERCY_SECONDS,
    SHOUT_RANGE, STILL_SPEED,
};
use crate::{Mole, NavGrid, Noise, NoiseKind, Vec3, World};

/// Guards always think in steps of this length, so they behave the same at any frame rate.
pub(crate) const STEP: f32 = 1.0 / 30.0;
/// Noises within this many steps count as one, so faster frame rates don't sound louder.
const HEARING_STEPS: u64 = 6;
/// Longest frame that is played out in full. Anything longer (a paused tab) is dropped.
const LONGEST_FRAME: f32 = 0.25;
const EXPLOSION_DAZE_RANGE: f32 = 5.0;
const EXPLOSION_TRAP_RANGE: f32 = 3.0;

/// Guards judge the mole's heading, and how it turns, from about this many seconds.
const HEADING_SECONDS: f32 = 0.3;
/// Radians per second. Anything sharper is a wriggle, not a curve.
const SHARPEST_TURN: f32 = 4.0;

/// Everything the guards need to know about one house.
#[derive(Clone, Debug)]
pub struct GuardPlan {
    /// Two opposite corners of the garden, smallest first.
    pub garden: (Vec3, Vec3),
    /// Rectangles guards cannot walk through, as smallest and largest corner.
    pub walls: Vec<(Vec3, Vec3)>,
    pub guards: Vec<GuardSpawn>,
    /// Scales how far every guard hears. 1 is normal, more is harder.
    pub hearing: f32,
    pub seed: u64,
}

/// State every guard can read and change while it thinks.
pub(crate) struct Shared {
    pub time: f32,
    pub nav: NavGrid,
    pub finder: PathFinder,
    /// Path searches still allowed this step.
    pub searches_left: u32,
    pub rng: Rng,
    pub events: Vec<GuardEvent>,
    pub alarm: f32,
    pub traps: Vec<Trap>,
    pub clouds: Vec<Cloud>,
    /// Someone is already mid-strike, so nobody else may start one.
    pub strike_busy: bool,
    /// Time from which water or smoke may be used again.
    pub next_cloud: f32,
    pub mole_speed: f32,
    /// Which way the mole has been heading. Guards only use it with a clue they just got.
    pub mole_heading: Vec3,
    /// How fast that turns, in radians per second from x to z.
    pub mole_turn: f32,
    /// Scales how far guards see. Below 1 when the lights are out.
    pub visibility: f32,
    pub scanner_works: bool,
    /// Who called out, from where, and where they saw the mole.
    pub callouts: Vec<(GuardId, Vec3, Vec3)>,
    hits_left: u32,
    mercy: f32,
    next_trap: u32,
}

impl Shared {
    pub fn emit(&mut self, guard: GuardId, kind: GuardKind, at: Vec3, what: Happening) {
        self.events.push(GuardEvent {
            guard,
            kind,
            at,
            what,
        });
    }

    fn follow_mole(&mut self, velocity: Vec3, dt: f32) {
        let before = self.mole_heading.on_ground();
        self.mole_heading = self
            .mole_heading
            .lerp(velocity, 1.0 - (-dt / HEADING_SECONDS).exp());
        let after = self.mole_heading.on_ground();
        let turn = if before.length().min(after.length()) > STILL_SPEED {
            (before.x * after.z - before.z * after.x).atan2(before.dot(after)) / dt
        } else {
            0.0
        };
        let blend = 1.0 - (-dt / HEADING_SECONDS).exp();
        self.mole_turn += (turn.clamp(-SHARPEST_TURN, SHARPEST_TURN) - self.mole_turn) * blend;
    }

    /// How far and in which direction the mole gets in this time if it keeps going the way it
    /// goes now, curve included.
    pub fn mole_way(&self, seconds: f32) -> Vec3 {
        let heading = self.mole_heading.on_ground();
        let turn = self.mole_turn;
        if turn.abs() < 0.05 {
            return heading * seconds;
        }
        // The heading is an average of the last moments, so it lags behind in a curve.
        let from = heading.z.atan2(heading.x) + turn * HEADING_SECONDS;
        let to = from + turn * seconds;
        let radius = heading.length() / turn;
        Vec3::new(to.sin() - from.sin(), 0.0, from.cos() - to.cos()) * radius
    }

    pub fn mole_is_safe(&self) -> bool {
        self.mercy > 0.0 || self.hits_left == 0
    }

    pub fn hit_mole(&mut self, guard: GuardId, kind: GuardKind, at: Vec3) {
        if self.mole_is_safe() {
            return;
        }
        self.hits_left -= 1;
        self.mercy = MERCY_SECONDS;
        self.alarm = (self.alarm + ALARM_PER_HIT).min(1.0);
        self.emit(
            guard,
            kind,
            at,
            Happening::MoleHit {
                hits_left: self.hits_left,
            },
        );
        if self.hits_left == 0 {
            self.emit(guard, kind, at, Happening::MoleCaught);
        }
    }

    pub fn new_trap_id(&mut self) -> TrapId {
        self.next_trap += 1;
        TrapId(self.next_trap)
    }
}

/// The guards of one house.
pub struct Squad {
    plan: GuardPlan,
    guards: Vec<Guard>,
    shared: Shared,
    noises: Vec<Noise>,
    /// Events from before a restart that the game has not seen yet.
    carried_over: Vec<GuardEvent>,
    damage: f32,
    exposure: f32,
    steps: u64,
    leftover: f32,
    last_mole: Option<Vec3>,
}

impl Squad {
    pub fn new(plan: GuardPlan) -> Self {
        let mut nav = NavGrid::new(plan.garden.0, plan.garden.1, 0.5);
        for &(min, max) in &plan.walls {
            nav.set_blocked(min, max, true);
        }
        let guards = plan
            .guards
            .iter()
            .enumerate()
            .map(|(id, s)| Guard::new(id, s))
            .collect();
        let shared = Shared {
            time: 0.0,
            nav,
            finder: PathFinder::default(),
            searches_left: 0,
            rng: Rng::new(plan.seed),
            events: Vec::new(),
            alarm: 0.0,
            traps: Vec::new(),
            clouds: Vec::new(),
            strike_busy: false,
            next_cloud: 0.0,
            mole_speed: 0.0,
            mole_heading: Vec3::ZERO,
            mole_turn: 0.0,
            visibility: 1.0,
            scanner_works: true,
            callouts: Vec::new(),
            hits_left: MAX_HITS,
            mercy: 0.0,
            next_trap: 0,
        };
        Self {
            plan,
            guards,
            shared,
            noises: Vec::new(),
            carried_over: Vec::new(),
            damage: 0.0,
            exposure: 0.0,
            steps: 0,
            leftover: 0.0,
            last_mole: None,
        }
    }

    /// Starts the same house over after the mole is caught. The next update also reports the end
    /// of any activity that was still running.
    pub fn restart(&mut self) {
        let mut plan = self.plan.clone();
        plan.seed = plan.seed.wrapping_add(1);
        self.stop_activities();
        let last_words = std::mem::take(&mut self.shared.events);
        *self = Self::new(plan);
        self.carried_over = last_words;
    }

    /// Tells the guards about a noise. They react on the next update.
    pub fn report_noise(&mut self, noise: Noise) {
        if noise.at.is_finite() && noise.radius.is_finite() {
            self.noises.push(noise);
        }
    }

    /// How much of the house has come down, from 0 to 1. Guards never fully relax once it starts.
    pub fn set_house_damage(&mut self, share: f32) {
        self.damage = share.clamp(0.0, 1.0);
    }

    /// Draws every guard of this kind away to deal with something, such as a burst pipe. They
    /// ignore noises until the time is up, but drop the chore if they see the mole.
    pub fn send_away(&mut self, kind: GuardKind, at: Vec3, seconds: f32) {
        for guard in self
            .guards
            .iter_mut()
            .filter(|g| g.is_present() && g.kind() == kind)
        {
            guard.send_away(at, seconds);
        }
    }

    /// Scales how far guards see: 1 is normal, less when the lights are out.
    pub fn set_visibility(&mut self, share: f32) {
        self.shared.visibility = share.max(0.0);
    }

    /// Turns the pest controller's scanner on or off, for power cuts.
    pub fn set_scanner_works(&mut self, works: bool) {
        self.shared.scanner_works = works;
    }

    /// The walkable garden. Block cells here when rubble lands, and guards walk around it.
    pub fn nav_mut(&mut self) -> &mut NavGrid {
        &mut self.shared.nav
    }

    /// Moves everything forward by one frame and returns what happened during it.
    pub fn update(&mut self, dt: f32, mole: Mole, world: &impl World) -> &[GuardEvent] {
        self.shared.events.clear();
        self.shared.events.append(&mut self.carried_over);
        if self.shared.hits_left == 0 {
            self.noises.clear();
            return &self.shared.events;
        }
        // Browsers can report empty frames. Keep the noises for the next real one.
        if !dt.is_finite() || dt <= 0.0 || !mole.at.is_finite() {
            return &self.shared.events;
        }
        let moved = self.last_mole.map_or(Vec3::ZERO, |last| mole.at - last);
        self.last_mole = Some(mole.at);
        let blend = 1.0 - (-dt / 0.15).exp();
        self.shared.mole_speed += (moved.length() / dt - self.shared.mole_speed) * blend;
        self.shared.follow_mole(moved * (1.0 / dt), dt);

        self.leftover += dt.min(LONGEST_FRAME);
        while self.leftover >= STEP && self.shared.hits_left > 0 {
            self.leftover -= STEP;
            self.step(mole, world);
        }
        if self.shared.hits_left == 0 {
            self.stop_activities();
        }
        &self.shared.events
    }

    fn stop_activities(&mut self) {
        for guard in &mut self.guards {
            guard.stop_activity(&mut self.shared);
        }
    }

    fn step(&mut self, mole: Mole, world: &impl World) {
        self.steps += 1;
        self.shared.time += STEP;
        self.shared.mercy = (self.shared.mercy - STEP).max(0.0);
        self.shared.searches_left = 2;
        self.hear();

        self.shared.strike_busy = self.guards.iter().any(Guard::is_striking);
        for (i, guard) in self.guards.iter_mut().enumerate() {
            let senses_due = (self.steps + i as u64).is_multiple_of(3);
            guard.step(mole, world, senses_due, &mut self.shared);
        }
        self.pass_on_callouts();
        self.keep_apart();
        self.step_hazards(mole, world);
    }

    fn hear(&mut self) {
        let sharpness = self.plan.hearing * (1.0 + 0.3 * self.shared.alarm);
        for noise in self.noises.drain(..) {
            if noise.kind == NoiseKind::Explosion {
                let shared = &mut self.shared;
                let events = &mut shared.events;
                let guards = &self.guards;
                shared.traps.retain(|trap| {
                    let survives = trap.at.distance(noise.at) > EXPLOSION_TRAP_RANGE;
                    if !survives {
                        events.push(GuardEvent {
                            guard: trap.placed_by,
                            kind: guards[trap.placed_by].kind(),
                            at: trap.at,
                            what: Happening::TrapDestroyed { trap: trap.id },
                        });
                    }
                    survives
                });
            }
            for guard in self.guards.iter_mut().filter(|g| g.is_present()) {
                let close = guard.at().distance(noise.at) <= EXPLOSION_DAZE_RANGE;
                match noise.kind {
                    NoiseKind::Explosion if close => guard.stun(&mut self.shared),
                    NoiseKind::Collapse => {
                        guard.watch_collapse(&noise, sharpness, &mut self.shared);
                        continue;
                    }
                    _ => {}
                }
                guard.hear(&noise, sharpness);
            }
        }
        if self.steps.is_multiple_of(HEARING_STEPS) {
            let loudest = self
                .guards
                .iter_mut()
                .map(|g| g.take_in_noise(&mut self.shared.rng, self.shared.time))
                .fold(0.0, f32::max);
            self.shared.alarm += loudest * ALARM_SHARE;
        }
        let floor = self.damage * ALARM_FROM_DAMAGE;
        self.shared.alarm = (self.shared.alarm - ALARM_FADE * STEP).max(floor).min(1.0);
    }

    fn pass_on_callouts(&mut self) {
        for (caller, from, mole) in self.shared.callouts.drain(..) {
            for guard in self
                .guards
                .iter_mut()
                .filter(|g| g.is_present() && g.id() != caller)
            {
                if guard.at().distance(from) <= SHOUT_RANGE {
                    guard.be_told(mole, self.shared.time);
                }
            }
        }
    }

    /// Nudges guards who stand on top of each other apart.
    fn keep_apart(&mut self) {
        const ROOM: f32 = 0.8;
        for i in 1..self.guards.len() {
            let (before, rest) = self.guards.split_at_mut(i);
            let b = &mut rest[0];
            for a in before.iter_mut().filter(|a| a.is_present()) {
                let apart = b.at() - a.at();
                let distance = apart.length();
                if !b.is_present() || distance >= ROOM {
                    continue;
                }
                let away = if distance > 1e-3 {
                    apart.normalized()
                } else {
                    Vec3::new(1.0, 0.0, 0.0)
                };
                // Partly sideways, so two guards walking head-on slip past each other.
                let away = away + Vec3::new(-away.z, 0.0, away.x) * 0.5;
                let push = away * ((ROOM - distance) * 0.1);
                a.nudge(push * -1.0, &self.shared.nav);
                b.nudge(push, &self.shared.nav);
            }
        }
    }

    fn step_hazards(&mut self, mole: Mole, world: &impl World) {
        let shared = &mut self.shared;
        for trap in &mut shared.traps {
            trap.arming = (trap.arming - STEP).max(0.0);
        }
        if !shared.mole_is_safe() {
            let sprung = shared.traps.iter().position(|trap| {
                trap.arming == 0.0
                    && trap.at.distance(mole.at) <= crate::Action::SetTrap.moveset().radius
            });
            if let Some(i) = sprung {
                let trap = shared.traps.swap_remove(i);
                let kind = self.guards[trap.placed_by].kind();
                shared.emit(
                    trap.placed_by,
                    kind,
                    trap.at,
                    Happening::TrapSprung { trap: trap.id },
                );
                shared.hit_mole(trap.placed_by, kind, mole.at);
            }
        }

        for cloud in &mut shared.clouds {
            cloud.step(STEP);
        }
        shared.clouds.retain(|c| c.remaining > 0.0);
        let worst = shared
            .clouds
            .iter()
            .filter(|c| c.touches(mole.at, world))
            .map(|c| (1.0 / c.kind.timing().1, c.source))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        match worst {
            _ if shared.mole_is_safe() => self.exposure = 0.0,
            Some((rate, source)) => {
                self.exposure += rate * STEP;
                if self.exposure >= 1.0 {
                    self.exposure = 0.0;
                    shared.hit_mole(source, self.guards[source].kind(), mole.at);
                }
            }
            None => self.exposure = (self.exposure - 0.5 * STEP).max(0.0),
        }
    }

    /// Guards now in the garden, placed smoothly between thinking steps.
    pub fn guards(&self) -> impl Iterator<Item = GuardView> + '_ {
        let blend = self.leftover / STEP;
        self.guards
            .iter()
            .filter(|g| g.is_present())
            .map(move |g| g.view(blend))
    }

    /// How alarmed the house is overall, from 0 to 1. Good for music and the on-screen meter.
    pub fn alertness(&self) -> f32 {
        let present = self.guards.iter().filter(|g| g.is_present());
        present
            .map(Guard::suspicion)
            .fold(self.shared.alarm, f32::max)
    }

    /// The most worked-up mood among the guards.
    pub fn mood(&self) -> Mood {
        self.guards().map(|g| g.mood).max().unwrap_or(Mood::Calm)
    }

    /// The slow alarm of the whole house, from 0 to 1. It decides when more guards join.
    pub fn alarm(&self) -> f32 {
        self.shared.alarm
    }

    pub fn hits_left(&self) -> u32 {
        self.shared.hits_left
    }

    /// Whether the mole was just hit and cannot be hurt for a moment.
    pub fn mole_is_recovering(&self) -> bool {
        self.shared.mercy > 0.0
    }

    /// How close water or smoke is to costing a hit, from 0 to 1.
    pub fn exposure(&self) -> f32 {
        self.exposure
    }

    pub fn traps(&self) -> &[Trap] {
        &self.shared.traps
    }

    pub fn clouds(&self) -> &[Cloud] {
        &self.shared.clouds
    }

    /// Takes a trap out of the ground, for equipment that disarms them.
    pub fn remove_trap(&mut self, trap: TrapId) -> bool {
        let before = self.shared.traps.len();
        self.shared.traps.retain(|t| t.id != trap);
        self.shared.traps.len() < before
    }
}
