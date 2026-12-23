//! The giant slingshot. It shoots flower pots, or whatever heavy thing its owner has picked up in
//! the garden, such as the piano that the other side has just dropped there.

use glam::Vec3;
use mole_core::Owner;

use super::{Button, Turn, threat};
use crate::{
    Item, Load, Moment, Order, Refusal, STEP, Shot, Threat, World,
    aim::{Landing, landing_of},
    machine::Build,
    over,
};

pub(crate) const BUILD: Build = Build {
    health: 4,
    muzzle: 1.5,
    turn: 1.2,
    pitch: [-0.1, 1.0],
};
/// Speed without and with full power, in metres per second. Heavy things fly at a share of it.
pub(crate) const SPEED: [f32; 2] = [8.0, 19.0];
const HEAVY: f32 = 0.8;
/// Seconds to full power, of creaking rubber before the shot, and until the next one.
pub(crate) const FILL: f32 = 1.2;
const WIND_UP: f32 = 1.2;
const LOAD: f32 = 7.0;
/// Half the size of what it shoots, for working out where it lands, in metres.
const HALF: f32 = 0.2;
/// How far a person reaches for things on the lawn, from the eye, in metres.
pub(crate) const PICK_UP: f32 = 2.6;
/// Things lie there for this long, and at most this many on both sides together.
const LIES: f32 = 45.0;
const MOST: usize = 6;

/// A heavy thing in a garden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Litter {
    pub load: Load,
    pub at: Vec3,
    /// Seconds until it is gone.
    pub left: f32,
}

impl Litter {
    pub(crate) fn stays(&mut self) -> bool {
        self.left -= STEP;
        !over(self.left)
    }
}

/// Keeps what has landed on a lawn, if it fits into the slingshot. The same thing often lands a few
/// times while it bounces.
pub(crate) fn remember(litter: &mut Vec<Litter>, load: Load, at: Vec3) {
    let fits = matches!(load, Load::Stone | Load::Piano | Load::Bathtub);
    if !fits || at.y > 0.6 {
        return;
    }
    let one = Litter {
        load,
        at: at.with_y(0.0),
        left: LIES,
    };
    let bounced = litter.iter_mut().find(|old| {
        old.load == load && LIES - old.left < 2.5 && old.at.distance(one.at) < 6.0
    });
    if let Some(old) = bounced {
        old.at = one.at;
        return;
    }
    if litter.len() == MOST {
        litter.remove(0);
    }
    litter.push(one);
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Slingshot {
    pub shot: Shot,
    /// How far the band is pulled, from 0 to 1.
    pub power: f32,
    pub carried: Option<Load>,
    coming: Option<(u32, Landing)>,
}

impl Slingshot {
    pub fn wait(&self) -> f32 {
        match self.shot {
            Shot::Ready => 0.0,
            Shot::WindingUp { .. } => 1.0,
            Shot::Loading { share, .. } => share,
        }
    }

    pub fn threat(&self) -> Option<Threat> {
        let (id, landing) = self.coming?;
        let reach = Load::FlowerPot.reach();
        Some(threat(id, Item::Slingshot, landing.at, reach, landing.seconds))
    }

    fn load(&self) -> Load {
        self.carried.unwrap_or(Load::FlowerPot)
    }

    fn speed(&self) -> f32 {
        let [slow, fast] = SPEED;
        let share = if self.carried.is_some() { HEAVY } else { 1.0 };
        (slow + (fast - slow) * self.power) * share
    }

    pub fn step<W: World>(&mut self, button: &mut Button, owner: Owner, turn: &mut Turn<'_, W>) {
        if let Some((_, landing)) = &mut self.coming {
            landing.seconds -= STEP;
            if over(landing.seconds) {
                self.coming = None;
            }
        }
        let person = *turn.person(owner);
        let free = turn.free[owner.index()];
        let Some(machine) = turn.machines.get_mut(owner, Item::Slingshot) else {
            return;
        };
        if machine.is_broken() {
            if matches!(self.shot, Shot::WindingUp { .. }) {
                self.coming = None;
            }
            self.shot = Shot::load(LOAD);
            self.power = 0.0;
            return;
        }
        let (muzzle, middle) = (machine.muzzle(), machine.middle());
        if self.shot.wait_on(LOAD) {
            let velocity = machine.look() * self.speed();
            let load = self.load();
            turn.orders.push(Order::Launch {
                load,
                owner,
                at: muzzle,
                velocity,
            });
            turn.report(owner, Item::Slingshot, Moment::Shot, muzzle);
            let landing = landing_of(turn.world, muzzle, velocity, HALF);
            self.coming = self.coming.map(|(id, _)| (id, landing));
            self.carried = None;
            self.power = 0.0;
            return;
        }
        let held = machine.held && free;
        if self.shot != Shot::Ready {
            if held && person.intent.fire && !button.down {
                turn.events.push(crate::Event::Refused {
                    owner,
                    why: Refusal::Loading,
                });
            }
            return;
        }
        if !held {
            self.power = 0.0;
            return;
        }
        machine.aim(&person);
        let look = machine.look();
        let may = button.filled.is_some() || !button.down;
        let filled = button.release(person.intent.fire, may);
        if let Some(filling) = button.filled {
            self.power = (filling / FILL).min(1.0);
        }
        if filled.is_some() {
            self.shot = Shot::WindingUp { left: WIND_UP };
            let velocity = look * self.speed();
            let mut landing = landing_of(turn.world, muzzle, velocity, HALF);
            landing.seconds += WIND_UP;
            self.coming = Some((turn.new_id(), landing));
            turn.report(owner, Item::Slingshot, Moment::WindUp, middle);
        }
    }
}
