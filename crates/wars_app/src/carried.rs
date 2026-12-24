//! Things from the houses in the picture: which ones glow because you can take them, and where they
//! are while somebody carries them or they wait in a catapult. It knows nothing about the browser.

use wars_core::{Owner, Parcel};
use wars_render::{Catapult, Place, in_pot};
use wars_sim::{Rotation, Sim, Vector};
use wars_tools::{Cargo, Catapult as Machine, CatapultState, Item, Part, Use};

use crate::Fight;

/// Things this close to your eyes glow a little, and fully so from the second distance on, in metres.
const NEAR: [f32; 2] = [5.0, 3.5];
/// How bright they are, and the one that you would take.
const HINT: f32 = 0.3;
const CHOSEN: f32 = 0.8;
/// Seconds since the last shot of a catapult that has not shot yet, or not for a while.
const LONG_AGO: f32 = 100.0;

/// Changes the `places` of the furniture of both houses. `yaw` is where you look in this picture, and
/// `blend` how far the next step is.
pub fn show(fight: &Fight, yaw: f32, blend: f32, places: &mut [Place]) {
    let (sim, tools, you) = (fight.sim(), fight.tools(), Owner::You);
    let eye = sim.person().eye_between(blend);
    if let Some(haul) = tools.hauls(you) {
        // A machine is no furniture, see [`Overhead`].
        if let Cargo::Thing(thing) = haul.cargo {
            put(sim, thing, haul.seen_from(eye, yaw), yaw, places);
        }
    } else if sim.down(you) <= 0.0 && fight.winner().is_none() {
        let chosen = match tools.offer(you) {
            Some(Use::Take(thing)) => Some(usize::from(thing.object)),
            _ => None,
        };
        for (object, place) in places.iter_mut().enumerate() {
            let at = Vector::from(place.position);
            if chosen == Some(object) {
                place.crack = -CHOSEN;
            } else if at.z > 0.0 && at.distance(eye) < NEAR[0] && sim.furniture_usable(object) {
                let share = (NEAR[0] - at.distance(eye)) / (NEAR[0] - NEAR[1]);
                // In steps, so that not every picture sends them to the graphics card again.
                place.crack = -HINT * (share.min(1.0) * 8.0).round() / 8.0;
            }
        }
    }
    for owner in Owner::BOTH {
        let machine = tools.catapult(owner);
        let first = tools.waiting(owner, Item::Catapult).first();
        if let Some(thing) = first.filter(|_| machine.is_filled()) {
            let at = in_pot(&catapult(machine), Cargo::Thing(thing).flat());
            put(sim, thing, at.to_array().into(), machine.yaw, places);
        }
    }
}

/// How the machine over your head moves between two steps: with your eyes and your view. Without this
/// it would stutter.
#[derive(Clone, Copy, Debug)]
pub struct Overhead {
    item: Item,
    from: Vector,
    to: Vector,
    turn: f32,
}

impl Overhead {
    /// `None` if you carry no machine. `yaw` is where you look in this picture.
    #[must_use]
    pub fn new(fight: &Fight, yaw: f32, blend: f32) -> Option<Self> {
        let (tools, person) = (fight.tools(), fight.sim().person());
        Some(Self {
            item: tools.moves(Owner::You)?,
            from: person.eye(),
            to: person.eye_between(blend),
            turn: yaw - tools.hauls(Owner::You)?.yaw,
        })
    }

    fn place(&self, at: &mut Vector, yaw: &mut f32) {
        *at = self.to + Rotation::from_rotation_y(-self.turn) * (*at - self.from);
        *yaw += self.turn;
    }

    /// Moves your catapult, if that is the machine.
    pub fn catapult(&self, machine: &mut Catapult) {
        if self.item == Item::Catapult {
            let mut at = machine.position.into();
            self.place(&mut at, &mut machine.yaw);
            machine.position = at.to_array();
        }
    }

    /// Moves everything that is over your head.
    pub fn parts(&self, parts: &mut [Part]) {
        let over = |at: Vector| at.y > self.from.y && at.distance(self.from) < 2.5;
        for part in parts.iter_mut().filter(|part| over(part.at)) {
            self.place(&mut part.at, &mut part.yaw);
        }
    }
}

/// Moves a thing to where somebody holds it who has turned to `yaw`.
fn put(sim: &Sim, thing: Parcel, at: Vector, yaw: f32, places: &mut [Place]) {
    let object = usize::from(thing.object);
    if let (Some(known), Some(place)) = (sim.furniture().nth(object), places.get_mut(object)) {
        place.position = at.to_array();
        place.rotation = (Rotation::from_rotation_y(-yaw) * known.in_arms()).to_array();
    }
}

/// A catapult for the renderer.
#[must_use]
pub fn catapult(machine: &Machine) -> Catapult {
    Catapult {
        position: machine.at.to_array(),
        yaw: machine.yaw,
        power: machine.power,
        since: match machine.state {
            CatapultState::WindingUp { left } => -left,
            CatapultState::Loading { left } => machine.load - left,
            CatapultState::Ready | CatapultState::Broken => LONG_AGO,
        },
        loaded: machine.things.first().is_none()
            && (machine.loads > 0 || matches!(machine.state, CatapultState::WindingUp { .. })),
        broken: machine.state == CatapultState::Broken,
    }
}
