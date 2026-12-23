//! The boomerang frying pan. It flies straight out, turns around at the end of its way or at the
//! first thing it hits, and comes back. A click at the right moment catches it. Otherwise it knocks
//! over whoever threw it, and they have to fetch it.

use glam::Vec3;
use mole_core::Owner;

use super::{Button, Turn};
use crate::{Item, Load, Moment, Order, STEP, Tool, World, aim::first_touch, over};

/// Seconds to full power.
pub(crate) const FILL: f32 = 0.8;
/// How far it flies before it turns around by itself, after a tap and at full power, in metres.
const RANGE: [f32; 2] = [6.0, 21.0];
/// Metres per second on the way out and on the way back.
const OUT: f32 = 17.0;
const BACK: f32 = 13.0;
/// How thick it is for walls, and how close it must come to a person, in metres.
const HALF: f32 = 0.16;
const TOUCH: f32 = 0.5;
/// It turns towards its owner this fast on the way back, in radians per second.
const STEER: f32 = 3.0;
/// A click counts as a catch when the pan is this close, in metres. That is a quarter of a second.
const CATCH: f32 = 3.6;
/// Seconds until it can be thrown again after a catch, and after it was lost.
const CAUGHT: f32 = 0.4;
const LOST: f32 = 5.0;
/// It gives up after this many seconds.
const LONGEST: f32 = 6.0;

/// The pan in the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub at: Vec3,
    pub velocity: Vec3,
    /// Metres until it turns around, or `None` on the way back.
    pub out: Option<f32>,
    /// Seconds since it left the hand, for its spin.
    pub age: f32,
    /// Its owner clicked in time.
    caught: bool,
    /// It has already hit somebody on this way.
    bumped: bool,
}

impl Flight {
    /// Whether a click catches it now.
    pub(crate) fn arrives(&self, eye: Vec3) -> bool {
        self.out.is_none() && self.at.distance(eye) < CATCH
    }

    fn turn_back(&mut self, eye: Vec3) {
        self.out = None;
        self.bumped = false;
        self.velocity = (eye - self.at).normalize_or(-self.velocity) * BACK;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pan {
    flight: Option<Flight>,
    /// Seconds until it is in the hand again.
    rest: f32,
    wait: f32,
}

impl Pan {
    pub fn flight(&self) -> Option<&Flight> {
        self.flight.as_ref()
    }

    pub fn wait(&self) -> f32 {
        if self.flight.is_some() {
            1.0
        } else {
            self.rest / self.wait.max(STEP)
        }
    }

    fn land(&mut self, wait: f32) {
        self.flight = None;
        (self.rest, self.wait) = (wait, wait);
    }

    pub fn step<W: World>(&mut self, button: &mut Button, owner: Owner, turn: &mut Turn<'_, W>) {
        self.rest = (self.rest - STEP).max(0.0);
        let holds = turn.holds(owner, Tool::FryingPan);
        let person = *turn.person(owner);
        if self.flight.is_some() {
            let click = holds && person.intent.fire && !button.down;
            self.fly(click, owner, turn);
            return;
        }
        if !holds {
            return;
        }
        let ready = over(self.rest) && (button.filled.is_some() || !button.down);
        let Some(filled) = button.release(person.intent.fire, ready) else {
            return;
        };
        let [near, far] = RANGE;
        let look = person.intent.look();
        let at = person.eye + look * 0.5;
        self.flight = Some(Flight {
            at,
            velocity: look * OUT,
            out: Some(near + (far - near) * (filled / FILL).min(1.0)),
            age: 0.0,
            caught: false,
            bumped: false,
        });
        turn.report(owner, Item::FryingPan, Moment::Shot, at);
    }

    /// The wind of the other side, from `from` along `look`, sends it home.
    pub fn blow(&mut self, from: Vec3, look: Vec3) {
        let Some(flight) = &mut self.flight else {
            return;
        };
        if flight.out.is_some() && super::blower::catches(from, look, flight.at) {
            flight.velocity = look * OUT;
            flight.out = Some(0.0);
        }
    }

    fn fly<W: World>(&mut self, click: bool, owner: Owner, turn: &mut Turn<'_, W>) {
        let Some(mut flight) = self.flight else {
            return;
        };
        let person = *turn.person(owner);
        // It comes back to the chest.
        let home = person.eye - Vec3::Y * 0.3;
        flight.age += STEP;
        flight.caught |= click && flight.arrives(person.eye);
        if let Some(left) = &mut flight.out {
            *left -= OUT * STEP;
            if *left <= 0.0 {
                flight.turn_back(home);
            }
        } else {
            let wanted = (home - flight.at).normalize_or_zero();
            let ahead = flight.velocity.normalize_or(wanted);
            let steered = ahead.lerp(wanted, (STEER * STEP * 2.0).min(1.0));
            flight.velocity = steered.normalize_or(wanted) * BACK;
        }

        let other = owner.other();
        if !flight.bumped && turn.touches(other, flight.at, TOUCH) {
            flight.bumped = true;
            turn.orders.push(Order::Knock { owner: other });
            turn.report(owner, Item::FryingPan, Moment::Hit, flight.at);
            if flight.out.is_some() {
                flight.turn_back(home);
            }
        }

        let way = flight.velocity * STEP;
        if let Some(share) = first_touch(turn.world, flight.at, way, HALF) {
            let at = flight.at + way * share;
            turn.orders.push(Order::Strike {
                load: Load::FryingPan,
                owner,
                at,
                velocity: flight.velocity,
            });
            if flight.out.is_none() {
                // Something is in the way home.
                turn.report(owner, Item::FryingPan, Moment::Lost, at);
                return self.land(LOST);
            }
            flight.turn_back(home);
        } else {
            flight.at += way;
        }

        if flight.out.is_none() && flight.at.distance(home) < BACK * STEP + 0.3 {
            if flight.caught {
                turn.report(owner, Item::FryingPan, Moment::Caught, flight.at);
                return self.land(CAUGHT);
            }
            turn.orders.push(Order::Knock { owner });
            turn.report(owner, Item::FryingPan, Moment::Lost, flight.at);
            return self.land(LOST);
        }
        if flight.age > LONGEST {
            return self.land(LOST);
        }
        self.flight = Some(flight);
    }
}
