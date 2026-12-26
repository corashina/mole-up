//! The firework box. It lights itself as long as there are rockets in it. One match sends up six,
//! one after the other. They make many small bangs, and they are the only thing that reaches a
//! plane. When a plane comes into sight, they go there at once.

use glam::Vec3;
use wars_core::{BurstKind, Owner};

use super::{Wait, pass, touches};
use crate::{
    Body, Context, Effect, Fate, Gadget, Input, Item, Load, Model, Moment, Mover, Moving, Order,
    Part, Reach, Readiness, STEP, Threat, intent::direction, over,
};

pub(crate) const MUZZLE: f32 = 0.9;
/// How far it turns to each side, and its lowest and highest aim, in radians.
const TURN: f32 = 1.2;
const PITCH: [f32; 2] = [0.0, 1.4];
/// Seconds of burning fuse, which warn the other side, and until the box is full again.
const FUSE: f32 = 1.5;
const LOAD: f32 = 85.0;
const ROCKETS: u32 = 6;
/// Seconds between two rockets.
const PAUSE: f32 = 0.3;
/// Metres per second, and seconds until a rocket goes off by itself.
pub(crate) const SPEED: f32 = 20.0;
pub(crate) const LASTS: f32 = 1.9;
/// How far the rockets fly apart, in radians.
const APART: f32 = 0.09;
/// How close a rocket must come to a person to go off, in metres.
const TOUCH: f32 = 0.4;
/// Radius of the place where they come down, for the warning, in metres.
const WIDE: f32 = 2.2;
/// A rocket turns towards a plane that is this close and not farther to the side than this cosine.
const SEES: f32 = 45.0;
const AHEAD: f32 = 0.5;
const STEER: f32 = 0.15;
/// Close enough to scare a pilot, in metres. Rockets that are lit when the plane comes into sight
/// must be in time.
const SCARES: f32 = 6.0;

#[derive(Clone, Copy, Debug)]
struct Rocket {
    id: u32,
    at: Vec3,
    velocity: Vec3,
    /// Seconds until it goes off by itself.
    left: f32,
    /// The other side has blown it back, so it fights against its owner.
    turned: bool,
}

impl Rocket {
    /// Flies for one step. Returns false when it has gone off.
    fn fly(&mut self, input: &Input, cx: &mut Context) -> bool {
        self.left -= STEP;
        let plane = cx.foe_plane.filter(|_| !self.turned);
        if let Some(plane) = plane {
            let way = plane - self.at;
            let ahead = self.velocity.normalize_or(Vec3::Y);
            let wanted = way.normalize_or(ahead);
            if way.length() < SCARES {
                cx.effects.push(Effect::ScarePlane {
                    owner: cx.owner.other(),
                });
                cx.orders.push(Order::Burst {
                    kind: BurstKind::Stars,
                    owner: cx.owner,
                    at: self.at,
                });
                cx.happens(Item::Fireworks, Moment::Stopped, self.at);
                return false;
            }
            if way.length() < SEES && ahead.dot(wanted) > AHEAD {
                self.velocity = ahead.lerp(wanted, STEER).normalize_or(ahead) * SPEED;
            }
        }
        let (owner, target, person) = if self.turned {
            (cx.owner.other(), cx.owner, input.person)
        } else {
            (cx.owner, cx.owner.other(), input.foe)
        };
        let end = self.at + self.velocity * STEP;
        let wall = cx.world.ray(self.at, end);
        let near = touches(person, self.at, TOUCH);
        let cardboard = cx.runs_into(target, (self.id, Load::Rocket), [self.at, end]);
        if let Some(at) = wall {
            cx.orders.push(Order::Strike {
                load: Load::Rocket,
                owner,
                at,
                velocity: self.velocity,
            });
        }
        if near {
            let flat = Vec3::new(self.velocity.x, 0.0, self.velocity.z);
            cx.orders.push(Order::KnockOver {
                who: target.into(),
                push: flat.normalize_or_zero() * 3.4 + Vec3::Y * 4.0,
            });
        }
        self.at = wall.or(cardboard).unwrap_or(end);
        let goes_off = wall.is_some() || cardboard.is_some() || near || over(self.left);
        if goes_off {
            // At a wall the simulation lets it go off.
            if wall.is_none() {
                cx.orders.push(Order::Burst {
                    kind: BurstKind::Stars,
                    owner,
                    at: self.at,
                });
            }
            cx.happens(Item::Fireworks, Moment::Works, self.at);
        }
        !goes_off
    }
}

#[derive(Debug, Default)]
pub(super) struct Fireworks {
    pitch: f32,
    /// It follows a plane, and not a place on the house.
    follows: bool,
    /// Seconds until the first rocket leaves.
    fuse: Option<f32>,
    /// Rockets that still wait for their turn.
    waiting: u32,
    pause: Wait,
    wait: Wait,
    rockets: Vec<Rocket>,
    /// Whose they are.
    owner: Option<Owner>,
    danger: Option<Threat>,
}

impl Fireworks {
    fn shoot(&mut self, from: Vec3, yaw: f32, cx: &mut Context) {
        self.waiting -= 1;
        self.pause.begin(PAUSE);
        let n = cx.new_id();
        let aside = [0, 8].map(|bits| ((cx.chance(n) >> bits) & 255) as f32 / 127.5 - 1.0);
        let look = direction(yaw + aside[0] * APART, self.pitch + aside[1] * APART);
        self.rockets.push(Rocket {
            id: n,
            at: from,
            velocity: look * SPEED,
            left: LASTS,
            turned: false,
        });
        cx.happens(Item::Fireworks, Moment::Fires, from);
        if self.waiting == 0 {
            self.wait.begin(LOAD * cx.tuning.wait);
        }
    }

    /// Turns the box to a place. Returns its new turn.
    fn point(&mut self, from: Vec3, target: Vec3, cx: &mut Context) -> f32 {
        let way = target - from;
        let [low, high] = PITCH;
        self.pitch = libm::atan2f(way.y, libm::hypotf(way.x, way.z)).clamp(low, high);
        let Some(body) = cx.body.as_deref_mut() else {
            return 0.0;
        };
        body.turn(libm::atan2f(way.x, -way.z), TURN);
        body.yaw
    }

    fn light(&mut self, from: Vec3, yaw: f32, rockets: u32, cx: &mut Context) {
        self.fuse = Some(FUSE);
        cx.happens(Item::Fireworks, Moment::Warns, from);
        let far = from + direction(yaw, self.pitch) * SPEED * LASTS;
        let Some(at) = cx.world.ray(from, far) else {
            return;
        };
        // The last rocket comes much later than the first.
        let last = PAUSE * (rockets - 1) as f32;
        if self.follows {
            return;
        }
        self.danger = Some(Threat {
            id: cx.new_id(),
            item: Item::Fireworks,
            at,
            radius: WIDE,
            left: FUSE + at.distance(from) / SPEED + last,
        });
    }
}

impl Gadget for Fireworks {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        pass(&mut self.danger);
        self.wait.pass();
        self.pause.pass();
        self.owner = Some(cx.owner);
        self.rockets.retain_mut(|rocket| rocket.fly(input, cx));
        let Some(body) = cx.body.as_deref().copied() else {
            return;
        };
        if body.broken() || cx.pulled {
            return;
        }
        let rockets = ROCKETS + cx.tuning.amount;
        let from = body.at + Vec3::Y * MUZZLE;
        if let Some(left) = &mut self.fuse {
            *left -= STEP;
            if over(*left) {
                self.fuse = None;
                self.waiting = rockets;
            }
        } else if self.waiting == 0 && body.loads > 0 {
            // Nobody waits for the next box when a plane comes.
            let target = match cx.foe_plane {
                Some(plane) => Some(plane),
                None if self.wait.over() => cx.target(from, Reach::Straight),
                None => None,
            };
            self.follows = cx.foe_plane.is_some();
            if let Some(target) = target {
                let yaw = self.point(from, target, cx);
                if let Some(body) = cx.body.as_deref_mut() {
                    body.loads -= 1;
                }
                self.light(from, yaw, rockets, cx);
            }
        }
        if self.follows
            && let Some(plane) = cx.foe_plane
        {
            self.point(from, plane, cx);
        }
        if self.waiting > 0 && self.pause.over() {
            let yaw = cx.body.as_deref().map_or(body.yaw, |body| body.yaw);
            self.shoot(from, yaw, cx);
        }
    }

    fn broke(&mut self) {
        if self.fuse.take().is_some() {
            self.danger = None;
        }
        self.waiting = 0;
    }

    fn movers(&self, out: &mut Vec<Mover>) {
        let Some(owner) = self.owner else { return };
        out.extend(self.rockets.iter().map(|rocket| Mover {
            id: rocket.id,
            what: Moving::Thing(Load::Rocket),
            owner: if rocket.turned { owner.other() } else { owner },
            at: rocket.at,
            velocity: rocket.velocity,
            runs: false,
        }));
    }

    fn meet(&mut self, id: u32, _fate: Fate) -> bool {
        let before = self.rockets.len();
        self.rockets.retain(|rocket| rocket.id != id);
        self.rockets.len() < before
    }

    fn blown(&mut self, in_wind: &dyn Fn(Vec3) -> bool, look: Vec3) {
        for rocket in self.rockets.iter_mut().filter(|rocket| in_wind(rocket.at)) {
            rocket.turned = true;
            rocket.velocity = look * SPEED;
        }
    }

    fn readiness(&self) -> Readiness {
        if self.fuse.is_some() || self.waiting > 0 {
            Readiness::Waiting(1.0)
        } else if self.wait.over() {
            Readiness::Ready
        } else {
            Readiness::Waiting(self.wait.share())
        }
    }

    fn threats(&self, out: &mut Vec<Threat>) {
        out.extend(self.danger);
    }

    fn show(&self, body: Option<&Body>, out: &mut Vec<Part>) {
        if let Some(body) = body {
            let mut tubes = Part::new(Model::FireworkBox, body.at, body.yaw);
            tubes.roll = if body.broken() { 1.2 } else { 0.0 };
            out.push(tubes);
        }
        for rocket in &self.rockets {
            let way = rocket.velocity;
            let mut part = Part::new(Model::Rocket, rocket.at, libm::atan2f(way.x, -way.z));
            part.pitch = libm::atan2f(way.y, libm::hypotf(way.x, way.z));
            out.push(part);
        }
    }
}
