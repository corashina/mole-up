//! Tools for the hand and the garden: gnomes, bowling ball, frying pan, giant slingshot, fireworks,
//! lawnmower, hose and leaf blower. Each has its own file.

mod blower;
mod fireworks;
mod hose;
mod mower;
mod pan;
mod slingshot;
mod throw;

use glam::Vec3;
use wars_core::Owner;

use crate::{Gadget, Input, Item, Person, STEP, Threat, over};

pub(crate) use hose::SPEED as WATER_SPEED;
pub(crate) use pan::{FILL as PAN_FILL, RANGE as PAN_RANGE};
pub(crate) use slingshot::SPEED as SLINGSHOT_SPEED;
pub(crate) use slingshot::{FILL as SLINGSHOT_FILL, MUZZLE as SLINGSHOT_MUZZLE};
pub(crate) use throw::{BALL, GNOMES, PAINT};

/// Makes the tool for one of the items here.
pub(crate) fn build(item: Item, owner: Owner) -> Option<Box<dyn Gadget>> {
    Some(match item {
        Item::Gnomes => Box::new(throw::Thrower::new(&throw::GNOMES)),
        Item::BowlingBall => Box::new(throw::Thrower::new(&throw::BALL)),
        Item::PaintBalloon => Box::new(throw::Thrower::new(&throw::PAINT)),
        Item::FryingPan => Box::new(pan::Pan::default()),
        Item::Slingshot => Box::new(slingshot::Slingshot::new(owner)),
        Item::Fireworks => Box::new(fireworks::Fireworks::default()),
        Item::Lawnmower => Box::new(mower::Mower::default()),
        Item::Hose => Box::new(hose::Hose::default()),
        Item::LeafBlower => Box::new(blower::Blower::default()),
        _ => return None,
    })
}

/// How the fire button fills the power of a throw.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pull(Option<f32>);

impl Pull {
    /// Returns the seconds for which the button was down, when it comes up. `ready` says whether
    /// it may start to fill.
    pub fn release(&mut self, input: &Input, ready: bool) -> Option<f32> {
        if !input.used {
            self.0 = None;
        }
        if !input.fire {
            return self.0.take();
        }
        if ready || self.0.is_some() {
            self.0 = Some(self.0.unwrap_or(0.0) + STEP);
        }
        None
    }

    /// From 0 to 1.
    pub fn power(&self, full: f32) -> Option<f32> {
        self.0.map(|filled| (filled / full).min(1.0))
    }
}

/// A wait until something can be used again.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Wait {
    left: f32,
    whole: f32,
}

impl Wait {
    pub fn begin(&mut self, seconds: f32) {
        (self.left, self.whole) = (seconds, seconds);
    }

    /// Returns whether it ended in this step.
    pub fn pass(&mut self) -> bool {
        let before = self.over();
        self.left = (self.left - STEP).max(0.0);
        !before && self.over()
    }

    pub fn over(&self) -> bool {
        over(self.left)
    }

    /// From 1 to 0.
    pub fn share(&self) -> f32 {
        self.left / self.whole.max(STEP)
    }
}

/// Something that empties while the button is down and fills again after it: water or a battery.
#[derive(Clone, Copy, Debug)]
struct Tank {
    /// From 0 to 1.
    left: f32,
    on: bool,
}

impl Default for Tank {
    fn default() -> Self {
        Self {
            left: 1.0,
            on: false,
        }
    }
}

impl Tank {
    /// Once empty, it must fill up to this share before it works again.
    const AGAIN: f32 = 0.3;

    /// `lasts` and `fills` are seconds. Returns whether it goes on or off in this step.
    fn run(&mut self, wanted: bool, lasts: f32, fills: f32) -> Option<bool> {
        let was = self.on;
        let least = if was { 0.0 } else { Self::AGAIN };
        self.on = wanted && self.left > least;
        let change = if self.on { -1.0 / lasts } else { 1.0 / fills };
        self.left = (self.left + change * STEP).clamp(0.0, 1.0);
        (was != self.on).then_some(self.on)
    }
}

/// Whether something at `at` with this reach touches a person who stands.
fn touches(person: &Person, at: Vec3, reach: f32) -> bool {
    // From the knees to the eyes.
    let (low, high) = (person.eye.y - 1.2, person.eye.y);
    let nearest = person.eye.with_y(at.y.clamp(low, high));
    !person.down && nearest.distance(at) < reach
}

/// The same danger in the next step.
fn pass(threat: &mut Option<Threat>) {
    if let Some(danger) = threat {
        danger.left -= STEP;
        if over(danger.left) {
            *threat = None;
        }
    }
}
