//! Tools for the hand and the garden: gnomes, bowling ball, frying pan, giant slingshot, fireworks,
//! lawnmower, hose and leaf blower. Each has its own file. This one runs them.

pub mod blower;
pub(crate) mod fireworks;
pub(crate) mod hose;
pub(crate) mod mower;
pub(crate) mod pan;
pub(crate) mod slingshot;
pub(crate) mod throw;

use glam::Vec3;
use mole_core::Owner;

use crate::{
    Event, Item, Load, Moment, Order, Person, Plane, STEP, Threat, ThreatKind, Tool, World,
    machine::Machines, over,
};

pub use fireworks::Rocket;
pub use hose::Jet;
pub use mower::Drive;
pub use pan::Flight;
pub use slingshot::Litter;

/// What the garden tools see and change in one step.
pub(crate) struct Turn<'a, W> {
    pub people: &'a [Person; 2],
    /// Whether each person has their hands free: up, and not busy with a repair.
    pub free: [bool; 2],
    pub world: &'a W,
    pub machines: &'a mut Machines,
    pub planes: &'a mut [Option<Plane>; 2],
    pub orders: &'a mut Vec<Order>,
    pub events: &'a mut Vec<Event>,
    pub next_id: &'a mut u32,
}

impl<W: World> Turn<'_, W> {
    fn person(&self, owner: Owner) -> &Person {
        &self.people[owner.index()]
    }

    fn report(&mut self, owner: Owner, item: Item, moment: Moment, at: Vec3) {
        self.events.push(Event::Used {
            owner,
            item,
            moment,
            at,
        });
    }

    fn new_id(&mut self) -> u32 {
        *self.next_id += 1;
        *self.next_id
    }

    /// Whether a person holds this in the hand and can use it.
    fn holds(&self, owner: Owner, tool: Tool) -> bool {
        let i = owner.index();
        self.free[i] && self.people[i].intent.tool == tool && self.machines.held(owner).is_none()
    }

    /// The other person, if something at `at` with this reach touches them.
    fn touches(&self, who: Owner, at: Vec3, reach: f32) -> bool {
        let person = self.person(who);
        // From the knees to the eyes.
        let low = person.eye.y - 1.2;
        let nearest = person.eye.with_y(at.y.clamp(low, person.eye.y));
        !person.down && nearest.distance(at) < reach
    }
}

/// How the fire button of one person fills the power of a throw.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Button {
    filled: Option<f32>,
    /// It was down in the last step.
    down: bool,
}

impl Button {
    /// Returns the seconds for which it was down, when it comes up. `ready` says whether it may
    /// start to fill.
    fn release(&mut self, fire: bool, ready: bool) -> Option<f32> {
        if !fire {
            return self.filled.take();
        }
        if ready || self.filled.is_some() {
            self.filled = Some(self.filled.unwrap_or(0.0) + STEP);
        }
        None
    }
}

/// Something that empties while the button is down and fills again after it: water or a battery.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tank {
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

    /// Returns what changed: whether it just went on or off.
    fn run(&mut self, wanted: bool, lasts: f32, fills: f32) -> Option<bool> {
        let was = self.on;
        let least = if was { 0.0 } else { Self::AGAIN };
        self.on = wanted && self.left > least;
        let change = if self.on { -1.0 / lasts } else { 1.0 / fills };
        self.left = (self.left + change * STEP).clamp(0.0, 1.0);
        (was != self.on).then_some(self.on)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Side {
    button: Button,
    gnomes: throw::Rest,
    ball: throw::Rest,
    pan: pan::Pan,
    slingshot: slingshot::Slingshot,
    fireworks: fireworks::Box,
    mower: mower::Mower,
    hose: hose::Hose,
    blower: Tank,
}

/// The state of all tools here, for both sides.
#[derive(Clone, Debug, Default)]
pub struct Garden {
    sides: [Side; 2],
    rockets: Vec<Rocket>,
    litter: Vec<Litter>,
}

impl Garden {
    pub(crate) fn step<W: World>(&mut self, turn: &mut Turn<'_, W>) {
        for owner in Owner::BOTH {
            let side = &mut self.sides[owner.index()];
            if turn.holds(owner, Tool::Gnomes) {
                throw::GNOMES.step(&mut side.gnomes, &mut side.button, owner, turn);
            } else if turn.holds(owner, Tool::BowlingBall) {
                throw::BALL.step(&mut side.ball, &mut side.button, owner, turn);
            }
            side.gnomes.wait();
            side.ball.wait();
            side.pan.step(&mut side.button, owner, turn);
            side.slingshot.step(&mut side.button, owner, turn);
            side.fireworks.step(owner, turn, &mut self.rockets);
            side.mower.step(owner, turn);
            side.hose.step(owner, turn);
            blower::step(&mut side.blower, owner, turn, &mut self.rockets);

            let fire = turn.person(owner).intent.fire;
            let busy = turn.free[owner.index()];
            if !fire || !busy {
                side.button.filled = None;
            }
            side.button.down = fire;
        }
        // The wind of one side turns the pan of the other.
        for owner in Owner::BOTH {
            if self.sides[owner.index()].blower.on {
                let person = turn.person(owner);
                let (from, look) = (person.eye, person.intent.look());
                self.sides[owner.other().index()].pan.blow(from, look);
            }
        }
        self.rockets.retain_mut(|rocket| rocket.fly(turn));
        self.litter.retain_mut(Litter::stays);
    }

    /// Something landed. `owner` is who sent it.
    pub(crate) fn landed(&mut self, load: Load, at: Vec3, events: &mut Vec<Event>) {
        slingshot::remember(&mut self.litter, load, at);
        for owner in Owner::BOTH {
            self.sides[owner.index()].mower.hit(owner, load, at, events);
        }
    }

    /// Power of a throw while the button is down, from 0 to 1.
    pub(crate) fn power(&self, owner: Owner, tool: Tool, held: Option<Item>) -> Option<f32> {
        let filled = self.sides[owner.index()].button.filled?;
        let full = match (held, tool) {
            (Some(Item::Slingshot), _) => slingshot::FILL,
            (Some(_), _) => return None,
            (None, Tool::Gnomes) => throw::GNOMES.fill,
            (None, Tool::BowlingBall) => throw::BALL.fill,
            (None, Tool::FryingPan) => pan::FILL,
            _ => return None,
        };
        Some((filled / full).min(1.0))
    }

    /// Share of the wait until a tool can be used again, from 1 to 0. For the hose and the leaf
    /// blower it is how empty they are.
    #[must_use]
    pub fn wait(&self, owner: Owner, item: Item) -> f32 {
        let side = &self.sides[owner.index()];
        match item {
            Item::Gnomes => side.gnomes.left / throw::GNOMES.pause,
            Item::BowlingBall => side.ball.left / throw::BALL.pause,
            Item::FryingPan => side.pan.wait(),
            Item::Slingshot => side.slingshot.wait(),
            Item::Fireworks => side.fireworks.wait(),
            Item::Mower => side.mower.wait(),
            Item::Hose => side.hose.empty(),
            Item::LeafBlower => 1.0 - side.blower.left,
            Item::Rocks | Item::Catapult | Item::Phone => 0.0,
        }
    }

    /// The frying pan while it is in the air.
    #[must_use]
    pub fn pan(&self, owner: Owner) -> Option<&Flight> {
        self.sides[owner.index()].pan.flight()
    }

    /// Whether a click catches the pan now.
    #[must_use]
    pub fn can_catch(&self, owner: Owner, eye: Vec3) -> bool {
        self.pan(owner).is_some_and(|flight| flight.arrives(eye))
    }

    /// Everything from the firework boxes that is in the air.
    #[must_use]
    pub fn rockets(&self) -> &[Rocket] {
        &self.rockets
    }

    /// The lawnmower while it drives. Otherwise it stands at the place of its machine.
    #[must_use]
    pub fn mower(&self, owner: Owner) -> Option<&Drive> {
        self.sides[owner.index()].mower.drive()
    }

    /// The water while the hose is on.
    #[must_use]
    pub fn jet(&self, owner: Owner) -> Option<&Jet> {
        self.sides[owner.index()].hose.jet()
    }

    /// Whether the leaf blower is on.
    #[must_use]
    pub fn blows(&self, owner: Owner) -> bool {
        self.sides[owner.index()].blower.on
    }

    /// Heavy things that lie in the gardens and fit into a slingshot.
    #[must_use]
    pub fn litter(&self) -> &[Litter] {
        &self.litter
    }

    /// What a person has picked up for the slingshot.
    #[must_use]
    pub fn carried(&self, owner: Owner) -> Option<Load> {
        self.sides[owner.index()].slingshot.carried
    }

    /// The nearest thing that a person can pick up, and how far away it is.
    pub(crate) fn offer(&self, owner: Owner, person: &Person) -> Option<(f32, Load)> {
        let carries = self.carried(owner).is_some();
        let own = self.litter.iter().filter(|one| {
            !carries && Owner::of_side(one.at.z) == owner
        });
        own.map(|one| (person.eye.distance(one.at), one.load))
            .filter(|(far, _)| *far < slingshot::PICK_UP)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub(crate) fn pick_up(&mut self, owner: Owner, person: &Person, events: &mut Vec<Event>) {
        let far = |one: &Litter| person.eye.distance(one.at);
        let mine = |one: &&(usize, &Litter)| Owner::of_side(one.1.at.z) == owner;
        let all: Vec<(usize, &Litter)> = self.litter.iter().enumerate().collect();
        let nearest = all.iter().filter(mine);
        let Some(i) = nearest
            .min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
            .map(|one| one.0)
        else {
            return;
        };
        let one = self.litter.swap_remove(i);
        self.sides[owner.index()].slingshot.carried = Some(one.load);
        events.push(Event::Used {
            owner,
            item: Item::Slingshot,
            moment: Moment::PickedUp,
            at: one.at,
        });
    }

    /// Dangers that are about to land.
    pub(crate) fn threats(&self) -> impl Iterator<Item = Threat> + '_ {
        let sides = self.sides.iter().flat_map(|side| {
            let shot = side.slingshot.threat();
            shot.into_iter()
                .chain(side.fireworks.threat())
                .chain(side.mower.threat())
        });
        sides.filter(|threat| !over(threat.left))
    }
}

/// One danger of these tools.
fn threat(id: u32, item: Item, at: Vec3, radius: f32, left: f32) -> Threat {
    Threat {
        id,
        kind: ThreatKind::Item(item),
        at,
        radius,
        left,
    }
}
