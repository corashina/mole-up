//! The garden hose. Its water makes a wall soft for a time, so the next hit breaks more of it.

use glam::Vec3;
use mole_core::Owner;

use super::{Tank, Turn};
use crate::{Item, Moment, Order, Refusal, STEP, Tool, World, aim::landing_of};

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

/// The water in the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jet {
    pub from: Vec3,
    pub velocity: Vec3,
    /// Where it lands, and after how many seconds in the air.
    pub at: Vec3,
    pub seconds: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Hose {
    tank: Tank,
    jet: Option<Jet>,
    /// Seconds until the next look.
    next: f32,
    pressed: bool,
}

impl Hose {
    pub fn jet(&self) -> Option<&Jet> {
        self.jet.as_ref()
    }

    pub fn empty(&self) -> f32 {
        1.0 - self.tank.left
    }

    pub fn step<W: World>(&mut self, owner: Owner, turn: &mut Turn<'_, W>) {
        let person = *turn.person(owner);
        let wants = turn.holds(owner, Tool::Hose) && person.intent.fire;
        let pressed = wants && !std::mem::replace(&mut self.pressed, wants);
        let changed = self.tank.run(wants, LASTS, FILLS);
        if let Some(on) = changed {
            let moment = if on { Moment::On } else { Moment::Off };
            turn.report(owner, Item::Hose, moment, person.eye);
        } else if pressed && !self.tank.on {
            let why = Refusal::Empty;
            turn.events.push(crate::Event::Refused { owner, why });
        }
        if !self.tank.on {
            self.jet = None;
            self.next = 0.0;
            return;
        }
        let look = person.intent.look();
        let from = person.eye - Vec3::Y * 0.35 + look * 0.5;
        let velocity = look * SPEED;
        self.next -= STEP;
        if self.next <= 0.0 {
            self.next = EVERY;
            let landing = landing_of(turn.world, from, velocity, 0.0);
            self.jet = Some(Jet {
                from,
                velocity,
                at: landing.at,
                seconds: landing.seconds,
            });
            turn.orders.push(Order::Soak {
                owner,
                at: landing.at,
                radius: RADIUS,
                seconds: DRIES,
            });
        } else if let Some(jet) = &mut self.jet {
            (jet.from, jet.velocity) = (from, velocity);
        }
    }
}
