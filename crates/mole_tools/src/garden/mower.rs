//! The runaway lawnmower. Its owner points it, pulls the cord, and lets it go. It drives over the
//! lawn and through the fence, rams what it meets three times, and gives up. A hit turns it around,
//! and then it drives home and does the same there.

use glam::Vec3;
use mole_core::Owner;

use super::{Turn, threat};
use crate::{
    Event, Item, Load, Moment, Order, Refusal, STEP, Threat, World, intent::direction,
    machine::Build, over,
};

pub(crate) const BUILD: Build = Build {
    health: 4,
    muzzle: 0.3,
    turn: 1.0,
    pitch: [0.0, 0.0],
};
/// Seconds of pulling the cord, and until the next mower is ready after the last one gave up.
const CORD: f32 = 0.8;
const LOAD: f32 = 16.0;
/// Metres per second squared, and per second.
const GAINS: f32 = 2.2;
const FASTEST: f32 = 6.0;
const BACKWARDS: f32 = 1.6;
/// Height of its front above the lawn, and half its length, in metres.
const FRONT: f32 = 0.35;
const HALF: f32 = 0.45;
/// It backs up for this long after each blow, in seconds, and gives up after this many.
const BACKS: f32 = 0.8;
const BLOWS: u32 = 3;
/// It weaves this far to each side, in radians.
const WEAVES: f32 = 0.05;
/// Longest drive in seconds, and how far from the middle of the plot it gets, in metres.
const LONGEST: f32 = 18.0;
const EDGE: [f32; 2] = [11.0, 21.0];
/// How far its driver could look ahead, for the warning, in metres.
const AHEAD: f32 = 40.0;

/// A mower on its own way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    /// Who it fights for now. A hit turns it against the one who sent it.
    pub owner: Owner,
    pub at: Vec3,
    pub yaw: f32,
    /// Below 0 while it backs up.
    pub speed: f32,
    pub blows_left: u32,
    pub age: f32,
    backs: f32,
    id: u32,
    /// Where it will hit next.
    goal: Option<Vec3>,
    /// The person it has already knocked over.
    bumped: Option<Owner>,
}

#[derive(Clone, Copy, Debug)]
enum State {
    Ready,
    Cord(f32),
    Drives(Drive),
    /// Seconds until a new one is there.
    Gone(f32),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Mower {
    state: State,
    pressed: bool,
}

impl Default for Mower {
    fn default() -> Self {
        Self {
            state: State::Ready,
            pressed: false,
        }
    }
}

impl Mower {
    pub fn drive(&self) -> Option<&Drive> {
        match &self.state {
            State::Drives(drive) => Some(drive),
            _ => None,
        }
    }

    pub fn wait(&self) -> f32 {
        match self.state {
            State::Ready => 0.0,
            State::Cord(_) | State::Drives(_) => 1.0,
            State::Gone(left) => left / LOAD,
        }
    }

    pub fn threat(&self) -> Option<Threat> {
        let drive = self.drive()?;
        let goal = drive.goal?;
        let way = goal.distance(drive.at);
        // It still gains speed at first.
        let gains = (FASTEST - drive.speed).max(0.0) / GAINS;
        let left = way / FASTEST + gains * (FASTEST - drive.speed) / FASTEST / 2.0;
        Some(threat(drive.id, Item::Mower, goal, 1.3, left.max(0.1)))
    }

    /// Something landed. A mower that is hit turns around.
    pub fn hit(&mut self, sender: Owner, load: Load, at: Vec3, events: &mut Vec<Event>) {
        let State::Drives(drive) = &mut self.state else {
            return;
        };
        let turns = !matches!(load, Load::Mower | Load::Shard);
        // The things of its own side do it too, which serves them right.
        if turns && drive.at.distance(at) < load.reach().max(0.9) && drive.age > 0.5 {
            drive.owner = drive.owner.other();
            drive.yaw += std::f32::consts::PI;
            drive.speed = 0.0;
            drive.backs = 0.0;
            drive.age = 0.0;
            drive.bumped = None;
            drive.blows_left = BLOWS;
            drive.goal = None;
            events.push(Event::Used {
                owner: sender,
                item: Item::Mower,
                moment: Moment::TurnedBack,
                at: drive.at,
            });
        }
    }

    pub fn step<W: World>(&mut self, owner: Owner, turn: &mut Turn<'_, W>) {
        let person = *turn.person(owner);
        let pressed = person.intent.fire && !std::mem::replace(&mut self.pressed, person.intent.fire);
        let free = turn.free[owner.index()];
        match &mut self.state {
            State::Drives(drive) => {
                if !drive.go_on(turn) {
                    turn.report(owner, Item::Mower, Moment::Lost, drive.at);
                    self.state = State::Gone(LOAD);
                }
                return;
            }
            State::Gone(left) => {
                *left -= STEP;
                if over(*left) {
                    self.state = State::Ready;
                }
            }
            State::Ready | State::Cord(_) => {}
        }
        let Some(machine) = turn.machines.get_mut(owner, Item::Mower) else {
            return;
        };
        if machine.is_broken() {
            self.state = State::Gone(LOAD);
            return;
        }
        let held = machine.held && free;
        match &mut self.state {
            State::Cord(left) => {
                *left -= STEP;
                if over(*left) {
                    let (at, yaw) = (machine.at, machine.yaw);
                    let id = turn.new_id();
                    self.state = State::Drives(Drive {
                        owner,
                        at: at.with_y(FRONT),
                        yaw,
                        speed: 0.5,
                        blows_left: BLOWS,
                        age: 0.0,
                        backs: 0.0,
                        id,
                        goal: None,
                        bumped: None,
                    });
                    turn.machines.let_go(owner, turn.events);
                    turn.report(owner, Item::Mower, Moment::Shot, at);
                }
            }
            State::Ready if held => {
                machine.aim(&person);
                if pressed {
                    let at = machine.at;
                    self.state = State::Cord(CORD);
                    turn.report(owner, Item::Mower, Moment::WindUp, at);
                }
            }
            State::Gone(_) if held && pressed => turn.events.push(Event::Refused {
                owner,
                why: Refusal::Loading,
            }),
            _ => {}
        }
    }
}

impl Drive {
    /// Returns false when it has given up.
    fn go_on<W: World>(&mut self, turn: &mut Turn<'_, W>) -> bool {
        self.age += STEP;
        if self.backs > 0.0 {
            self.backs -= STEP;
            let back = self.at - direction(self.yaw, 0.0) * BACKWARDS * STEP;
            if turn.world.ray(self.at, back).is_none() {
                self.at = back;
            }
            self.speed = if over(self.backs) { 0.0 } else { -BACKWARDS };
            return true;
        }
        if self.blows_left == 0 || self.age > LONGEST {
            return false;
        }
        self.speed = (self.speed + GAINS * STEP).min(FASTEST);
        let weave = libm::sinf(self.age * 5.0) * WEAVES;
        let ahead = direction(self.yaw + weave, 0.0);
        let nose = ahead * (HALF + self.speed * STEP);
        // The warning looks far ahead, but not in every step.
        if (self.age / STEP) as u32 % 10 == 1 {
            let straight = direction(self.yaw, 0.0);
            self.goal = turn.world.ray(self.at, self.at + straight * AHEAD);
        }

        for who in Owner::BOTH {
            let own = who == self.owner && self.age < 1.5;
            if !own && self.bumped != Some(who) && turn.touches(who, self.at, HALF + 0.35) {
                self.bumped = Some(who);
                turn.orders.push(Order::Knock { owner: who });
            }
        }
        // Its own machine is where it came from.
        let machine = turn.machines.iter().find(|m| {
            m.owner != self.owner && !m.is_broken() && {
                let way = m.at.with_y(self.at.y) - self.at;
                way.length() < HALF + 0.7 && way.dot(ahead) > 0.0
            }
        });
        let machine = machine.map(|m| m.at.with_y(self.at.y));
        if let Some(at) = turn.world.ray(self.at, self.at + nose).or(machine) {
            turn.orders.push(Order::Strike {
                load: Load::Mower,
                owner: self.owner,
                at,
                velocity: ahead * self.speed,
            });
            turn.report(self.owner, Item::Mower, Moment::Hit, at);
            self.blows_left -= 1;
            self.backs = BACKS;
            return true;
        }
        self.at += ahead * self.speed * STEP;
        self.at.x.abs() < EDGE[0] && self.at.z.abs() < EDGE[1]
    }
}
