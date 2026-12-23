//! The firework box. One match sends up six rockets, one after the other. They make many small
//! bangs, and they are the only thing that reaches a plane.

use glam::Vec3;
use mole_core::Owner;

use super::{Turn, threat};
use crate::{
    Event, Item, Load, Moment, Order, Refusal, STEP, Shot, Threat, World, aim::landing_of,
    machine::Build, over, tools::scramble,
};

pub(crate) const BUILD: Build = Build {
    health: 3,
    muzzle: 0.9,
    turn: 1.2,
    pitch: [0.0, 1.4],
};
/// Seconds of burning fuse, which warn the other side, and until the box is full again.
const FUSE: f32 = 1.5;
const LOAD: f32 = 14.0;
pub const ROCKETS: u32 = 6;
/// Seconds between two rockets.
const PAUSE: f32 = 0.3;
/// Metres per second, and seconds until a rocket goes off by itself.
pub(crate) const SPEED: f32 = 20.0;
const LASTS: f32 = 1.9;
/// How far the rockets fly apart, in radians.
const APART: f32 = 0.09;
/// A rocket turns towards a plane that is this close and not farther to the side than this cosine.
const SEES: f32 = 45.0;
const AHEAD: f32 = 0.75;
const STEER: f32 = 3.5;
/// Close enough to scare a pilot, in metres.
const SCARES: f32 = 3.5;

/// One rocket in the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rocket {
    pub owner: Owner,
    pub at: Vec3,
    pub velocity: Vec3,
    /// Seconds until it goes off by itself.
    pub left: f32,
}

impl Rocket {
    /// Flies for one step. Returns false when it has gone off.
    pub(crate) fn fly<W: World>(&mut self, turn: &mut Turn<'_, W>) -> bool {
        self.left -= STEP;
        self.chase(turn);
        let way = self.velocity * STEP;
        let wall = turn.world.ray(self.at, self.at + way);
        let person = self.owner.other();
        let near = turn.touches(person, self.at, 0.4);
        if let Some(at) = wall {
            turn.orders.push(Order::Strike {
                load: Load::Rocket,
                owner: self.owner,
                at,
                velocity: self.velocity,
            });
        }
        if near {
            turn.orders.push(Order::Knock { owner: person });
        }
        self.at = wall.unwrap_or(self.at + way);
        let goes_off = wall.is_some() || near || over(self.left) || self.scares(turn);
        if goes_off {
            turn.report(self.owner, Item::Fireworks, Moment::Hit, self.at);
        }
        !goes_off
    }

    fn chase<W: World>(&mut self, turn: &Turn<'_, W>) {
        let plane = turn.planes[self.owner.other().index()].as_ref();
        let Some(at) = plane.filter(|p| p.left > 0.0).and_then(|p| p.position()) else {
            return;
        };
        let way = at - self.at;
        let ahead = self.velocity.normalize_or(Vec3::Y);
        let wanted = way.normalize_or(ahead);
        if way.length() < SEES && ahead.dot(wanted) > AHEAD {
            let steered = ahead.lerp(wanted, (STEER * STEP).min(1.0));
            self.velocity = steered.normalize_or(ahead) * SPEED;
        }
    }

    /// A plane that is close by loses its load where it is now. Returns whether there was one.
    fn scares<W: World>(&self, turn: &mut Turn<'_, W>) -> bool {
        let owner = self.owner.other();
        let Some(plane) = &mut turn.planes[owner.index()] else {
            return false;
        };
        let Some(at) = plane.position().filter(|_| plane.left > 0.0) else {
            return false;
        };
        if at.distance(self.at) > SCARES {
            return false;
        }
        plane.drop_now(turn.world);
        let owner = self.owner;
        turn.events.push(Event::PlaneScared { owner, at });
        true
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Box {
    shot: Shot,
    /// Rockets that still wait for their turn, and seconds until the next one.
    waiting: u32,
    pause: f32,
    coming: Option<(u32, Vec3, f32)>,
    pressed: bool,
}

impl Box {
    pub fn wait(&self) -> f32 {
        match self.shot {
            Shot::Ready => 0.0,
            Shot::WindingUp { .. } => 1.0,
            Shot::Loading { share, .. } => share,
        }
    }

    pub fn threat(&self) -> Option<Threat> {
        let (id, at, left) = self.coming?;
        Some(threat(id, Item::Fireworks, at, 2.2, left))
    }

    pub fn step<W: World>(
        &mut self,
        owner: Owner,
        turn: &mut Turn<'_, W>,
        rockets: &mut Vec<Rocket>,
    ) {
        if let Some((_, _, left)) = &mut self.coming {
            *left -= STEP;
            if over(*left) {
                self.coming = None;
            }
        }
        let person = *turn.person(owner);
        let pressed = person.intent.fire && !std::mem::replace(&mut self.pressed, person.intent.fire);
        let free = turn.free[owner.index()];
        let Some(machine) = turn.machines.get_mut(owner, Item::Fireworks) else {
            return;
        };
        if machine.is_broken() {
            self.shot = Shot::load(LOAD);
            self.waiting = 0;
            return;
        }
        let (muzzle, look) = (machine.muzzle(), machine.look());
        if self.shot.wait_on(LOAD) {
            self.waiting = ROCKETS;
            self.pause = 0.0;
        }
        if self.waiting > 0 {
            self.pause -= STEP;
            if over(self.pause) {
                self.pause = PAUSE;
                self.waiting -= 1;
                let id = turn.new_id();
                let aside = [0, 8].map(|bits| (scramble(id, 5) >> bits & 255) as f32 / 127.5 - 1.0);
                let right = look.cross(Vec3::Y).normalize_or(Vec3::X);
                let up = right.cross(look);
                let way = look + (right * aside[0] + up * aside[1]) * APART;
                rockets.push(Rocket {
                    owner,
                    at: muzzle,
                    velocity: way.normalize_or(look) * SPEED,
                    left: LASTS,
                });
                turn.report(owner, Item::Fireworks, Moment::Shot, muzzle);
            }
            return;
        }
        if !machine.held || !free {
            return;
        }
        if self.shot != Shot::Ready {
            if pressed {
                let why = Refusal::Loading;
                turn.events.push(Event::Refused { owner, why });
            }
            return;
        }
        machine.aim(&person);
        if !pressed {
            return;
        }
        let look = machine.look();
        self.shot = Shot::WindingUp { left: FUSE };
        turn.report(owner, Item::Fireworks, Moment::WindUp, muzzle);
        // Rockets fly almost straight, and the last one comes much later than the first.
        let far = muzzle + look * SPEED * LASTS;
        let at = turn.world.ray(muzzle, far);
        self.coming = at.map(|at| {
            let last = PAUSE * (ROCKETS - 1) as f32;
            let seconds = FUSE + at.distance(muzzle) / SPEED + last;
            (turn.new_id(), at, seconds)
        });
    }
}

/// Where the first rocket would go off on something, for tests and the neighbour.
#[allow(dead_code, reason = "for the neighbour")]
pub(crate) fn reaches(world: &impl World, from: Vec3, look: Vec3) -> bool {
    landing_of(world, from, look * SPEED, 0.0).seconds < LASTS
}
