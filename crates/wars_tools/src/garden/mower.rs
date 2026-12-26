//! The runaway lawnmower. Once it is on, it starts again and again by itself. It drives over the
//! lawn and through the fence, rams what it meets three times, and then its engine blows up. A hit turns it around,
//! and then it drives back and does the same there.

use std::f32::consts::PI;

use glam::Vec3;
use wars_core::{BurstKind, Owner};

use super::{Wait, touches};
use crate::{
    Body, Context, Effect, Fate, Gadget, Input, Item, Load, Model, Moment, Mover, Moving, Order,
    Part, Reach, Readiness, STEP, Threat, ahead, intent::direction, mover::Toss, over,
};

/// Animals this close run from it, in metres.
const LOUD: f32 = 1.4;
/// How far it can be turned to each side, in radians.
const TURN: f32 = 1.0;
/// Seconds for which it coughs before it starts, and until it is back after it gave up.
const CORD: f32 = 0.8;
const LOAD: f32 = 85.0;
/// Metres per second squared, and per second.
const GAINS: f32 = 2.2;
const FASTEST: f32 = 6.0;
const BACKWARDS: f32 = 1.6;
/// Height of its front above the lawn, half its length, and how near it touches things to its
/// side, in metres.
const FRONT: f32 = 0.35;
const HALF: f32 = 0.45;
const SIDE: f32 = 0.7;
/// It backs up for this long after each blow, in seconds, and gives up after this many.
const BACKS: f32 = 0.8;
const BLOWS: u32 = 3;
/// It weaves this far to each side, in radians.
const WEAVES: f32 = 0.05;
/// Longest drive in seconds, and how far from the middle of the plot it gets, as x and z in metres.
const LONGEST: f32 = 18.0;
const EDGE: [f32; 2] = [10.5, 20.5];
/// It does not run into its owner in this time, in seconds.
const LEAVES: f32 = 1.5;
/// How far the warning looks ahead, in metres, and in every how many steps.
const AHEAD: f32 = 40.0;
const LOOKS: u32 = 10;
/// People who are farther away from its goal than this are safe, in metres.
const WIDE: f32 = 1.3;
/// It lies on its side for this long after somebody pulled the lawn away, in seconds.
const LIES: f32 = 2.5;
/// A person who hits it with a rock comes this close, in metres.
const HIT: f32 = 0.9;

/// A mower on its own way.
#[derive(Clone, Copy, Debug)]
struct Drive {
    /// Who it fights for now. A hit turns it against whoever sent it.
    side: Owner,
    at: Vec3,
    yaw: f32,
    speed: f32,
    blows_left: u32,
    age: f32,
    steps: u32,
    /// Seconds for which it still backs up.
    backs: f32,
    id: u32,
    /// Where it will hit next.
    goal: Option<Vec3>,
    /// It has already knocked this person over.
    bumped: Option<Owner>,
    /// A rug has thrown it over the fence.
    toss: Option<Toss>,
    /// Seconds for which it still lies on its side, after which it goes home.
    lies: Option<f32>,
}

#[derive(Debug, Default)]
pub(super) struct Mower {
    cord: Option<f32>,
    drive: Option<Drive>,
    wait: Wait,
}

impl Drive {
    fn new(side: Owner, at: Vec3, yaw: f32, id: u32) -> Self {
        Self {
            side,
            at: at.with_y(FRONT),
            yaw,
            speed: 0.5,
            blows_left: BLOWS,
            age: 0.0,
            steps: 0,
            backs: 0.0,
            id,
            goal: None,
            bumped: None,
            toss: None,
            lies: None,
        }
    }

    /// Returns false when it has given up.
    fn go_on(&mut self, input: &Input, cx: &mut Context) -> bool {
        self.age += STEP;
        self.steps += 1;
        if let Some(left) = &mut self.lies {
            *left -= STEP;
            return !over(*left);
        }
        if let Some(toss) = &mut self.toss {
            if toss.pass() {
                // It starts its way anew, against its owner.
                *self = Self::new(self.side.other(), toss.at(), self.yaw, self.id);
                self.yaw = ahead(self.side);
            } else {
                self.at = toss.at() + Vec3::Y * FRONT;
            }
            return true;
        }
        if self.backs > 0.0 {
            self.backs -= STEP;
            let back = self.at - direction(self.yaw, 0.0) * BACKWARDS * STEP;
            if cx.world.ray(self.at, back).is_none() {
                self.at = back;
            }
            self.speed = 0.0;
            return true;
        }
        if self.blows_left == 0 || self.age > LONGEST {
            return false;
        }
        self.speed = (self.speed + GAINS * STEP).min(FASTEST);
        let ahead = direction(self.yaw + libm::sinf(self.age * 5.0) * WEAVES, 0.0);
        if self.steps % LOOKS == 1 {
            let straight = direction(self.yaw, 0.0);
            self.goal = cx.world.ray(self.at, self.at + straight * AHEAD);
        }

        for (who, person) in [(cx.owner, input.person), (cx.owner.other(), input.foe)] {
            let own = who == self.side && self.age < LEAVES;
            if !own && self.bumped != Some(who) && touches(person, self.at, SIDE) {
                self.bumped = Some(who);
                let push = direction(self.yaw, 0.0) * 3.4 + Vec3::Y * 3.4;
                let who = who.into();
                cx.orders.push(Order::KnockOver { who, push });
            }
        }
        cx.effects.push(Effect::Splash {
            at: self.at,
            reach: LOUD,
        });
        let nose = ahead * (HALF + self.speed * STEP);
        let wall = cx.world.ray(self.at, self.at + nose);
        let wall = wall.or_else(|| {
            let what = (self.id, Load::Mower);
            cx.runs_into(self.side.other(), what, [self.at, self.at + nose])
        });
        if let Some(at) = wall.or_else(|| self.machine(ahead, cx)) {
            cx.orders.push(Order::Strike {
                load: Load::Mower,
                owner: self.side,
                at,
                velocity: ahead * self.speed,
            });
            cx.happens(Item::Lawnmower, Moment::Works, at);
            self.blows_left -= 1;
            self.backs = BACKS;
            return true;
        }
        self.at += ahead * self.speed * STEP;
        self.at.x.abs() < EDGE[0] && self.at.z.abs() < EDGE[1]
    }

    /// A machine of the side that it drives against, if it runs into one now.
    fn machine(&self, ahead: Vec3, cx: &Context) -> Option<Vec3> {
        if self.side != cx.owner {
            return None;
        }
        let places = cx.foe_machines.iter().map(|at| at.with_y(self.at.y));
        let mut met = places.filter(|at| {
            let way = *at - self.at;
            way.length() < HALF + SIDE && way.dot(ahead) > 0.0
        });
        met.next()
    }

    /// Whether it is on its wheels.
    fn drives(&self) -> bool {
        self.toss.is_none() && self.lies.is_none()
    }

    /// Seconds until it reaches a place.
    fn seconds_to(&self, goal: Vec3) -> f32 {
        let missing = (FASTEST - self.speed).max(0.0);
        // It still gains speed at first, and so loses some time.
        goal.distance(self.at) / FASTEST + missing * missing / (2.0 * GAINS * FASTEST)
    }
}

impl Gadget for Mower {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.wait.pass();
        if let Some(drive) = &mut self.drive
            && !drive.go_on(input, cx)
        {
            let (at, owner, fell) = (drive.at, drive.side, drive.lies.is_some());
            self.drive = None;
            if !fell {
                cx.orders.push(Order::Burst {
                    kind: BurstKind::Backfire,
                    owner,
                    at: at + Vec3::Y * 0.4,
                });
            }
            self.wait.begin(LOAD * cx.tuning.wait);
            cx.happens(Item::Lawnmower, Moment::Stopped, at);
        }
        let away = self.drive.is_some() || !self.wait.over();
        let owner = cx.owner;
        let Some(body) = cx.body.as_deref_mut() else {
            return;
        };
        body.away = away;
        let body = *body;
        if away || !body.runs() || cx.pulled {
            self.cord = None;
            return;
        }
        let Some(left) = &mut self.cord else {
            let Some(goal) = cx.target(body.at, Reach::Low) else {
                return;
            };
            let way = goal - body.at;
            if let Some(body) = cx.body.as_deref_mut() {
                body.turn(libm::atan2f(way.x, -way.z), TURN);
            }
            self.cord = Some(CORD);
            return cx.happens(Item::Lawnmower, Moment::Warns, body.at);
        };
        *left -= STEP;
        if over(*left) {
            self.cord = None;
            self.drive = Some(Drive::new(owner, body.at, body.yaw, cx.new_id()));
            if let Some(body) = cx.body.as_deref_mut() {
                body.away = true;
            }
            cx.happens(Item::Lawnmower, Moment::Fires, body.at);
        }
    }

    fn landed(&mut self, load: Load, at: Vec3) {
        let Some(drive) = &mut self.drive else { return };
        let turns = !matches!(load, Load::Mower | Load::Shard) && drive.drives();
        if turns && drive.age > 0.5 && drive.at.distance(at) < load.reach().max(HIT) {
            // It starts its way anew, against the other side.
            let (side, id) = (drive.side.other(), drive.id);
            *drive = Drive::new(side, drive.at, drive.yaw + PI, id);
        }
    }

    fn broke(&mut self) {
        self.cord = None;
    }

    fn movers(&self, out: &mut Vec<Mover>) {
        out.extend(self.drive.filter(Drive::drives).map(|drive| Mover {
            id: drive.id,
            what: Moving::Thing(Load::Mower),
            owner: drive.side,
            at: drive.at,
            velocity: direction(drive.yaw, 0.0) * drive.speed,
            runs: true,
        }));
    }

    fn meet(&mut self, id: u32, fate: Fate) -> bool {
        let Some(drive) = self.drive.as_mut().filter(|drive| drive.id == id) else {
            return false;
        };
        drive.goal = None;
        match fate {
            Fate::Thrown { to } => drive.toss = Some(Toss::new(drive.at.with_y(0.0), to)),
            Fate::Down | Fate::Caught => drive.lies = Some(LIES),
        }
        true
    }

    fn readiness(&self) -> Readiness {
        if self.drive.is_some() || self.cord.is_some() {
            Readiness::Waiting(1.0)
        } else if self.wait.over() {
            Readiness::Ready
        } else {
            Readiness::Waiting(self.wait.share())
        }
    }

    fn threats(&self, out: &mut Vec<Threat>) {
        let Some(drive) = &self.drive else { return };
        if let Some(goal) = drive.goal {
            out.push(Threat {
                id: drive.id,
                item: Item::Lawnmower,
                at: goal,
                radius: WIDE,
                left: drive.seconds_to(goal).max(0.1),
            });
        }
    }

    fn show(&self, body: Option<&Body>, out: &mut Vec<Part>) {
        if let Some(drive) = &self.drive {
            let at = drive.at.with_y(0.0);
            let mut part = Part::new(Model::Lawnmower, at, drive.yaw);
            // It shakes, and more so after a blow.
            let shakes = if drive.backs > 0.0 { 0.12 } else { 0.03 };
            part.roll = libm::sinf(drive.age * 40.0) * shakes;
            if drive.lies.is_some() {
                part.roll = 1.4;
            }
            if let Some(toss) = drive.toss {
                part.at = toss.at();
                part.pitch = -toss.turn();
            }
            out.push(part);
        } else if let Some(body) = body.filter(|body| !body.away) {
            let mut part = Part::new(Model::Lawnmower, body.at, body.yaw);
            part.roll = if body.broken() { 1.2 } else { 0.0 };
            out.push(part);
        }
    }
}
