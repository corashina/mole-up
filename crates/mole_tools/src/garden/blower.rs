//! The leaf blower. Its wind sends light things back over the fence: rocks, gnomes, frying pans and
//! rockets. Pots, stones and pianos are too heavy.

use glam::Vec3;
use mole_core::Owner;

use super::{Rocket, Tank, Turn};
use crate::{Event, Item, Moment, Order, Refusal, Tool, World};

/// How far the wind reaches, in metres.
pub const REACH: f32 = 7.0;
/// Half its width as a cosine, and the distance within which it catches everything.
const WIDE: f32 = 0.85;
const CLOSE: f32 = 1.2;
/// The battery lasts for this long, and is full again after this time, in seconds.
const LASTS: f32 = 5.0;
const FILLS: f32 = 9.0;

/// Whether something at `at` is in the wind that blows from `from` along `look`.
pub(crate) fn catches(from: Vec3, look: Vec3, at: Vec3) -> bool {
    let way = at - from;
    let far = way.length();
    far < REACH && (far < CLOSE || way.dot(look) > far * WIDE)
}

pub(crate) fn step<W: World>(
    tank: &mut Tank,
    owner: Owner,
    turn: &mut Turn<'_, W>,
    rockets: &mut [Rocket],
) {
    let person = *turn.person(owner);
    let wants = turn.holds(owner, Tool::LeafBlower) && person.intent.fire;
    if let Some(on) = tank.run(wants, LASTS, FILLS) {
        let moment = if on { Moment::On } else { Moment::Off };
        turn.report(owner, Item::LeafBlower, moment, person.eye);
        if !on && wants {
            let why = Refusal::Empty;
            turn.events.push(Event::Refused { owner, why });
        }
    }
    if !tank.on {
        return;
    }
    let look = person.intent.look();
    turn.orders.push(Order::Blow {
        owner,
        at: person.eye,
        direction: look,
        reach: REACH,
    });
    for rocket in rockets.iter_mut().filter(|r| r.owner != owner) {
        if catches(person.eye, look, rocket.at) {
            rocket.owner = owner;
            rocket.velocity = look * rocket.velocity.length();
        }
    }
}
