//! The boomerang frying pan. It flies straight out, turns around at the end of its way or at the
//! first thing it hits, and comes back. What it hits rings like a bell, and glass breaks. A click at the right moment catches it. Otherwise it knocks
//! over whoever threw it, and they must wait longer for the next throw.

use glam::Vec3;
use wars_core::Owner;

use super::{Pull, Wait, touches};
use crate::{
    Body, Context, Fate, Gadget, Input, Item, Load, Model, Moment, Mover, Moving, Order, Part,
    Readiness, STEP, aim::first_touch,
};

/// Seconds to full power.
pub(crate) const FILL: f32 = 0.8;
/// How far it flies before it turns around by itself, after a tap and at full power, in metres.
pub(crate) const RANGE: [f32; 2] = [6.0, 21.0];
/// Metres per second on the way out and on the way back.
const OUT: f32 = 17.0;
const BACK: f32 = 13.0;
/// How thick it is for walls, and how close it must come to a person, in metres.
const HALF: f32 = 0.16;
const TOUCH: f32 = 0.5;
/// Share of the way to the right direction that it turns in each step on the way back.
const STEER: f32 = 0.1;
/// A click counts as a catch when the pan is this close, in metres. That is under half a second.
const CATCH: f32 = 5.2;
/// Seconds until it can be thrown again after a catch, and after it was lost.
const CAUGHT: f32 = 14.0;
const LOST: f32 = 24.0;
/// It gives up after this many seconds.
const LONGEST: f32 = 6.0;
/// Radians per second.
const SPIN: f32 = 14.0;

/// The pan in the air.
#[derive(Clone, Copy, Debug)]
struct Flight {
    id: u32,
    at: Vec3,
    velocity: Vec3,
    /// Metres until it turns around, or `None` on the way back.
    out: Option<f32>,
    age: f32,
    /// Its owner clicked in time.
    caught: bool,
    /// It has already hit somebody on this way.
    bumped: bool,
}

impl Flight {
    fn turn_back(&mut self, home: Vec3) {
        self.out = None;
        self.bumped = false;
        self.velocity = (home - self.at).normalize_or(-self.velocity) * BACK;
    }
}

#[derive(Debug, Default)]
pub(super) struct Pan {
    flight: Option<Flight>,
    pull: Pull,
    wait: Wait,
    /// The button must come up before it can fill the power again, so that a catch is no throw.
    clicked: bool,
    /// Whose it is.
    owner: Option<Owner>,
}

impl Pan {
    fn throw(&mut self, input: &Input, cx: &mut Context) {
        self.clicked &= input.fire;
        let ready = self.wait.over() && !self.clicked;
        let Some(filled) = self.pull.release(input, ready) else {
            return;
        };
        let [near, far] = RANGE;
        let look = input.person.intent.look();
        let at = input.person.eye + look * 0.5;
        self.flight = Some(Flight {
            id: cx.new_id(),
            at,
            velocity: look * OUT,
            out: Some(near + (far - near) * (filled / FILL).min(1.0)),
            age: 0.0,
            caught: false,
            bumped: false,
        });
        cx.happens(Item::FryingPan, Moment::Fires, at);
    }

    /// It is not in the air any more.
    fn land(&mut self, caught: bool, at: Vec3, cx: &mut Context) {
        self.flight = None;
        let (moment, seconds) = if caught {
            (Moment::Stopped, CAUGHT * cx.tuning.wait)
        } else {
            (Moment::Ends, LOST * cx.tuning.wait)
        };
        self.wait.begin(seconds);
        cx.happens(Item::FryingPan, moment, at);
    }

    fn fly(&mut self, mut flight: Flight, input: &Input, cx: &mut Context) {
        let (owner, eye) = (cx.owner, input.person.eye);
        // It comes back to the chest.
        let home = eye - Vec3::Y * 0.3;
        flight.age += STEP;
        if input.pressed {
            self.clicked = true;
            flight.caught |= flight.out.is_none() && flight.at.distance(eye) < CATCH;
        }
        if let Some(left) = &mut flight.out {
            *left -= OUT * STEP;
            if *left <= 0.0 {
                flight.turn_back(home);
            }
        } else {
            let wanted = (home - flight.at).normalize_or_zero();
            let ahead = flight.velocity.normalize_or(wanted);
            flight.velocity = ahead.lerp(wanted, STEER).normalize_or(wanted) * BACK;
        }

        if !flight.bumped && touches(input.foe, flight.at, TOUCH) {
            let foe = owner.other();
            cx.orders.push(knocks(foe, flight.velocity));
            cx.happens(Item::FryingPan, Moment::Works, flight.at);
            if flight.out.is_some() {
                flight.turn_back(home);
            }
            flight.bumped = true;
        }

        let way = flight.velocity * STEP;
        // On the way back it slips past the edges of what it has just hit.
        let half = if flight.out.is_some() { HALF } else { 0.0 };
        let what = (flight.id, Load::FryingPan);
        if flight.out.is_some()
            && cx
                .runs_into(owner.other(), what, [flight.at, flight.at + way])
                .is_some()
        {
            flight.turn_back(home);
            self.flight = Some(flight);
            return;
        }
        if let Some(share) = first_touch(cx.world, flight.at, way, half) {
            flight.at += way * share;
            cx.orders.push(Order::Strike {
                load: Load::FryingPan,
                owner,
                at: flight.at,
                velocity: flight.velocity,
            });
            if flight.out.is_none() {
                // Something is in the way home.
                return self.land(false, flight.at, cx);
            }
            flight.at -= flight.velocity.normalize_or_zero() * HALF;
            flight.turn_back(home);
        } else {
            flight.at += way;
        }

        if flight.out.is_none() && flight.at.distance(home) < BACK * STEP + 0.3 {
            if !flight.caught {
                cx.orders.push(knocks(owner, flight.velocity));
            }
            return self.land(flight.caught, flight.at, cx);
        }
        if flight.age > LONGEST {
            return self.land(false, flight.at, cx);
        }
        self.flight = Some(flight);
    }
}

/// The pan hits somebody on the head.
fn knocks(who: Owner, velocity: Vec3) -> Order {
    let flat = Vec3::new(velocity.x, 0.0, velocity.z).normalize_or_zero();
    Order::KnockOver {
        who: who.into(),
        push: flat * 2.4 + Vec3::Y * 1.6,
    }
}

impl Gadget for Pan {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.wait.pass();
        self.owner = Some(cx.owner);
        match self.flight {
            Some(flight) => self.fly(flight, input, cx),
            None => self.throw(input, cx),
        }
    }

    /// On its way out only its owner can catch it later.
    fn movers(&self, out: &mut Vec<Mover>) {
        let flight = self.flight.filter(|flight| flight.out.is_some());
        out.extend(flight.zip(self.owner).map(|(flight, owner)| Mover {
            id: flight.id,
            what: Moving::Thing(Load::FryingPan),
            owner,
            at: flight.at,
            velocity: flight.velocity,
            runs: false,
        }));
    }

    fn meet(&mut self, id: u32, _fate: Fate) -> bool {
        let met = self.flight.take_if(|flight| flight.id == id).is_some();
        if met {
            self.wait.begin(LOST);
        }
        met
    }

    /// The wind of the other side sends it home early.
    fn blown(&mut self, in_wind: &dyn Fn(Vec3) -> bool, look: Vec3) {
        let caught = |f: &&mut Flight| f.out.is_some() && in_wind(f.at);
        if let Some(flight) = self.flight.as_mut().filter(caught) {
            flight.velocity = look * OUT;
            flight.out = Some(0.0);
        }
    }

    fn readiness(&self) -> Readiness {
        match self.flight {
            // Click when this is over.
            Some(flight) if flight.out.is_none() => Readiness::OnItsWay(0.0),
            Some(_) => Readiness::Waiting(1.0),
            None if self.wait.over() => Readiness::Ready,
            None => Readiness::Waiting(self.wait.share()),
        }
    }

    fn power(&self) -> Option<f32> {
        self.pull.power(FILL)
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        if let Some(flight) = &self.flight {
            out.push(Part::new(Model::FryingPan, flight.at, flight.age * SPIN));
        }
    }
}
