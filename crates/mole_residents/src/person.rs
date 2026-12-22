//! One resident: dozing, listening, running out, and then watching from the garden.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use crate::home::Home;
use crate::random::Random;
use crate::{Event, Happening, Rubble, STEP, Surroundings};

const GRAVITY: f32 = 11.0;
/// Creaking from this strain on wakes people, and below the second number they doze off again.
const CREAKS: f32 = 0.35;
const QUIET: f32 = 0.2;
/// From this strain on the house is about to break, and everybody runs as fast as they can.
const BREAKING: f32 = 0.85;
/// Nerves lost in a second of the loudest creaking, and when others scream. The first crack takes
/// all of them, because walls can fall one second later.
const NERVES_PER_SECOND: f32 = 1.6;
const NERVES_PER_SCREAM: f32 = 1.2;
/// Everybody takes at least this long to understand what they heard.
const STARTLED: f32 = 0.15;
/// How much faster people run while the house breaks.
const RUSH: f32 = 1.5;
/// Once a part has come loose, people shoot out of the house like in a cartoon, until they are this
/// many metres from its walls.
const DASH: f32 = 10.0;
const FROM_WALLS: f32 = 2.0;
const STROLL: f32 = 1.3;
const DODGE: f32 = 5.5;
/// Metres per second gained in a second, and radians turned.
const SPEED_UP: f32 = 60.0;
const TURN: f32 = 11.0;
/// Metres between two people who run through a door one after the other.
const QUEUE: f32 = 0.75;
/// People jump down from anything higher than this. Speed at the start of the jump.
const STEP_DOWN: f32 = 0.3;
const HOP: f32 = 1.6;
/// Seconds between two looks around for danger, and how far ahead people see rubble coming.
const LOOK: f32 = 0.1;
const FORESEE: f32 = 1.2;
/// Metres that people keep from rubble, and the height below which it could touch them.
const FROM_RUBBLE: f32 = 1.0;
const HEAD: f32 = 2.1;
/// The mole is looked at from the first distance, and run away from at the second.
const SEES_MOLE: f32 = 8.0;
const FROM_MOLE: f32 = 3.5;
/// Metres that people keep from a burning fuse. The blast itself is smaller.
const FROM_CHARGE: f32 = 7.0;
/// Seconds before the mole is a surprise again.
const FORGETS_MOLE: f32 = 8.0;
/// A fall of this share of the house makes people scream.
const SHOCKING: f32 = 0.03;
/// Seconds without creaks or falling parts after which even this gets boring.
const BORED: f32 = 8.0;
/// Metres from the middle of the group to the one who runs in circles around it.
const LAP: f32 = 2.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Tall,
    Small,
}

/// What a resident is seen doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Dozing,
    /// Wide awake, looking about.
    Listening,
    Walking,
    /// Arms up and screaming, on the run or on the spot.
    Panicking,
}

/// A resident as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResidentView {
    pub look: Look,
    pub doing: Doing,
    /// Since they began doing it.
    pub seconds: f32,
    /// Feet.
    pub at: [f32; 3],
    pub yaw: f32,
}

/// What somebody does when a large part of the house comes down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temper {
    /// Waves and screams on the spot.
    Screams,
    /// Runs in circles around the others.
    Circles,
    /// Stares with an open mouth.
    Stares,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Inside,
    Fleeing,
    Outside,
}

/// What the others need to know about somebody.
#[derive(Clone, Copy)]
pub struct Neighbour {
    at: Vec2,
    goal: Vec2,
    fleeing: bool,
    /// Metres left to the meeting place.
    left: f32,
    speed: f32,
}

/// What everybody shares in one step.
pub struct Moment<'a> {
    pub around: &'a Surroundings<'a>,
    pub home: &'a Home,
    pub everybody: &'a [Neighbour],
    /// How many people started to scream in the last step.
    pub screams: usize,
    pub time: f32,
}

#[derive(Clone, Copy)]
struct Seen {
    at: Vec3,
    yaw: f32,
}

pub struct Person {
    id: usize,
    look: Look,
    temper: Temper,
    state: State,
    /// Between 0 and 1. At 0 they run.
    nerves: f32,
    /// Seconds since the first creak, while still inside.
    awake: Option<f32>,
    /// Heard something break, or saw it fall, before they were out.
    hurries: bool,
    dashes: bool,
    /// Their own place outside.
    place: Vec2,
    at: Vec3,
    before: Seen,
    yaw: f32,
    speed: f32,
    falling: f32,
    /// Corners still to walk through, the next one last.
    path: Vec<Vec2>,
    /// The next look around, and when they last had a reason to run, scream or listen.
    looks_at: f32,
    dodging: bool,
    unsafe_at: f32,
    shocked_until: f32,
    disturbed_at: f32,
    saw_mole_at: f32,
    doing: Doing,
    seconds: f32,
    /// Rubble near enough to matter, kept between looks to save memory work.
    near: Vec<Rubble>,
}

impl Person {
    pub fn new(
        id: usize,
        temper: Temper,
        start: Vec2,
        place: Vec2,
        home: &Home,
        random: &mut Random,
    ) -> Self {
        let at = Vec3::new(start.x, home.height(start), start.y);
        let yaw = random.between(-PI, PI);
        Self {
            id,
            look: if id.is_multiple_of(2) {
                Look::Small
            } else {
                Look::Tall
            },
            temper,
            state: State::Inside,
            nerves: random.between(0.5, 1.0),
            awake: None,
            hurries: false,
            dashes: false,
            place,
            at,
            before: Seen { at, yaw },
            yaw,
            speed: 0.0,
            falling: 0.0,
            path: Vec::new(),
            looks_at: id as f32 * LOOK / 4.0,
            dodging: false,
            unsafe_at: f32::NEG_INFINITY,
            shocked_until: f32::NEG_INFINITY,
            disturbed_at: f32::NEG_INFINITY,
            saw_mole_at: f32::NEG_INFINITY,
            doing: Doing::Dozing,
            seconds: random.between(0.0, 5.0),
            near: Vec::new(),
        }
    }

    pub fn is_outside(&self) -> bool {
        self.state == State::Outside
    }

    pub fn is_fleeing(&self) -> bool {
        self.state == State::Fleeing
    }

    pub fn spot(&self) -> Vec2 {
        Vec2::new(self.at.x, self.at.z)
    }

    pub fn neighbour(&self, home: &Home) -> Neighbour {
        let at = self.spot();
        Neighbour {
            at,
            goal: self.path.first().copied().unwrap_or(at),
            fleeing: self.is_fleeing(),
            left: home.ground.metres(&home.way, at).unwrap_or(0.0),
            speed: self.speed,
        }
    }

    pub fn view(&self, blend: f32) -> ResidentView {
        // The short way round, so that nobody spins when the angle passes half a turn.
        let turn = (self.yaw - self.before.yaw + PI).rem_euclid(TAU) - PI;
        ResidentView {
            look: self.look,
            doing: self.doing,
            seconds: self.seconds + blend * STEP,
            at: self.before.at.lerp(self.at, blend).to_array(),
            yaw: self.before.yaw + turn * blend,
        }
    }

    pub fn event(&self, what: Happening) -> Event {
        Event {
            resident: self.id,
            look: self.look,
            at: self.at.to_array(),
            what,
        }
    }

    pub fn step(&mut self, now: &Moment, random: &mut Random, events: &mut Vec<Event>) {
        self.before = Seen {
            at: self.at,
            yaw: self.yaw,
        };
        let doing = match self.state {
            State::Inside => self.listen(now, events),
            State::Fleeing => self.flee(now, events),
            State::Outside => self.watch(now, random, events),
        };
        self.fall(now.home);
        self.seconds += STEP;
        if doing != self.doing {
            (self.doing, self.seconds) = (doing, 0.0);
        }
    }

    /// Inside: loses nerves with every creak, and runs when they are gone.
    fn listen(&mut self, now: &Moment, events: &mut Vec<Event>) -> Doing {
        let around = now.around;
        let ticking = !around.charges.is_empty();
        let alarmed = around.strain >= CREAKS || around.cracked || ticking || now.screams > 0;
        if self.awake.is_none() && (alarmed || around.fell > 0.0) {
            self.awake = Some(0.0);
            events.push(self.event(Happening::WokeUp));
        }
        let Some(awake) = &mut self.awake else {
            return Doing::Dozing;
        };
        *awake += STEP;
        let awake = *awake;
        let creaking = ((around.strain - CREAKS) / (BREAKING - CREAKS)).clamp(0.0, 1.0);
        self.nerves -= creaking * creaking * NERVES_PER_SECOND * STEP;
        if around.cracked || ticking {
            self.nerves = 0.0;
            self.hurries = true;
        }
        self.nerves -= NERVES_PER_SCREAM * now.screams as f32;
        if alarmed {
            self.disturbed_at = now.time;
        }
        // Nobody waits to think when the house already comes down.
        self.dashes = around.fell > 0.0;
        if self.dashes || (self.nerves <= 0.0 && awake >= STARTLED) {
            self.state = State::Fleeing;
            self.path = now.home.ground.path(&now.home.way, self.spot(), self.place);
            self.path.reverse();
            events.push(self.event(Happening::Fled));
            return Doing::Panicking;
        }
        if around.strain < QUIET && now.time - self.disturbed_at > BORED {
            self.awake = None;
        }
        Doing::Listening
    }

    fn flee(&mut self, now: &Moment, events: &mut Vec<Event>) -> Doing {
        let base = match self.look {
            Look::Tall => 4.6,
            Look::Small => 4.0,
        };
        let near = now.home.away(self.spot()) < FROM_WALLS;
        self.hurries |= now.around.cracked || now.around.strain >= BREAKING;
        self.dashes |= now.around.fell > 0.0;
        let mut speed = match (near, self.dashes, self.hurries) {
            (true, true, _) => DASH,
            (true, false, true) => base * RUSH,
            _ => base,
        };
        // Whoever is closer to the garden goes first through the door.
        let me = now.everybody[self.id];
        for (id, other) in now.everybody.iter().enumerate() {
            let first = other.fleeing && (other.left, id) < (me.left, self.id);
            if first && other.at.distance(me.at) < QUEUE {
                speed = speed.min(other.speed * 0.8);
            }
        }
        if self.walk(speed) {
            self.state = State::Outside;
            self.shocked_until = now.time + 1.5;
            self.disturbed_at = now.time;
            events.push(self.event(Happening::ReachedSafety));
        }
        Doing::Panicking
    }

    /// Outside: stays out of danger first, then makes a scene.
    fn watch(&mut self, now: &Moment, random: &mut Random, events: &mut Vec<Event>) -> Doing {
        let around = now.around;
        if around.fell >= SHOCKING {
            if now.time > self.shocked_until {
                events.push(self.event(Happening::Gasped));
            }
            self.shocked_until = now.time + random.between(2.5, 4.5);
        }
        if around.strain >= CREAKS || around.cracked || around.fell > 0.0 {
            self.disturbed_at = now.time;
        }
        let mole = around.mole.map(|m| Vec2::new(m[0], m[2]));
        let mole = mole.filter(|m| m.distance(self.spot()) < SEES_MOLE);
        if mole.is_some() {
            if now.time - self.saw_mole_at > FORGETS_MOLE {
                events.push(self.event(Happening::SawMole));
            }
            self.saw_mole_at = now.time;
            self.disturbed_at = now.time;
        }
        if now.time >= self.looks_at {
            self.looks_at = now.time + LOOK;
            self.look_around(now, mole, events);
        }

        let shocked = now.time < self.shocked_until;
        if self.dodging {
            if self.walk(DODGE) {
                self.dodging = false;
            }
            return Doing::Panicking;
        }
        if shocked && self.temper == Temper::Circles && self.run_a_lap(now) {
            self.walk(4.6);
            return Doing::Panicking;
        }
        if !self.path.is_empty() {
            self.walk(STROLL);
            return Doing::Walking;
        }
        self.speed = 0.0;
        self.face(mole.unwrap_or_else(|| now.home.house_from(self.spot())));
        if shocked && self.temper != Temper::Stares {
            Doing::Panicking
        } else if shocked || now.time - self.disturbed_at < BORED {
            Doing::Listening
        } else {
            Doing::Dozing
        }
    }

    /// Runs from anything that comes too near, and goes back when all is well again.
    fn look_around(&mut self, now: &Moment, mole: Option<Vec2>, events: &mut Vec<Event>) {
        let here = self.spot();
        self.near.clear();
        let near = now.around.rubble.iter().filter(|r| reaches(r, here, 8.0));
        self.near.extend(near);
        if !self.near.is_empty() && self.near.iter().any(|r| speed(r) > 0.5) {
            self.disturbed_at = now.time;
        }
        let from_charges = |at: Vec2| {
            let charges = now.around.charges.iter();
            let gaps = charges.map(|c| Vec2::new(c[0], c[2]).distance(at));
            gaps.fold(f32::INFINITY, f32::min)
        };
        let safe = |at: Vec2| {
            self.near.iter().all(|r| clearance(r, at) > FROM_RUBBLE)
                && mole.is_none_or(|m| m.distance(at) > FROM_MOLE)
                && from_charges(at) > FROM_CHARGE
                && (now.around.lawn)(at.to_array())
        };
        let goal = self.path.first().copied().unwrap_or(here);
        if safe(here) && safe(goal) {
            let done = self.path.is_empty() && !self.dodging;
            // The mole and charges will be gone soon, so wait for that. Rubble and holes stay.
            let waits = mole.is_some_and(|m| m.distance(self.place) <= FROM_MOLE)
                || from_charges(self.place) <= FROM_CHARGE;
            let away = here.distance(self.place) > 0.3 && now.time - self.unsafe_at > 2.0;
            if done && away && !waits {
                let home = now.home;
                let blocked = |r: &Rubble| {
                    let steps = (here.distance(self.place) / 0.5).ceil() as usize;
                    (0..=steps).any(|s| {
                        let at = here.lerp(self.place, s as f32 / steps as f32);
                        clearance(r, at) <= FROM_RUBBLE
                    })
                };
                if !safe(self.place) || now.around.rubble.iter().any(blocked) {
                    self.place = here;
                } else if home.ground.is_clear(here, self.place) {
                    self.path.push(self.place);
                } else {
                    self.path = home.ground.path(&home.way, here, self.place);
                    self.path.reverse();
                }
            }
            return;
        }
        self.unsafe_at = now.time;
        let spots = [1.5, 3.0, 5.0].into_iter().flat_map(|far| {
            (0..16).map(move |i| here + Vec2::from_angle(i as f32 * TAU / 16.0) * far)
        });
        let others = now.everybody.iter().enumerate();
        let others = others.filter(|(id, _)| *id != self.id).map(|(_, o)| o);
        let score = |at: Vec2| {
            let rubble = self.near.iter().map(|r| clearance(r, at));
            let rubble = rubble.fold(2.5, f32::min);
            let mole = mole.map_or(0.0, |m| m.distance(at).min(FROM_MOLE + 1.5));
            let crowd = others.clone().filter(|o| o.goal.distance(at) < 0.8).count();
            let charge = from_charges(at).min(FROM_CHARGE + 1.0);
            rubble * 2.0 + mole + charge * 2.0 - at.distance(here) * 0.3 - crowd as f32
        };
        let best = spots
            .filter(|at| !now.home.is_inside(*at) && now.home.ground.is_clear(here, *at))
            .filter(|at| (now.around.lawn)(at.to_array()))
            .map(|at| (score(at), at))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, best)) = best {
            if !self.dodging {
                events.push(self.event(Happening::Dodged));
            }
            self.dodging = true;
            self.path.clear();
            self.path.push(best);
        }
    }

    /// Keeps the next corner of a circle around the group ahead. Returns false without room for it.
    fn run_a_lap(&mut self, now: &Moment) -> bool {
        if !self.path.is_empty() && self.spot().distance(self.path[0]) > 0.4 {
            return true;
        }
        let middle = now.home.meeting;
        let from = self.spot() - middle;
        let next = middle + Vec2::from_angle(from.to_angle() + TAU / 10.0) * LAP;
        let free = now.home.ground.is_clear(self.spot(), next)
            && (now.around.lawn)(next.to_array())
            && self.near.iter().all(|r| clearance(r, next) > FROM_RUBBLE);
        self.path.clear();
        if free {
            self.path.push(next);
        }
        free
    }

    /// Goes on along the path. Returns true at its end.
    fn walk(&mut self, speed: f32) -> bool {
        self.speed += (speed - self.speed).clamp(-SPEED_UP * STEP, SPEED_UP * STEP);
        let mut left = self.speed * STEP;
        while let Some(corner) = self.path.last().copied() {
            let way = corner - self.spot();
            let far = way.length();
            if far > left {
                let to = self.spot() + way * (left / far);
                (self.at.x, self.at.z) = (to.x, to.y);
                self.face(corner);
                return false;
            }
            left -= far;
            (self.at.x, self.at.z) = (corner.x, corner.y);
            self.path.pop();
        }
        true
    }

    fn face(&mut self, at: Vec2) {
        let way = at - self.spot();
        if way.length() > 0.05 {
            let turn = (way.x.atan2(way.y) - self.yaw + PI).rem_euclid(TAU) - PI;
            self.yaw += turn.clamp(-TURN * STEP, TURN * STEP);
        }
    }

    /// Keeps the feet on the floor or the lawn. From a high door people jump.
    fn fall(&mut self, home: &Home) {
        let ground = home.height(self.spot());
        let above = self.at.y - ground;
        if self.falling == 0.0 && above < STEP_DOWN {
            self.at.y -= above.clamp(-2.0 * STEP, 2.0 * STEP);
            return;
        }
        if self.falling == 0.0 {
            self.falling = HOP;
        }
        self.falling -= GRAVITY * STEP;
        self.at.y += self.falling * STEP;
        if self.at.y <= ground {
            (self.at.y, self.falling) = (ground, 0.0);
        }
    }
}

fn speed(rubble: &Rubble) -> f32 {
    Vec3::from(rubble.velocity).length()
}

/// Whether rubble can come within `far` metres of a point before the next few looks.
fn reaches(rubble: &Rubble, at: Vec2, far: f32) -> bool {
    let from = Vec2::new(rubble.at[0], rubble.at[2]);
    from.distance(at) < far + rubble.radius + speed(rubble) * FORESEE
}

/// How near rubble gets to a point on the lawn in the next moment, if it goes on like now.
fn clearance(rubble: &Rubble, at: Vec2) -> f32 {
    const LOOKS: usize = 6;
    let (from, velocity) = (Vec3::from(rubble.at), Vec3::from(rubble.velocity));
    let moves = velocity.length() > 0.3;
    let looks = if moves { LOOKS } else { 0 };
    (0..=looks)
        .filter_map(|i| {
            let t = i as f32 / LOOKS as f32 * FORESEE;
            let mut then = from + velocity * t;
            if moves {
                then.y = (then.y - GRAVITY / 2.0 * t * t).max(0.0);
            }
            let low = then.y - rubble.radius < HEAD;
            low.then(|| Vec2::new(then.x, then.z).distance(at) - rubble.radius)
        })
        .fold(f32::INFINITY, f32::min)
}
