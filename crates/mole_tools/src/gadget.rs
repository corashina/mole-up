//! What a new tool must bring. [`Tools`](crate::Tools) does everything that all of them share:
//! which one is in the hand, holding a machine, what breaks it and how it is repaired.
//!
//! To add a tool:
//! 1. Add an [`Item`] and answer the questions there.
//! 2. Write a [`Gadget`] in the file of its group, and build it in [`build`].
//! 3. If it shows something new, add a [`Model`] and draw it in `mole_app/src/things.rs`.

use std::fmt::Debug;

use glam::Vec3;
use mole_core::Owner;

use crate::{
    Cannon, Event, Item, Laser, Load, Moment, Order, Person, Refusal, Shield, Threat, Tuning, World,
};

/// One tool of one person, for a whole fight.
pub trait Gadget: Debug + Send + Sync {
    /// Lets one step pass. This runs in every step, also when nobody uses the tool or its machine
    /// is broken.
    fn step(&mut self, input: &Input, cx: &mut Context);

    /// Something has landed. Machines are damaged already, so most tools need nothing here.
    fn landed(&mut self, _load: Load, _at: Vec3) {}

    /// The person has taken something else in the hand, let go of the machine, or fallen over.
    fn let_go(&mut self) {}

    /// The machine broke just now.
    fn broke(&mut self) {}

    /// For the tool bar.
    fn readiness(&self) -> Readiness {
        Readiness::Ready
    }

    /// Power of the shot while the fire button is down, from 0 to 1.
    fn power(&self) -> Option<f32> {
        None
    }

    /// What is about to land, on either side.
    fn threats(&self, _out: &mut Vec<Threat>) {}

    /// The box that stops what the other side sends, while there is one.
    fn solid(&self, _body: Option<&Body>) -> Option<Solid> {
        None
    }

    /// Something of the other side hit that box.
    fn bumped(&mut self, _load: Load, _body: Option<&mut Body>) {}

    /// What stands, flies or runs around because of this tool. `body` is its machine.
    fn show(&self, _body: Option<&Body>, _out: &mut Vec<Part>) {}
}

/// Makes the tool for an item. The catapult and the plane are older than this, and [`Tools`]
/// runs them itself.
///
/// [`Tools`]: crate::Tools
pub(crate) fn build(item: Item, owner: Owner, tuning: Tuning) -> Option<Box<dyn Gadget>> {
    match item {
        Item::Catapult | Item::Plane => None,
        Item::Cannon => Some(Box::new(Cannon::new(tuning))),
        Item::Laser => Some(Box::new(Laser::new(owner, tuning))),
        Item::Mattress | Item::Mirror => Some(Box::new(Shield::new(item))),
        #[cfg(test)]
        Item::Crank => Some(Box::new(crate::tools::tests::Crank::default())),
    }
}

/// What the person does with this tool now.
#[derive(Debug)]
pub struct Input<'a> {
    pub person: &'a Person,
    /// The person on the other side.
    pub foe: &'a Person,
    /// It is in the hand, or the person holds on to the machine, and they have a hand free.
    pub used: bool,
    /// The fire button is down, or went down in this step. Both are false unless `used`.
    pub fire: bool,
    pub pressed: bool,
}

/// Where a tool puts what it wants to happen.
pub struct Context<'a> {
    pub owner: Owner,
    pub world: &'a dyn World,
    /// The boxes of both sides before this step, with their numbers.
    pub solids: &'a [(u32, Solid)],
    /// The machine, if the tool is one. Turn it with [`Body::turn`].
    pub body: Option<&'a mut Body>,
    pub tuning: Tuning,
    /// The same in every run of the same fight.
    pub seed: u32,
    pub(crate) next_id: &'a mut u32,
    pub orders: &'a mut Vec<Order>,
    pub events: &'a mut Vec<Event>,
    pub effects: &'a mut Vec<Effect>,
}

/// What a tool does to other tools or to the hands of a person. It happens at the end of the step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// Damages every machine whose middle is within `reach` of a place.
    Harm { at: Vec3, reach: f32, harm: u32 },
    /// Takes the planks out of a person's hands. They must fetch new ones from the pile.
    TakePlanks { owner: Owner },
    /// Keeps the hands of a person busy, so that they cannot throw, aim, hold on or repair.
    Tie { owner: Owner, seconds: f32 },
    /// Takes one hit off every machine whose middle is within `reach` of a line.
    Singe { from: Vec3, to: Vec3, reach: f32 },
    /// Takes one hit off this thing of a person.
    Wear { owner: Owner, item: Item },
}

impl Context<'_> {
    /// A number for a [`Threat`] or another thing that lasts.
    pub fn new_id(&mut self) -> u32 {
        *self.next_id += 1;
        *self.next_id
    }

    /// The place on the other side that this person looks at, for whatever is called there.
    #[must_use]
    pub fn mark(&self, person: &Person) -> Option<Vec3> {
        crate::tools::mark(self.owner, person, self.world)
    }

    /// Takes the price of the call out of the purse, or says that it is too much.
    pub fn pay(&mut self, item: Item, person: &Person) -> bool {
        let (owner, coins) = (self.owner, self.tuning.price(item));
        if person.coins < coins {
            self.refuse(Refusal::TooFewCoins);
            return false;
        }
        self.orders.push(Order::Pay { owner, coins });
        true
    }

    /// Something for sound and dust.
    pub fn happens(&mut self, item: Item, moment: Moment, at: Vec3) {
        let owner = self.owner;
        self.events.push(Event::Used {
            owner,
            item,
            moment,
            at,
        });
    }

    /// Tells the player why nothing happens.
    pub fn refuse(&mut self, why: Refusal) {
        let owner = self.owner;
        self.events.push(Event::Refused { owner, why });
    }

    /// A number that looks random. The same `n` gives the same number in every run.
    #[must_use]
    pub fn chance(&self, n: u32) -> u32 {
        crate::scramble(self.seed, n)
    }
}

/// A machine that stands in a garden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub item: Item,
    pub owner: Owner,
    /// Where it stands on the lawn.
    pub at: Vec3,
    pub yaw: f32,
    pub health: u32,
    /// It is somewhere else for now, so nobody can hold or hit it.
    pub away: bool,
}

impl Body {
    pub(crate) fn new(item: Item, owner: Owner, at: Vec3, tuning: Tuning) -> Self {
        Self {
            item,
            owner,
            at,
            yaw: crate::ahead(owner),
            health: item.health() + tuning.health,
            away: false,
        }
    }

    /// The middle, where hits and hands reach it.
    #[must_use]
    pub fn middle(&self) -> Vec3 {
        self.at + Vec3::Y * 0.8
    }

    #[must_use]
    pub fn broken(&self) -> bool {
        self.health == 0
    }

    /// Turns it to `yaw`, but not farther than `most` radians from straight over the fence.
    pub fn turn(&mut self, yaw: f32, most: f32) {
        self.yaw = crate::turned(self.owner, yaw, most);
    }

    /// The place on the lawn for whoever holds it: behind it and to its right.
    #[must_use]
    pub fn stand(&self) -> Vec3 {
        crate::behind(self.at, self.yaw)
    }
}

/// An upright box in a garden that stops what the other side sends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub item: Item,
    pub owner: Owner,
    /// The middle of the box.
    pub at: Vec3,
    /// Half the width, height and thickness.
    pub half: Vec3,
    pub yaw: f32,
}

/// What a tool is doing, for the tool bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Readiness {
    Ready,
    /// It loads or cools. Share of the wait that is left, from 1 to 0.
    Waiting(f32),
    /// Something was sent and arrives in this many seconds.
    OnItsWay(f32),
    /// Its machine must be repaired. [`Tools`](crate::Tools) says this by itself.
    Broken,
}

/// One stiff thing to draw. A machine with moving parts shows several.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub model: Model,
    pub at: Vec3,
    /// A turn to the right, then with the front up, then onto its right side.
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    /// Makes it longer upwards. 1 is the usual size.
    pub stretch: f32,
}

impl Part {
    /// A thing that stands level.
    #[must_use]
    pub fn new(model: Model, at: Vec3, yaw: f32) -> Self {
        Self {
            model,
            at,
            yaw,
            pitch: 0.0,
            roll: 0.0,
            stretch: 1.0,
        }
    }
}

/// Everything that tools show, for `mole_app/src/things.rs`. Add yours to the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    /// The pile that repairs start from.
    Planks,
    /// The carriage. The barrel turns about its own origin.
    Cannon,
    CannonBarrel,
    /// The stand. The head turns about its own origin.
    Laser,
    LaserHead,
    /// Light that burns, and the thin line before it. One metre upwards from the origin.
    Beam,
    BeamLine,
    /// Shields stand on their origin.
    Mattress,
    MattressTorn,
    Mirror,
    MirrorBroken,
}
