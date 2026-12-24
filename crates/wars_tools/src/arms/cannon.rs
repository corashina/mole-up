use glam::Vec3;

use super::{TURN, turn};
use crate::{
    Aim, Body, Context, Gadget, Input, Item, Load, Model, Moment, Order, Part, Reach, Readiness,
    STEP, Tuning,
    aim::{flat_throw, launch},
    over,
};

/// Speed of a potato in metres per second. It crosses both gardens in half a second.
const SPEED: f32 = 30.0;
/// Seconds between two of the quick shots.
const PAUSE: f32 = 0.35;
/// The barrel turns about a point this high above the lawn, and the potato leaves this far ahead
/// of it, in metres.
const PIVOT: f32 = 1.1;
const MOUTH: f32 = 0.8;
/// How far a shot pushes the barrel back, in metres, and how many seconds that lasts.
const KICK: f32 = 0.25;
const KICK_TIME: f32 = 0.25;

/// Share of the rounds that go for a machine of the other side instead of the house.
const SPITE: f32 = 0.25;
/// It shoots when it points this close to its target, in radians.
const CLOSE: f32 = 0.01;

/// Shoots rotten potatoes by itself, fast and nearly straight. All of one round go to the same
/// place, and they leave a cloud of gas there.
#[derive(Clone, Copy, Debug)]
pub struct Cannon {
    /// Potatoes in one round, and seconds until the next round.
    full: u32,
    fill: f32,
    /// What is left of this round, and where it goes.
    potatoes: u32,
    target: Vec3,
    /// Seconds until the next round, or 0.
    filling: f32,
    /// Seconds since the last shot. Large if there was none for a while.
    since: f32,
    /// How far the barrel points up, in radians.
    pitch: f32,
}

impl Cannon {
    /// Quick shots in one round.
    pub const POTATOES: u32 = 3;
    /// Seconds from the end of a round to the next one.
    pub const FILL: f32 = 24.0;

    pub(crate) fn new(tuning: Tuning) -> Self {
        let full = Self::POTATOES + tuning.amount;
        Self {
            full,
            fill: Self::FILL * tuning.wait,
            potatoes: 0,
            target: Vec3::ZERO,
            filling: 0.0,
            since: 100.0,
            pitch: 0.0,
        }
    }

    /// Where the next round goes.
    fn choose(cx: &mut Context, from: Vec3) -> Option<Vec3> {
        let machines = cx.foe_machines;
        if !cx.dice.is_fixed(cx.owner.other()) && !machines.is_empty() && cx.roll() < SPITE {
            let one = (cx.roll() * machines.len() as f32) as usize;
            return machines.get(one).copied();
        }
        cx.target(from, Reach::Straight)
    }

    /// Turns to the target, and shoots there.
    fn shoot(&mut self, cx: &mut Context) {
        let Some(body) = cx.body.as_deref_mut() else {
            return;
        };
        // Out of reach only if something is wrong, and then the potatoes go straight ahead.
        if let Some(aim) = aim_at(self.target, pivot(body)) {
            let before = (body.yaw, self.pitch);
            turn(body, &mut self.pitch, [aim.yaw, aim.pitch], TURN);
            let moved = (body.yaw - before.0).abs() + (self.pitch - before.1).abs();
            if moved > CLOSE {
                return;
            }
        }
        let body = *body;
        if self.since < PAUSE - STEP / 2.0 {
            return;
        }
        let ahead = launch(body.yaw, self.pitch, 1.0);
        let at = pivot(&body) + ahead * MOUTH;
        cx.orders.push(Order::Launch {
            load: Load::Potato,
            owner: cx.owner,
            at,
            velocity: ahead * SPEED,
        });
        cx.happens(Item::Cannon, Moment::Fires, at);
        self.since = 0.0;
        self.potatoes -= 1;
        if self.potatoes == 0 {
            self.filling = self.fill;
            cx.happens(Item::Cannon, Moment::Works, body.middle());
        }
    }
}

fn pivot(body: &Body) -> Vec3 {
    body.at + Vec3::Y * PIVOT
}

/// How the barrel must point. The flight begins at its mouth, which moves when it turns.
fn aim_at(target: Vec3, pivot: Vec3) -> Option<Aim> {
    let first = flat_throw(pivot, target, SPEED)?;
    let mouth = pivot + launch(first.yaw, first.pitch, MOUTH);
    flat_throw(mouth, target, SPEED)
}

impl Gadget for Cannon {
    fn step(&mut self, _input: &Input, cx: &mut Context) {
        self.since += STEP;
        let Some(body) = cx.body.as_deref().copied() else {
            return;
        };
        if body.broken() || cx.pulled {
            return;
        }
        if self.filling > 0.0 {
            self.filling -= STEP;
            if over(self.filling) {
                self.filling = 0.0;
                cx.happens(Item::Cannon, Moment::Ends, body.middle());
            }
            return;
        }
        if self.potatoes == 0 {
            if body.loads == 0 {
                return;
            }
            let Some(target) = Self::choose(cx, pivot(&body)) else {
                return;
            };
            self.target = target;
            self.potatoes = self.full;
            if let Some(body) = cx.body.as_deref_mut() {
                body.loads -= 1;
            }
        }
        self.shoot(cx);
    }

    fn broke(&mut self) {
        // The potatoes roll away.
        self.potatoes = 0;
        self.filling = self.fill;
    }

    fn readiness(&self) -> Readiness {
        if self.filling > 0.0 {
            Readiness::Waiting(self.filling / self.fill)
        } else {
            Readiness::Ready
        }
    }

    fn show(&self, body: Option<&Body>, out: &mut Vec<Part>) {
        let Some(body) = body else { return };
        let kick = KICK * (1.0 - self.since / KICK_TIME).max(0.0);
        // A broken one lets its nose hang.
        let pitch = if body.broken() { -0.5 } else { self.pitch };
        out.push(Part::new(Model::Cannon, body.at, body.yaw));
        out.push(Part {
            pitch,
            ..Part::new(
                Model::CannonBarrel,
                pivot(body) - launch(body.yaw, pitch, kick),
                body.yaw,
            )
        });
    }
}
