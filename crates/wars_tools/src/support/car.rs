//! The remote-controlled car. Its owner stands still and drives it below the fence, where it takes
//! what lies ready for the machines of the other side.

use std::f32::consts::{PI, TAU};

use glam::Vec3;
use wars_core::Owner;

use crate::{
    Body, Context, Effect, Fate, Gadget, Input, Item, Load, Model, Moment, Mover, Moving, Part,
    Readiness, Refusal, STEP, Sent, Supply, Threat,
    arms::first_met,
    garden::Wait,
    intent::direction,
    mover::{Toss, is_free},
    over,
};

/// It starts this far in front of its owner, in metres.
const AHEAD: f32 = 1.2;
/// Metres per second forwards and backwards, and metres per second squared.
const FASTEST: f32 = 5.0;
const BACKWARDS: f32 = 2.5;
const GAINS: f32 = 9.0;
/// Fastest turn in radians per second, from this speed on.
const TURNS: f32 = 2.6;
const TURNS_FROM: f32 = 2.0;
/// Half its length and its height above the lawn, in metres.
const HALF: f32 = 0.45;
const HIGH: f32 = 0.2;
/// It stays in the two front gardens: this far from the middle, and from the fence, in metres.
const EDGE: [f32; 2] = [10.0, 7.7];
/// It takes along what is this close, in metres. The pile of planks is larger.
const TAKES: f32 = 0.75;
const TAKES_PLANKS: f32 = 1.2;
const MOST: usize = 3;
/// It is home this far behind the fence, in metres.
const HOME: f32 = 0.9;
/// Seconds until it is ready again after it came home, and after it was lost.
const REST: f32 = 30.0;
const LOST: f32 = 45.0;
/// What lands closer than this turns it over, and so does a mower, in metres.
const HIT: f32 = 0.9;
const MOWN: f32 = 0.9;
/// It lies on its roof for this long, in seconds.
const LIES: f32 = 2.5;

/// What the car can bring home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goods {
    Supply(Supply),
    /// The whole pile.
    Planks,
}

#[derive(Clone, Debug)]
struct Out {
    id: u32,
    at: Vec3,
    yaw: f32,
    speed: f32,
    cargo: Vec<Goods>,
    driven: bool,
}

/// Nobody can drive it any more.
#[derive(Clone, Copy, Debug)]
struct Wreck {
    at: Vec3,
    yaw: f32,
    left: f32,
    toss: Option<Toss>,
}

#[derive(Debug)]
pub(crate) struct RemoteCar {
    owner: Owner,
    out: Option<Out>,
    wreck: Option<Wreck>,
    wait: Wait,
    /// What stopped it since the last step.
    fate: Option<Fate>,
    /// Its owner has picked it up since the last step.
    taken: bool,
    /// Where the remote control is held, and the way the person looks.
    held: Option<(Vec3, f32)>,
}

impl Out {
    fn drive(&mut self, [forward, right]: [f32; 2], cx: &Context) {
        let wanted = forward.clamp(-1.0, 1.0) * if forward > 0.0 { FASTEST } else { BACKWARDS };
        self.speed += (wanted - self.speed).clamp(-GAINS * STEP, GAINS * STEP);
        let grip = (self.speed / TURNS_FROM).clamp(-1.0, 1.0);
        self.yaw += right.clamp(-1.0, 1.0) * TURNS * grip * STEP;
        self.yaw = (self.yaw + PI).rem_euclid(TAU) - PI;
        let step = direction(self.yaw, 0.0) * self.speed * STEP;
        let from = self.at + Vec3::Y * HIGH;
        let nose = from + step + step.normalize_or_zero() * HALF;
        let solids: Vec<_> = cx.solids.iter().map(|(_, solid)| *solid).collect();
        let next = self.at + step;
        let inside = |at: Vec3| at.x.abs() < EDGE[0] && at.z.abs() < EDGE[1];
        // It may always come back from the edge.
        let leaves = !inside(next) && next.length() > self.at.length();
        if leaves || cx.world.ray(from, nose).is_some() || first_met(&solids, from, nose).is_some()
        {
            self.speed = 0.0;
        } else {
            self.at = next;
        }
    }

    /// Takes along what it touches on the other side.
    fn take(&mut self, cx: &mut Context) {
        let from = cx.owner.other();
        if self.cargo.len() >= MOST || Owner::of_side(self.at.z) != from {
            return;
        }
        let near = |one: &&(Goods, Vec3)| {
            let reach = match one.0 {
                Goods::Supply(_) => TAKES,
                Goods::Planks => TAKES_PLANKS,
            };
            one.1.with_y(0.0).distance(self.at) < reach
        };
        let Some(&(goods, at)) = cx.goods.iter().find(near) else {
            return;
        };
        self.cargo.push(goods);
        cx.effects.push(Effect::Grab { from, goods, at });
        cx.happens(Item::RemoteCar, Moment::Works, at);
    }

    /// Everything falls off where it is. `home` says whether its owner has use for all of it.
    fn unload(&mut self, home: bool, cx: &mut Context) {
        for (n, goods) in self.cargo.drain(..).enumerate() {
            let at = self.at + direction(self.yaw + n as f32 * 2.1, 0.0) * 0.6;
            cx.effects.push(Effect::Bring {
                to: cx.owner,
                goods,
                at,
                home,
            });
        }
    }
}

impl RemoteCar {
    pub fn new(owner: Owner) -> Self {
        Self {
            owner,
            out: None,
            wreck: None,
            wait: Wait::default(),
            fate: None,
            taken: false,
            held: None,
        }
    }

    fn start(&mut self, input: &Input, cx: &mut Context) {
        let yaw = input.person.intent.yaw;
        let at = input.person.feet().with_y(0.0) + direction(yaw, 0.0) * AHEAD;
        if !self.wait.over() {
            return cx.refuse(Refusal::Loading);
        }
        let at = at.with_z(cx.owner.sign() * (at.z * cx.owner.sign()).max(HOME));
        if !is_free(cx.world, cx.owner, at) {
            return cx.refuse(Refusal::NoRoom);
        }
        self.out = Some(Out {
            id: cx.new_id(),
            at,
            yaw,
            speed: 0.0,
            cargo: Vec::new(),
            driven: true,
        });
        cx.happens(Item::RemoteCar, Moment::Fires, at);
    }

    /// Returns whether a mower of the other side runs over it.
    fn is_mown(&self, cx: &Context) -> bool {
        self.out.as_ref().is_some_and(|out| {
            let mut mowers = cx
                .movers
                .iter()
                .filter(|one| one.what == Moving::Thing(Load::Mower));
            mowers.any(|one| one.at.with_y(0.0).distance(out.at) < MOWN)
        })
    }
}

impl Gadget for RemoteCar {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.wait.pass();
        if let Some(wreck) = &mut self.wreck {
            let lands = wreck.toss.as_mut().is_none_or(Toss::pass);
            if lands {
                wreck.left -= STEP;
            }
            if over(wreck.left) {
                self.wreck = None;
            }
        }
        let person = input.person;
        self.held = input.used.then(|| {
            let look = direction(person.intent.yaw, 0.0);
            (
                person.feet() + look * 0.45 + Vec3::Y * 1.1,
                person.intent.yaw,
            )
        });
        if std::mem::take(&mut self.taken)
            && let Some(mut out) = self.out.take()
        {
            out.unload(true, cx);
        }
        let fate = self.fate.take();
        let fate = fate.or_else(|| self.is_mown(cx).then_some(Fate::Down));
        if let Some(fate) = fate
            && let Some(mut out) = self.out.take()
        {
            out.unload(false, cx);
            let toss = match fate {
                Fate::Thrown { to } => Some(Toss::new(out.at, to)),
                Fate::Down | Fate::Caught => None,
            };
            self.wreck = Some(Wreck {
                at: out.at,
                yaw: out.yaw,
                left: LIES,
                toss,
            });
            self.wait.begin(LOST * cx.tuning.wait);
            return cx.happens(Item::RemoteCar, Moment::Stopped, out.at);
        }
        let Some(out) = &mut self.out else {
            if input.pressed {
                self.start(input, cx);
            }
            return;
        };
        if input.pressed {
            out.driven = !out.driven;
            cx.happens(Item::RemoteCar, Moment::Warns, out.at);
        }
        out.driven &= input.used;
        let steer = if out.driven {
            person.intent.steer
        } else {
            [0.0; 2]
        };
        out.drive(steer, cx);
        out.take(cx);
        let home = out.at.z * cx.owner.sign() > HOME;
        if home && !out.cargo.is_empty() {
            let at = out.at;
            out.unload(true, cx);
            self.out = None;
            self.wait.begin(REST * cx.tuning.wait);
            cx.happens(Item::RemoteCar, Moment::Ends, at);
        }
    }

    fn landed(&mut self, load: Load, at: Vec3) {
        if let Some(out) = &self.out
            && load.harm() > 0
            && at.distance(out.at) < load.reach().max(HIT)
        {
            self.fate = Some(Fate::Down);
        }
    }

    fn let_go(&mut self) {
        if let Some(out) = &mut self.out {
            out.driven = false;
        }
    }

    fn drives(&self) -> bool {
        self.out.as_ref().is_some_and(|out| out.driven)
    }

    fn lies(&self) -> Option<Vec3> {
        let out = self.out.as_ref().filter(|out| !out.driven)?;
        Some(out.at + Vec3::Y * HIGH)
    }

    fn out(&self) -> Option<Sent> {
        self.out.as_ref().map(|out| Sent {
            at: out.at,
            yaw: out.yaw,
            cargo: out.cargo.len(),
        })
    }

    /// The other side sees it, and can throw a rock at it.
    fn threats(&self, out: &mut Vec<Threat>) {
        let car = self.out.as_ref();
        let car = car.filter(|car| Owner::of_side(car.at.z) != self.owner);
        out.extend(car.map(|car| Threat {
            id: car.id,
            item: Item::RemoteCar,
            at: car.at,
            radius: 0.0,
            left: 0.0,
        }));
    }

    fn use_key(&mut self) {
        self.taken = true;
    }

    fn movers(&self, out: &mut Vec<Mover>) {
        let car = self.out.as_ref().filter(|_| self.fate.is_none());
        out.extend(car.map(|car| Mover {
            id: car.id,
            what: Moving::Car,
            owner: self.owner,
            at: car.at + Vec3::Y * HIGH,
            velocity: direction(car.yaw, 0.0) * car.speed,
            runs: true,
        }));
    }

    fn meet(&mut self, id: u32, fate: Fate) -> bool {
        let there = self.out.as_ref().is_some_and(|out| out.id == id);
        if there {
            self.fate = Some(fate);
        }
        there
    }

    fn readiness(&self) -> Readiness {
        if self.wait.over() {
            Readiness::Ready
        } else {
            Readiness::Waiting(self.wait.share())
        }
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        if let Some((at, yaw)) = self.held {
            out.push(Part::new(Model::RemoteControl, at, yaw));
        }
        if let Some(wreck) = self.wreck {
            let mut part = Part {
                roll: PI,
                ..Part::new(Model::ToyCar, wreck.at + Vec3::Y * 0.4, wreck.yaw)
            };
            if let Some(toss) = wreck.toss {
                (part.at, part.pitch, part.roll) = (toss.at(), -toss.turn(), 0.0);
            }
            out.push(part);
        }
        let Some(car) = &self.out else { return };
        // It leans to the back when it gains speed, and shakes a little.
        let shakes = libm::sinf(car.at.x * 23.0 + car.at.z * 31.0) * 0.03;
        out.push(Part {
            roll: shakes * car.speed / FASTEST,
            ..Part::new(Model::ToyCar, car.at, car.yaw)
        });
        for (n, goods) in car.cargo.iter().enumerate() {
            let at = car.at + Vec3::Y * (0.42 + n as f32 * 0.2) - direction(car.yaw, 0.0) * 0.16;
            let model = match goods {
                Goods::Supply(Supply::Stones) => Model::LyingStone,
                Goods::Supply(Supply::Potatoes) => Model::Potato,
                Goods::Supply(Supply::Rockets) => Model::Rocket,
                Goods::Planks => Model::Plank,
            };
            out.push(Part::new(model, at, car.yaw));
        }
    }
}
