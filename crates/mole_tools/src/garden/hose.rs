//! The garden hose. Its water makes a wall soft for a time, so the next hit breaks more of it.

use glam::Vec3;
use mole_core::GRAVITY;

use super::Tank;
use crate::{
    Body, Context, Effect, Gadget, Input, Item, Model, Moment, Order, Part, Readiness, Refusal,
    STEP, aim::landing_of,
};

/// Metres per second. Aimed a little up, the water reaches a wall 14 m away.
pub(crate) const SPEED: f32 = 13.0;
/// The tank lasts for this long, and fills up again in this time, in seconds.
const LASTS: f32 = 6.0;
const FILLS: f32 = 12.0;
/// Seconds between two looks at where the water lands.
const EVERY: f32 = 0.2;
/// A wall gets wet this far around the water, in metres, and dries after this many seconds.
const RADIUS: f32 = 1.1;
const DRIES: f32 = 12.0;
/// Drops that show the water, and seconds in the air between two of them.
const DROPS: u32 = 14;
const APART: f32 = 0.08;

/// The water in the air.
#[derive(Clone, Copy, Debug, Default)]
struct Jet {
    from: Vec3,
    velocity: Vec3,
    /// Where it lands, and after how many seconds in the air.
    end: Vec3,
    seconds: f32,
    age: f32,
}

#[derive(Debug, Default)]
pub(super) struct Hose {
    tank: Tank,
    jet: Option<Jet>,
    /// Seconds until the next look.
    next: f32,
}

impl Gadget for Hose {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        let eye = input.person.eye;
        if let Some(on) = self.tank.run(input.fire, LASTS, FILLS * cx.tuning.wait) {
            let moment = if on { Moment::Fires } else { Moment::Ends };
            cx.happens(Item::Hose, moment, eye);
        } else if input.pressed && !self.tank.on {
            cx.refuse(Refusal::Loading);
        }
        if !self.tank.on {
            self.jet = None;
            self.next = 0.0;
            return;
        }
        let look = input.person.intent.look();
        let from = eye - Vec3::Y * 0.35 + look * 0.5;
        let velocity = look * SPEED;
        let mut jet = Jet {
            from,
            velocity,
            age: self.jet.map_or(0.0, |jet| jet.age) + STEP,
            ..self.jet.unwrap_or_default()
        };
        self.next -= STEP;
        if self.next <= 0.0 {
            self.next = EVERY;
            let landing = landing_of(cx.world, from, velocity, 0.0);
            (jet.end, jet.seconds) = (landing.at, landing.seconds);
            cx.orders.push(Order::Soak {
                at: landing.at,
                radius: RADIUS,
                seconds: DRIES,
            });
            cx.effects.push(Effect::Splash {
                at: landing.at,
                reach: RADIUS,
            });
        }
        self.jet = Some(jet);
    }

    fn readiness(&self) -> Readiness {
        if self.tank.left < 1.0 {
            Readiness::Waiting(1.0 - self.tank.left)
        } else {
            Readiness::Ready
        }
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        let Some(jet) = &self.jet else { return };
        out.push(Part::new(Model::Splash, jet.end, 0.0));
        for i in 0..DROPS {
            let t = i as f32 * APART + jet.age % APART;
            if t > jet.seconds {
                return;
            }
            let at = jet.from + jet.velocity * t - Vec3::Y * GRAVITY * t * t / 2.0;
            let way = jet.velocity - Vec3::Y * GRAVITY * t;
            let mut drop = Part::new(Model::Water, at, libm::atan2f(way.x, -way.z));
            drop.pitch = libm::atan2f(way.y, libm::hypotf(way.x, way.z));
            out.push(drop);
        }
    }
}
