//! The garden hose. Somebody has filled it with pickle juice, which eats holes into walls and makes
//! them soft for a time, so that the next hit breaks more.

use glam::Vec3;
use wars_core::GRAVITY;

use super::Tank;
use crate::{
    Body, CloudKind, Context, Effect, Gadget, Input, Item, Model, Moment, Order, Part, Readiness,
    Refusal, STEP, aim::landing_of,
};

/// Metres per second. Aimed a little up, the water reaches a wall 14 m away.
pub(crate) const SPEED: f32 = 13.0;
/// The tank lasts for this long, and fills up again in this time, in seconds.
const LASTS: f32 = 6.0;
const FILLS: f32 = 45.0;
/// Seconds between two looks at where the water lands.
const EVERY: f32 = 0.2;
/// A wall gets wet this far around the water, in metres, and dries after this many seconds.
const RADIUS: f32 = 1.1;
const DRIES: f32 = 12.0;
/// The jet is shown in parts, each this many seconds in the air long.
const APART: f32 = 0.16;
/// The nozzle in the hand is this far to the right and above the start of the jet, in metres, and
/// the water is where the rules have it after this many seconds.
const NOZZLE: (f32, f32) = (0.17, 0.2);
const JOINS: f32 = 0.4;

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
            cx.effects.push(Effect::Leave {
                kind: CloudKind::Acid,
                at: landing.at,
            });
            cx.effects.push(Effect::Wash {
                owner: cx.owner,
                at: landing.at,
                reach: RADIUS,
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
        let right = jet.velocity.cross(Vec3::Y).normalize_or_zero();
        let nozzle = right * NOZZLE.0 + Vec3::Y * NOZZLE.1;
        let place = |t: f32| {
            let way = jet.velocity * t - Vec3::Y * GRAVITY * t * t / 2.0;
            jet.from + way + nozzle * (1.0 - t / JOINS).max(0.0)
        };
        // The first part begins at the nozzle, and the others run along the jet.
        let moved = jet.age % APART;
        let mut from = 0.0;
        while from < jet.seconds {
            let to = if from < moved { moved } else { from + APART };
            let to = to.min(jet.seconds);
            if to - from > 0.01 {
                out.push(Part::between(Model::Jet, place(from), place(to)));
            }
            from = to;
        }
    }
}
