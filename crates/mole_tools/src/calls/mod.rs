//! Who else comes when you phone: a water truck, a crane with a wrecking ball, and a pizza courier.
//!
//! Truck and crane drive up outside the side fence of the attacked garden, in plain sight. Whoever
//! is attacked can throw things at them until the driver has had enough and leaves.

mod crane;
mod pizza;
mod truck;
mod vehicle;

use glam::Vec3;
use mole_core::Owner;

pub use crane::Crane;
pub use pizza::{Courier, Pizza};
pub use truck::WaterTruck;
pub use vehicle::{STREET, Stage, Vehicle};

use crate::{Load, Order, Person, Solid, Threat, tools::World};

/// Someone to phone for. The plane is in [`crate::Plane`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Call {
    WaterTruck,
    Crane,
    Pizza,
}

impl Call {
    pub const ALL: [Self; 3] = [Self::WaterTruck, Self::Crane, Self::Pizza];

    /// Coins for one call.
    #[must_use]
    pub fn price(self) -> u32 {
        match self {
            Self::WaterTruck => 160,
            Self::Crane => 160,
            Self::Pizza => 40,
        }
    }

    /// Whether the caller has to look at a place on the other side. The courier knows the way.
    #[must_use]
    pub fn needs_mark(self) -> bool {
        self != Self::Pizza
    }
}

/// What happened with a call. The place comes with it in [`CallEvent`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    Called,
    /// The attacked side can hear it from now on.
    Heard,
    /// The truck or crane has stopped, or the courier rings.
    Arrived,
    /// Water starts to flow, or the ball starts to swing. Comes again for each swing.
    Starts,
    /// The ball hit a wall.
    Struck,
    /// Something hit the vehicle.
    Hit,
    /// The driver has had enough and leaves early.
    ChasedAway,
    /// The work is done and it leaves. For the courier: somebody opened.
    Done,
    /// Nobody opened, so the caller gets the coins.
    NobodyOpened,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CallEvent {
    /// Who phoned.
    pub owner: Owner,
    pub call: Call,
    pub moment: Moment,
    pub at: Vec3,
}

/// What a call needs to know in a step, and where it leaves what it does.
pub(super) struct Turn<'a, W> {
    pub people: &'a [Person; 2],
    pub world: &'a W,
    pub orders: &'a mut Vec<Order>,
    pub events: &'a mut Vec<CallEvent>,
}

/// Everybody who was phoned for and is on the way, by [`Owner::index`] of the caller.
#[derive(Debug, Default)]
pub struct Calls {
    trucks: [Option<WaterTruck>; 2],
    cranes: [Option<Crane>; 2],
    pizzas: [Option<Pizza>; 2],
    events: Vec<CallEvent>,
}

/// Numbers of the solid boxes: the first one of the trucks, and then of the cranes.
const TRUCKS: u32 = 300;
const CRANES: u32 = 310;

impl Calls {
    /// Moves everybody on by one step.
    pub(crate) fn step(
        &mut self,
        people: &[Person; 2],
        world: &impl World,
        orders: &mut Vec<Order>,
    ) {
        self.events.clear();
        let mut turn = Turn {
            people,
            world,
            orders,
            events: &mut self.events,
        };
        for owner in Owner::BOTH {
            let i = owner.index();
            keep(&mut self.trucks[i], |truck| truck.step(&mut turn));
            keep(&mut self.cranes[i], |crane| crane.step(&mut turn));
            keep(&mut self.pizzas[i], |pizza| pizza.step(&mut turn));
        }
    }

    /// Starts a call that is paid for. `mark` is the place on the other side that the caller looks
    /// at; the courier does without. `door` is where the other person opens.
    pub(crate) fn start(
        &mut self,
        call: Call,
        caller: (Owner, Vec3),
        mark: Vec3,
        door: Vec3,
        id: u32,
        world: &impl World,
    ) {
        let (owner, eye) = caller;
        let i = owner.index();
        let at = match call {
            Call::WaterTruck => {
                let truck = self.trucks[i].insert(WaterTruck::new(owner, id, mark, world));
                truck.at
            }
            Call::Crane => {
                self.cranes[i] = Some(Crane::new(owner, id, eye, mark));
                mark
            }
            Call::Pizza => {
                self.pizzas[i] = Some(Pizza::new(owner, door));
                door
            }
        };
        self.events.push(CallEvent {
            owner,
            call,
            moment: Moment::Called,
            at,
        });
    }

    /// Whether this one is still on the way, at work, or leaving. Until then the line is busy.
    #[must_use]
    pub fn is_out(&self, owner: Owner, call: Call) -> bool {
        let i = owner.index();
        match call {
            Call::WaterTruck => self.trucks[i].is_some(),
            Call::Crane => self.cranes[i].is_some(),
            Call::Pizza => self.pizzas[i].is_some(),
        }
    }

    /// Seconds until it does what it was called for, while it is on its way.
    #[must_use]
    pub fn arrives_in(&self, owner: Owner, call: Call) -> Option<f32> {
        let i = owner.index();
        let left = match call {
            Call::WaterTruck => self.trucks[i].as_ref().map(WaterTruck::pours_in),
            Call::Crane => self.cranes[i].as_ref().map(Crane::strikes_in),
            Call::Pizza => self.pizzas[i].as_ref().map(Pizza::rings_in),
        };
        left.filter(|left| *left > 0.0)
    }

    #[must_use]
    pub fn truck(&self, owner: Owner) -> Option<&WaterTruck> {
        self.trucks[owner.index()].as_ref()
    }

    #[must_use]
    pub fn crane(&self, owner: Owner) -> Option<&Crane> {
        self.cranes[owner.index()].as_ref()
    }

    /// The courier that `owner` sent to the other side.
    #[must_use]
    pub fn pizza(&self, owner: Owner) -> Option<&Pizza> {
        self.pizzas[owner.index()].as_ref()
    }

    /// The courier who rings at this person's door now.
    #[must_use]
    pub fn visitor(&self, person: Owner) -> Option<&Pizza> {
        self.pizza(person.other()).filter(|pizza| pizza.rings())
    }

    /// What happened in the last step, and in calls of [`Calls::bumped`] since.
    #[must_use]
    pub fn events(&self) -> &[CallEvent] {
        &self.events
    }

    /// The vehicles, which things that fly bounce off.
    pub fn solids(&self) -> impl Iterator<Item = Solid> + '_ {
        let trucks = self.trucks.iter().flatten();
        let trucks = trucks.map(|t| t.vehicle.solid(t.owner, TRUCKS + t.owner.index() as u32));
        let cranes = self.cranes.iter().flatten();
        trucks.chain(cranes.map(|c| c.vehicle.solid(c.owner, CRANES + c.owner.index() as u32)))
    }

    /// Something bounced off the solid box with this number.
    pub(crate) fn bumped(&mut self, solid: u32, load: Load) {
        for owner in Owner::BOTH {
            let i = owner.index();
            let (call, vehicle) = if solid == TRUCKS + i as u32 {
                let truck = self.trucks[i].as_mut();
                (Call::WaterTruck, truck.map(|t| &mut t.vehicle))
            } else if solid == CRANES + i as u32 {
                (Call::Crane, self.cranes[i].as_mut().map(|c| &mut c.vehicle))
            } else {
                continue;
            };
            let Some(vehicle) = vehicle else { continue };
            let moment = if vehicle.bumped(load) {
                Moment::ChasedAway
            } else {
                Moment::Hit
            };
            self.events.push(CallEvent {
                owner,
                call,
                moment,
                at: vehicle.middle(),
            });
        }
    }

    /// What is about to happen to a side, as far as the people there can know.
    pub(crate) fn threats(&self) -> impl Iterator<Item = Threat> + '_ {
        let trucks = self.trucks.iter().flatten();
        let cranes = self.cranes.iter().flatten();
        trucks
            .filter_map(WaterTruck::threat)
            .chain(cranes.filter_map(Crane::threat))
    }
}

/// Moves one on, and forgets it when it is gone.
fn keep<T>(slot: &mut Option<T>, step: impl FnOnce(&mut T) -> bool) {
    if slot.as_mut().is_some_and(|one| !step(one)) {
        *slot = None;
    }
}
