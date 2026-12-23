use glam::Vec3;

use super::{TURN, at_look, others, turn};
use crate::{
    Aim, Body, Context, Gadget, Input, Item, Load, Model, Moment, Order, Part, Readiness, Refusal,
    STEP, Tuning,
    aim::{flat_throw, launch},
    over,
};

/// Speed of a potato in metres per second. It crosses both gardens in half a second.
const SPEED: f32 = 30.0;
/// Seconds between two of the quick shots, while the button stays down.
const PAUSE: f32 = 0.35;
/// The barrel turns about a point this high above the lawn, and the potato leaves this far ahead
/// of it, in metres.
const PIVOT: f32 = 1.1;
const MOUTH: f32 = 0.8;
/// How far a shot pushes the barrel back, in metres, and how many seconds that lasts.
const KICK: f32 = 0.25;
const KICK_TIME: f32 = 0.25;

/// Shoots potatoes, fast and nearly straight. They go where its owner looks.
#[derive(Clone, Copy, Debug)]
pub struct Cannon {
    /// Potatoes in a full cannon, and seconds to fill it.
    full: u32,
    fill: f32,
    potatoes: u32,
    /// Seconds until it is full again, or 0.
    filling: f32,
    /// Seconds since the last shot. Large if there was none for a while.
    since: f32,
    /// How far the barrel points up, in radians.
    pitch: f32,
}

impl Cannon {
    /// Quick shots with one filling.
    pub const POTATOES: u32 = 3;
    /// Seconds to fill it.
    pub const FILL: f32 = 10.0;

    pub(crate) fn new(tuning: Tuning) -> Self {
        let full = Self::POTATOES + tuning.amount;
        Self {
            full,
            fill: Self::FILL * tuning.wait,
            potatoes: full,
            filling: 0.0,
            since: 100.0,
            pitch: 0.0,
        }
    }

    /// How long the button must stay down to shoot all potatoes, in seconds.
    pub(crate) fn burst() -> f32 {
        PAUSE * (Self::POTATOES - 1) as f32 + 2.0 * STEP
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
    fn step(&mut self, input: &Input, cx: &mut Context) {
        let Some(body) = cx.body.as_deref_mut().filter(|body| !body.broken()) else {
            return;
        };
        self.since += STEP;
        if input.used {
            let others = others(body.owner, cx.solids);
            let target = at_look(input.person, &others, cx.world);
            if let Some(aim) = aim_at(target, pivot(body)) {
                turn(body, &mut self.pitch, [aim.yaw, aim.pitch], TURN);
            }
        }
        let body = *body;
        if self.potatoes == 0 {
            self.filling -= STEP;
            if over(self.filling) {
                self.filling = 0.0;
                self.potatoes = self.full;
                cx.happens(Item::Cannon, Moment::Ends, body.middle());
            } else if input.pressed {
                cx.refuse(Refusal::Loading);
            }
            return;
        }
        if !input.fire || self.since < PAUSE - STEP / 2.0 {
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

    fn broke(&mut self) {
        // The potatoes roll away.
        self.potatoes = 0;
        self.filling = self.fill;
    }

    fn readiness(&self) -> Readiness {
        if self.potatoes > 0 {
            Readiness::Ready
        } else {
            Readiness::Waiting(self.filling / self.fill)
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
