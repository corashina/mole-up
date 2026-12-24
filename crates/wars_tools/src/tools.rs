use glam::Vec3;
use wars_core::{Owner, Parcel};

use crate::{
    Animal, Body, Cargo, Catapult, CatapultState, Context, Control, Effect, Event, Gadget,
    HOLD_REACH, Haul, Input, Item, Job, JobKind, Kit, Load, Loot, Lying, MACHINES, MOST_PLANKS,
    Model, Order, Part, Person, Plane, Reach, Readiness, Refusal, SHIELDS, STEP, Solid, Supply,
    Threat, Tool, Tuning, Use, Way,
    aim::{self, Landing},
    auto::Dice,
    calls::Vehicle,
    catapult::{Done, LET_GO_REACH},
    gadget, over,
    repair::{Progress, Work},
    scramble,
    setup::Waiting,
    supply::Stock,
};

mod carry;

/// How far away a place can be marked for the plane, in metres.
const MARK_REACH: f32 = 60.0;

/// From the fence to the place in front of a door, in metres.
const DOOR: f32 = 7.0;

/// Half the width of a leaf blower's wind, as the cosine of an angle, and the distance within which
/// it catches everything, in metres. `wars_sim` has the same numbers for what it lets fly.
const WIND: f32 = 0.85;
const CLOSE: f32 = 1.2;

/// What the tools must know about the houses and the lawn.
pub trait World {
    /// The first thing on the straight way between two points: a house, rubble or the lawn.
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3>;

    /// The piece of furniture that is closest to a place, and where its middle is. Walls do not
    /// matter.
    fn furniture(&self, _near: Vec3, _reach: f32) -> Option<(Parcel, Vec3)> {
        None
    }

    /// The first thing that somebody could take who looks from `eye` along `look`, up to `reach`
    /// metres away, and where its middle is. Walls hide what is behind them.
    fn ahead(&self, _eye: Vec3, _look: Vec3, _reach: f32) -> Option<(Parcel, Vec3)> {
        None
    }

    /// Where visitors ring at the house of this person, on the lawn.
    fn door(&self, owner: Owner) -> Vec3 {
        Vec3::Z * owner.sign() * DOOR
    }

    /// The corner of the house on this side that is closest to a point and still stands, at the
    /// height of the lawn.
    fn corner(&self, _side: Owner, _near: Vec3) -> Option<Vec3> {
        None
    }

    /// The closest piece of a wooden wall that somebody on the lawn can reach.
    fn wood(&self, _side: Owner, _near: Vec3) -> Option<Wall> {
        None
    }
}

/// A piece of a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub at: Vec3,
    /// Level direction out of the house.
    pub out: Vec3,
}

/// Seconds until there are new planks after somebody stole the pile.
const NEW_PLANKS: f32 = 45.0;

/// How rocks are thrown.
pub(crate) struct Rock;

impl Rock {
    /// Speed after a tap and at full power, in metres per second. Full power flies 23 m.
    pub const SPEED: [f32; 2] = [6.0, 15.5];
    /// Seconds to full power.
    pub const FILL: f32 = 0.9;
    /// Seconds between two throws.
    const PAUSE: f32 = 0.35;
    /// It leaves the hand this far in front of the eye, in metres.
    const HAND: f32 = 0.4;
}

/// Where the things of one side stand on the lawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Yard {
    pub catapult: Vec3,
    /// The pile of planks.
    pub planks: Vec3,
    /// Places for the other machines, in the order of the kit.
    pub machines: [Vec3; MACHINES],
    pub shields: [Vec3; SHIELDS],
}

impl Yard {
    /// The usual places, as x and z on your side. On the other side they are turned by half a turn.
    /// Machines are at least 2.5 m apart, so that each can be held.
    #[must_use]
    pub fn new(owner: Owner) -> Self {
        let place = |[x, z]: [f32; 2]| Vec3::new(x, 0.0, z) * owner.sign();
        Self {
            catapult: place([-4.0, 4.5]),
            planks: place([5.0, 6.0]),
            machines: [
                [-7.5, 4.5],
                [8.2, 4.0],
                [-7.5, 1.6],
                [8.2, 1.2],
                [-4.0, 1.6],
            ]
            .map(place),
            shields: [[-1.2, 1.4], [4.8, 1.4]].map(place),
        }
    }

    /// Every place where something stands.
    pub(crate) fn things(&self) -> impl Iterator<Item = Vec3> {
        let two = [self.catapult, self.planks].into_iter();
        two.chain(self.machines).chain(self.shields)
    }
}

/// One of the newer tools, with its machine if it has one.
#[derive(Debug)]
pub(crate) struct Slot {
    pub(crate) owner: Owner,
    pub(crate) item: Item,
    tuning: Tuning,
    gadget: Box<dyn Gadget>,
    pub(crate) body: Option<Body>,
    /// Where the machine stands, while something pulls it away.
    pulled: Option<Vec3>,
    used: bool,
}

/// From the eye to a machine in the shed. Whoever walks past along the wall can take it.
const LIFT_REACH: f32 = 2.9;

/// What one person is doing.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Hands {
    /// The machine that this person holds on to.
    holds: Option<Item>,
    /// What is in both arms.
    pub(crate) hauls: Option<Haul>,
    /// The fire button threw that, and is still down.
    spent: bool,
    /// Seconds for which something else keeps the hands busy.
    tied: f32,
    /// Seconds for which the fire button has filled the power.
    pub(crate) filled: Option<f32>,
    /// Seconds until the next rock can be thrown.
    pause: f32,
    tool: Tool,
    fired: bool,
    acted: bool,
    planks: u32,
    work: Option<Work>,
    offer: Option<Use>,
    can_mark: bool,
}

impl Hands {
    fn busy(&self) -> bool {
        self.work.is_some() || self.tied > 0.0 || self.hauls.is_some() || self.spent
    }
}

impl Slot {
    /// The repair that a broken machine needs.
    fn job(&self, id: u32) -> Option<Job> {
        let body = self.body.as_ref()?;
        body.broken().then(|| Job {
            id,
            owner: self.owner,
            kind: JobKind::Machine,
            at: body.middle(),
            out: Vec3::Y,
        })
    }
}

/// A stone in the catapult or in the air.
#[derive(Clone, Copy, Debug)]
struct Stone {
    owner: Owner,
    id: u32,
    /// Things from a house fly like stones.
    load: Load,
    landing: Landing,
    left: f32,
    /// Has not left yet, so it is gone if the catapult breaks.
    waits: bool,
}

/// All tools of both sides in one fight.
pub struct Tools {
    kits: [Kit; 2],
    pub(crate) yards: [Yard; 2],
    /// Machines that nobody has carried to the front garden yet.
    pub(crate) waiting: [Waiting; 2],
    pub(crate) hands: [Hands; 2],
    pub(crate) catapults: [Catapult; 2],
    planes: [Option<Plane>; 2],
    /// Planes that have done their work and fly away.
    leaving: Vec<Plane>,
    stones: Vec<Stone>,
    pub(crate) slots: Vec<Slot>,
    effects: Vec<Effect>,
    /// Where the whole machines of both sides stand now.
    places: [Vec<Vec3>; 2],
    loot: Vec<Loot>,
    /// Seconds until each side has a pile of planks again.
    no_pile: [f32; 2],
    /// Furniture to drop in the next step, because the machine that it lay in broke.
    lost: Vec<u16>,
    /// What lies in both gardens for the machines.
    stocks: [Stock; 2],
    dice: Dice,
    jobs: Vec<Job>,
    seed: u32,
    next_id: u32,
    orders: Vec<Order>,
    pub(crate) events: Vec<Event>,
}

impl Tools {
    /// `yards` are yours and the neighbour's, as by [`Owner::index`]. The same `seed` gives the
    /// same fight. Both take the first kit along.
    #[must_use]
    pub fn new(yards: [Yard; 2], seed: u32) -> Self {
        Self::with_kits(yards, [Kit::default(); 2], seed)
    }

    /// The same, with what each person has chosen.
    #[must_use]
    pub fn with_kits(yards: [Yard; 2], kits: [Kit; 2], seed: u32) -> Self {
        let slots = Owner::BOTH.into_iter().flat_map(|owner| {
            let (kit, yard) = (kits[owner.index()], yards[owner.index()]);
            let (mut machines, mut shields) = (yard.machines.into_iter(), yard.shields.into_iter());
            let items: Vec<_> = kit.items().map(|item| (item, kit.tuning(item))).collect();
            items.into_iter().filter_map(move |(item, tuning)| {
                let gadget = gadget::build(item, owner, tuning)?;
                let at = match item.way() {
                    Way::Machine => machines.next(),
                    Way::Shield => shields.next(),
                    Way::Hand | Way::Phone => None,
                };
                Some(Slot {
                    owner,
                    item,
                    tuning,
                    gadget,
                    body: at.map(|at| Body::new(item, owner, at, tuning)),
                    pulled: None,
                    used: false,
                })
            })
        });
        Self {
            slots: slots.collect(),
            effects: Vec::new(),
            places: [Vec::new(), Vec::new()],
            loot: Vec::new(),
            no_pile: [0.0; 2],
            lost: Vec::new(),
            stocks: Owner::BOTH.map(|owner| {
                let kit = &kits[owner.index()];
                let needs = |supply| kit.items().any(|item| item.supply() == Some(supply));
                Stock::new(owner, Supply::ALL.map(needs))
            }),
            dice: Dice::new(seed),
            kits,
            yards,
            waiting: Default::default(),
            hands: [Hands {
                planks: MOST_PLANKS,
                ..Hands::default()
            }; 2],
            catapults: Owner::BOTH.map(|o| {
                let tuning = kits[o.index()].tuning(Item::Catapult);
                Catapult::new(o, yards[o.index()].catapult, tuning)
            }),
            planes: [None; 2],
            leaving: Vec::new(),
            stones: Vec::new(),
            jobs: Vec::new(),
            seed,
            next_id: 0,
            orders: Vec::new(),
            events: Vec::new(),
        }
    }

    /// Moves everything on by [`STEP`] seconds. `people` are you and the neighbour, as by
    /// [`Owner::index`]. `jobs` are the holes and cracking rooms of both houses now. Broken
    /// machines come from here, so leave them out.
    pub fn step(&mut self, people: &[Person; 2], jobs: &[Job], world: &impl World) {
        self.orders.clear();
        self.events.clear();
        self.drop_lost();
        self.jobs.clear();
        self.jobs.extend_from_slice(jobs);
        self.jobs.extend(self.catapults.iter().filter_map(broken));
        self.jobs
            .extend((1..).zip(&self.slots).filter_map(|(id, slot)| slot.job(id)));
        self.fly_planes(world);
        self.stones.retain_mut(|stone| {
            stone.left -= STEP;
            !over(stone.left)
        });
        for owner in Owner::BOTH {
            self.run_catapult(owner, world);
            let person = &people[owner.index()];
            self.gather(owner, person, world);
            self.use_key(owner, person, world);
            self.fire(owner, person, world);
        }
        for owner in Owner::BOTH {
            let mut places = std::mem::take(&mut self.places[owner.index()]);
            places.clear();
            places.extend(self.holdable(owner).map(|(_, at)| at));
            self.places[owner.index()] = places;
        }
        self.find_loot();
        self.run_all(people, world);
        self.apply_effects();
        self.carry_on(people, world);
        for owner in Owner::BOTH {
            let person = &people[owner.index()];
            let offer = self.offer_at(owner, person, world);
            let kit = self.kit(owner);
            let tool = person.intent.tool;
            let marks = tool.marks() && kit.carried().any(|one| one == tool) && !person.down;
            let hands = &mut self.hands[owner.index()];
            hands.fired = person.intent.fire;
            hands.acted = person.intent.act;
            hands.offer = offer;
            let anywhere = matches!(tool, Tool::Item(item) if !item.needs_mark());
            hands.can_mark = marks && (anywhere || mark(owner, person, world).is_some());
            hands.tied = (hands.tied - STEP).max(0.0);
            let no_pile = &mut self.no_pile[owner.index()];
            *no_pile = (*no_pile - STEP).max(0.0);
        }
    }

    fn find_loot(&mut self) {
        let machines = Owner::BOTH.into_iter().flat_map(|owner| {
            let there = self.holdable(owner);
            there.map(move |(item, at)| Loot {
                owner,
                item: Some(item),
                at,
            })
        });
        let piles = Owner::BOTH
            .into_iter()
            .filter(|owner| self.has_pile(*owner));
        let piles = piles.map(|owner| Loot {
            owner,
            item: None,
            at: self.pile(owner),
        });
        self.loot = machines.chain(piles).collect();
    }

    /// Lets all newer tools do their step.
    fn run_all(&mut self, people: &[Person; 2], world: &impl World) {
        let solids: Vec<_> = self.solids().collect();
        let vehicles = self.slots.iter().filter_map(|slot| slot.gadget.vehicle());
        let traffic: Vec<_> = vehicles.collect();
        let bodies: Vec<_> = self.bodies().copied().collect();
        for slot in 0..self.slots.len() {
            self.run(slot, people, world, (&solids, &traffic, &bodies));
        }
    }

    fn run(
        &mut self,
        index: usize,
        people: &[Person; 2],
        world: &impl World,
        (solids, traffic, bodies): (&[(u32, Solid)], &[Vehicle], &[Body]),
    ) {
        let slot = &mut self.slots[index];
        let owner = slot.owner;
        let person = &people[owner.index()];
        let hands = &self.hands[owner.index()];
        let chosen = match hands.holds {
            Some(item) => item == slot.item,
            None => slot.body.is_none() && person.intent.tool == Tool::Item(slot.item),
        };
        let used = chosen && !person.down && !hands.busy();
        if slot.used && !used {
            slot.gadget.let_go();
        }
        slot.used = used;
        let input = Input {
            person,
            foe: &people[owner.other().index()],
            loot: &self.loot,
            used,
            fire: used && person.intent.fire,
            pressed: used && person.intent.fire && !hands.fired,
        };
        let mut cx = Context {
            owner,
            world,
            solids,
            traffic,
            bodies,
            body: slot.body.as_mut(),
            pulled: slot.pulled.is_some(),
            tuning: slot.tuning,
            foe_plane: self.planes[owner.other().index()]
                .as_ref()
                .filter(|plane| plane.close() && plane.left > 0.0)
                .map(|plane| plane.position(1.0)),
            foe_machines: &self.places[owner.other().index()],
            seed: self.seed,
            next_id: &mut self.next_id,
            dice: &mut self.dice,
            orders: &mut self.orders,
            events: &mut self.events,
            effects: &mut self.effects,
        };
        slot.gadget.step(&input, &mut cx);
    }

    fn apply_effects(&mut self) {
        // What nothing pulls in this step is at home again.
        for slot in &mut self.slots {
            if let (Some(home), Some(body)) = (slot.pulled.take(), &mut slot.body) {
                body.at = home;
                body.away = false;
            }
        }
        for effect in std::mem::take(&mut self.effects) {
            self.apply(effect);
        }
    }

    pub(crate) fn apply(&mut self, effect: Effect) {
        match effect {
            Effect::Harm { at, reach, harm } => self.harm(at, reach, harm),
            Effect::Pull { owner, item, at } => {
                let mut slots = self.slots.iter_mut();
                let slot = slots.find(|slot| slot.owner == owner && slot.item == item);
                if let Some(slot) = slot
                    && let Some(body) = &mut slot.body
                {
                    slot.pulled = slot.pulled.or(Some(body.at));
                    body.at = at;
                    body.away = true;
                }
            }
            Effect::TakePlanks { owner } => self.hands[owner.index()].planks = 0,
            Effect::Tie { owner, seconds } => {
                self.let_go(owner);
                self.drop_haul(owner);
                let hands = &mut self.hands[owner.index()];
                hands.tied = hands.tied.max(seconds);
            }
            Effect::Singe { from, to, reach } => self.harm_if(1, |_, item, middle| {
                item.way() == Way::Machine && beside(from, to, middle) <= reach
            }),
            Effect::Wear { owner, item } => {
                self.harm_if(1, |whose, one, _| (whose, one) == (owner, item));
            }
            Effect::ScarePlane { owner } => {
                if let Some(plane) = &mut self.planes[owner.index()] {
                    plane.drop_now();
                }
            }
            Effect::Wind {
                owner,
                from,
                look,
                reach,
            } => {
                let in_wind = |at: Vec3| {
                    let way = at - from;
                    let far = way.length();
                    far < reach && (far < CLOSE || way.dot(look) > far * WIND)
                };
                let others = self.slots.iter_mut().filter(|slot| slot.owner != owner);
                others.for_each(|slot| slot.gadget.blown(&in_wind, look));
                self.orders.push(Order::Blow {
                    owner,
                    from,
                    look,
                    reach,
                });
            }
            Effect::Steal(loot) => match loot.item {
                None => self.no_pile[loot.owner.index()] = NEW_PLANKS,
                Some(_) => self.harm(loot.at, 0.1, u32::MAX),
            },
            Effect::GiveBack(loot) => match loot.item {
                None => self.no_pile[loot.owner.index()] = 0.0,
                Some(_) => {
                    // Its owner may have repaired it already.
                    let mut jobs = self.jobs(loot.owner);
                    let machine = |job: &&Job| job.kind == JobKind::Machine;
                    let job = jobs.find(|job| machine(job) && job.at.distance(loot.at) < 0.1);
                    let job = job.copied();
                    drop(jobs);
                    if let Some(job) = job {
                        self.finish(loot.owner, job);
                    }
                }
            },
            Effect::Splash { at, reach } => {
                for slot in &mut self.slots {
                    slot.gadget.splashed(at, reach);
                }
            }
        }
    }

    /// Tells the tools that a room of a house is about to fall.
    pub fn creaks(&mut self, at: Vec3) {
        for slot in &mut self.slots {
            slot.gadget.creaks(at);
        }
    }

    /// All animals that are out.
    #[must_use]
    pub fn animals(&self) -> Vec<Animal> {
        let mut out = Vec::new();
        for slot in &self.slots {
            slot.gadget.animals(&mut out);
        }
        out
    }

    /// Everything that a dog can steal now, on both sides.
    #[must_use]
    pub fn loot(&self) -> &[Loot] {
        &self.loot
    }

    /// Whether the pile of planks is there. Somebody may have stolen it.
    #[must_use]
    pub fn has_pile(&self, owner: Owner) -> bool {
        over(self.no_pile[owner.index()])
    }

    /// Tells the tools that something landed.
    pub fn hit(&mut self, load: Load, at: Vec3) {
        self.harm(at, load.reach(), load.harm());
        for stock in &mut self.stocks {
            stock.landed(load, at);
        }
        for slot in &mut self.slots {
            // A stone goes to the catapult, if there is one.
            let stays =
                load == Load::Stone && self.stocks[slot.owner.index()].wants(Supply::Stones);
            if !(stays && slot.item == Item::Slingshot) {
                slot.gadget.landed(load, at);
            }
        }
    }

    /// Boxes that stop things that fly, each with a number that stays the same during a fight.
    pub fn solids(&self) -> impl Iterator<Item = (u32, Solid)> {
        let whole = (0..)
            .zip(&self.slots)
            .filter(|(_, slot)| slot.body.is_none_or(|body| !body.broken()));
        whole.filter_map(|(id, slot)| Some((id, slot.gadget.solid(slot.body.as_ref())?)))
    }

    /// Tells the tools that something flew against the box with this number.
    pub fn bumped(&mut self, solid: u32, load: Load) {
        let Some(slot) = self.slots.get_mut(solid as usize) else {
            return;
        };
        let before = slot.body.map_or(0, |body| body.health);
        slot.gadget.bumped(load, slot.body.as_mut());
        if slot.body.is_some_and(|body| body.health < before) {
            self.damaged(solid as usize);
        }
    }

    /// Reports that a newer machine has lost health, and what comes of it.
    fn damaged(&mut self, index: usize) {
        let slot = &mut self.slots[index];
        let Some(body) = &slot.body else { return };
        let (owner, item, at) = (slot.owner, slot.item, body.middle());
        if body.health > 0 {
            self.events.push(Event::MachineHit { owner, at });
            return;
        }
        slot.gadget.broke();
        let things = slot
            .body
            .as_mut()
            .map(|body| std::mem::take(&mut body.things));
        self.spill(things.unwrap_or_default());
        self.events.push(Event::MachineBroke { owner, at });
        self.let_go_of(owner, item);
    }

    /// Damages every machine that is close to a place.
    fn harm(&mut self, at: Vec3, reach: f32, harm: u32) {
        self.harm_if(harm, |_, _, middle| middle.distance(at) <= reach);
    }

    /// Damages everything that `reaches` picks by its owner, its item and its middle.
    fn harm_if(&mut self, harm: u32, reaches: impl Fn(Owner, Item, Vec3) -> bool) {
        for i in 0..self.catapults.len() {
            let machine = &mut self.catapults[i];
            let there = self.kits[machine.owner.index()].has(Item::Catapult)
                && !self.waiting[machine.owner.index()].has(Item::Catapult);
            let near = there && reaches(machine.owner, Item::Catapult, machine.middle());
            if !near || machine.state == CatapultState::Broken {
                continue;
            }
            let (owner, place) = (machine.owner, machine.middle());
            machine.health = machine.health.saturating_sub(harm);
            if machine.health > 0 {
                self.events.push(Event::MachineHit { owner, at: place });
                continue;
            }
            machine.breaks();
            let things = std::mem::take(&mut machine.things);
            self.spill(things);
            self.stones.retain(|s| s.owner != owner || !s.waits);
            self.events.push(Event::MachineBroke { owner, at: place });
        }
        for i in 0..self.slots.len() {
            let slot = &mut self.slots[i];
            let Some(body) = &mut slot.body else { continue };
            let near = reaches(slot.owner, slot.item, body.middle());
            let waits = self.waiting[slot.owner.index()].has(slot.item);
            if !near || waits || body.away || body.broken() {
                continue;
            }
            body.health = body.health.saturating_sub(harm);
            self.damaged(i);
        }
    }

    /// What the simulation must do after the last step.
    #[must_use]
    pub fn orders(&self) -> &[Order] {
        &self.orders
    }

    /// What happened in the last step, and in calls of [`Tools::hit`] since.
    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// What this person has taken into the fight.
    #[must_use]
    pub fn kit(&self, owner: Owner) -> &Kit {
        &self.kits[owner.index()]
    }

    /// The catapult of this person. It stands in the garden only if it is in their kit.
    #[must_use]
    pub fn catapult(&self, owner: Owner) -> &Catapult {
        &self.catapults[owner.index()]
    }

    /// What is in a machine and how much fits, or `None` if it needs nothing.
    #[must_use]
    pub fn ammo(&self, owner: Owner, item: Item) -> Option<[u32; 2]> {
        item.supply()?;
        if item != Item::Catapult {
            self.body(owner, item)?;
        }
        Some([self.stored(owner, item), item.most_loads()])
    }

    /// How much of something this person carries to a machine.
    #[must_use]
    pub fn carries(&self, owner: Owner, supply: Supply) -> u32 {
        self.stocks[owner.index()].carried[supply.index()]
    }

    /// Everything that lies in a garden for its machines.
    #[must_use]
    pub fn lying(&self, owner: Owner) -> &[Lying] {
        &self.stocks[owner.index()].lying
    }

    /// Whether an automatic machine was switched on.
    #[must_use]
    pub fn is_on(&self, owner: Owner, item: Item) -> bool {
        self.body(owner, item).is_some_and(|body| body.on)
    }

    /// Makes every machine that aims by itself shoot at one place of the house of `foe`, instead of
    /// at random places. For tests and measurements.
    pub fn fix_target(&mut self, foe: Owner, place: Option<Vec3>) {
        self.dice.fixed[foe.index()] = place;
    }

    /// Makes the machines of this person send so many shots to one place before they choose another.
    /// They choose a new one each time if nobody asks for more.
    pub fn stare(&mut self, owner: Owner, shots: u32) {
        self.dice.stares[owner.other().index()] = shots;
    }

    /// Fills a machine to the brim or switches it on, without anybody beside it. For tests and
    /// measurements.
    pub fn make_ready(&mut self, owner: Owner, item: Item) {
        if item == Item::Catapult {
            self.catapults[owner.index()].loads = item.most_loads();
        }
        let mut slots = self.slots.iter_mut();
        let slot = slots.find(|slot| slot.owner == owner && slot.item == item);
        if let Some(body) = slot.and_then(|slot| slot.body.as_mut()) {
            body.loads = item.most_loads();
            body.on = true;
        }
    }

    /// The machine that this person holds on to.
    #[must_use]
    pub fn holds(&self, owner: Owner) -> Option<Item> {
        self.hands[owner.index()].holds
    }

    /// The machines and shields in both gardens, without the catapults.
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.slots.iter().filter_map(|slot| slot.body.as_ref())
    }

    /// The machine or shield of this person, unless it is the catapult.
    #[must_use]
    pub fn body(&self, owner: Owner, item: Item) -> Option<&Body> {
        self.slot(owner, item)?.body.as_ref()
    }

    /// The place on the lawn for this person while they hold a machine. Nobody stands still with a
    /// shield.
    #[must_use]
    pub fn stand(&self, owner: Owner) -> Option<Vec3> {
        match self.holds(owner)? {
            item if item.way() == Way::Shield => None,
            item => self.body(owner, item).map(Body::stand),
        }
    }

    /// Everything to draw in both gardens but the catapults, the plane and what flies.
    pub fn show(&self, out: &mut Vec<Part>) {
        out.extend(
            Owner::BOTH
                .into_iter()
                .filter(|owner| self.has_pile(*owner))
                .map(|owner| Part::new(Model::Planks, self.pile(owner), crate::ahead(owner) + 0.3)),
        );
        for stock in &self.stocks {
            stock.show(out);
        }
        for slot in &self.slots {
            slot.gadget.show(slot.body.as_ref(), out);
        }
    }

    /// What an item is doing, for the display.
    #[must_use]
    pub fn readiness(&self, owner: Owner, item: Item) -> Readiness {
        if self.waits(owner, item) {
            return Readiness::Stowed;
        }
        if item == Item::Catapult {
            let machine = self.catapult(owner);
            return match machine.state {
                CatapultState::Ready if machine.stored() == 0 => Readiness::Empty,
                CatapultState::Ready => Readiness::Ready,
                CatapultState::Broken => Readiness::Broken,
                _ => Readiness::Waiting(machine.wait()),
            };
        }
        if item == Item::Plane {
            let lands = self.plane(owner).map_or(0.0, Plane::lands_in);
            return if lands > 0.0 {
                Readiness::OnItsWay(lands)
            } else {
                Readiness::Ready
            };
        }
        match self.slot(owner, item) {
            None => Readiness::Ready,
            Some(slot) => {
                let ready = slot.gadget.readiness();
                let Some(body) = &slot.body else { return ready };
                match item.control() {
                    _ if body.broken() => Readiness::Broken,
                    Control::Loaded(_) if body.stored() == 0 && ready == Readiness::Ready => {
                        Readiness::Empty
                    }
                    Control::Automatic if !body.on => Readiness::Off,
                    _ => ready,
                }
            }
        }
    }

    /// Coins for one use of an item, with the improvements of this person.
    #[must_use]
    pub fn price(&self, owner: Owner, item: Item) -> u32 {
        self.kit(owner).tuning(item).price(item)
    }

    /// Whether something keeps the hands of this person busy, such as bees.
    #[must_use]
    pub fn tied(&self, owner: Owner) -> bool {
        self.hands[owner.index()].tied > 0.0
    }

    fn slot(&self, owner: Owner, item: Item) -> Option<&Slot> {
        let mut slots = self.slots.iter();
        slots.find(|slot| slot.owner == owner && slot.item == item)
    }

    /// Where the middle of a machine or shield is that a person can take hold of now.
    fn holdable(&self, owner: Owner) -> impl Iterator<Item = (Item, Vec3)> {
        let catapult = self.catapult(owner);
        let there = self.kit(owner).has(Item::Catapult) && catapult.state != CatapultState::Broken;
        let catapult = there.then(|| (Item::Catapult, catapult.middle()));
        let others = self.slots.iter().filter_map(move |slot| {
            let body = slot.body.as_ref()?;
            let free = matches!(slot.item.way(), Way::Machine | Way::Shield);
            (free && slot.owner == owner && !body.away && !body.broken())
                .then(|| (slot.item, body.middle()))
        });
        let all = catapult.into_iter().chain(others);
        all.filter(move |(item, _)| !self.waits(owner, *item))
    }

    /// The plane that this person has called, until it has done its work.
    #[must_use]
    pub fn plane(&self, owner: Owner) -> Option<&Plane> {
        self.planes[owner.index()].as_ref()
    }

    /// All planes in the air, also those that fly away.
    pub fn planes(&self) -> impl Iterator<Item = &Plane> {
        self.planes.iter().flatten().chain(&self.leaving)
    }

    /// Takes the place of [`Self::step`] once the fight is over. What is on its way moves on, so
    /// that nothing hangs in the air: planes, vehicles, animals, rockets and machines away from
    /// home. It does no harm any more, and nothing new begins.
    pub fn rest(&mut self, people: &[Person; 2], world: &impl World) {
        self.orders.clear();
        self.events.clear();
        for slot in &mut self.planes {
            slot.take_if(|plane| {
                plane.fly();
                plane.gone()
            });
        }
        self.see_off();
        // Without a load and switched off, a machine only ends what it has begun.
        let kept: Vec<_> = self.slots.iter().map(|slot| slot.body).collect();
        for body in self.slots.iter_mut().filter_map(|slot| slot.body.as_mut()) {
            (body.on, body.loads) = (false, 0);
        }
        let idle = people.map(|person| Person {
            intent: crate::Intent::default(),
            ..person
        });
        self.run_all(&idle, world);
        for (slot, kept) in self.slots.iter_mut().zip(kept) {
            if let (Some(body), Some(kept)) = (&mut slot.body, kept) {
                (body.on, body.loads) = (kept.on, kept.loads);
            }
        }
        // What somebody carries through the air moves on too.
        self.effects
            .retain(|effect| matches!(effect, Effect::Pull { .. }));
        self.apply_effects();
        self.orders
            .retain(|order| matches!(order, Order::Carry { .. } | Order::Drop { .. }));
        self.events.clear();
    }

    fn see_off(&mut self) {
        self.leaving.retain_mut(|plane| {
            plane.fly();
            !plane.gone()
        });
    }

    /// Whether the person points the phone or an animal at a place on the other side.
    #[must_use]
    pub fn can_mark(&self, owner: Owner) -> bool {
        self.hands[owner.index()].can_mark
    }

    /// Power of the throw or shot while the fire button is down, from 0 to 1.
    #[must_use]
    pub fn power(&self, owner: Owner) -> Option<f32> {
        let hands = &self.hands[owner.index()];
        let mut slots = self.slots.iter();
        if let Some(slot) = slots.find(|slot| slot.owner == owner && slot.used) {
            return slot.gadget.power();
        }
        hands.filled.map(|t| (t / Rock::FILL).min(1.0))
    }

    #[must_use]
    pub fn planks(&self, owner: Owner) -> u32 {
        self.hands[owner.index()].planks
    }

    /// Where the pile of planks lies.
    #[must_use]
    pub fn pile(&self, owner: Owner) -> Vec3 {
        self.yards[owner.index()].planks
    }

    /// What the use key would do now, for a sign on the screen.
    #[must_use]
    pub fn offer(&self, owner: Owner) -> Option<Use> {
        self.hands[owner.index()].offer
    }

    /// Share of the present repair that is done, from 0 to 1.
    #[must_use]
    pub fn work(&self, owner: Owner) -> Option<f32> {
        self.hands[owner.index()].work.as_ref().map(Work::share)
    }

    /// What this person can repair: holes, cracking rooms and broken machines on their own side.
    pub fn jobs(&self, owner: Owner) -> impl Iterator<Item = &Job> {
        self.jobs.iter().filter(move |job| job.owner == owner)
    }

    /// What is about to land on this side of the fence, as far as the people there can know.
    pub fn threats(&self, side: Owner) -> impl Iterator<Item = Threat> {
        let stones = self.stones.iter().map(|s| Threat {
            id: s.id,
            item: Item::Catapult,
            at: s.landing.at,
            radius: s.load.reach(),
            left: s.left,
        });
        let planes = self.planes.iter().flatten();
        let planes = planes
            .filter(|p| p.heard() && p.lands_in() > 0.0)
            .map(|p| Threat {
                id: p.id,
                item: Item::Plane,
                at: p.at,
                radius: p.load.reach(),
                left: p.lands_in(),
            });
        let mut others = Vec::new();
        for slot in &self.slots {
            slot.gadget.threats(&mut others);
        }
        stones
            .chain(planes)
            .chain(others)
            .filter(move |t| Owner::of_side(t.at.z) == side)
    }

    fn new_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    pub(crate) fn refuse(&mut self, owner: Owner, why: Refusal) {
        self.events.push(Event::Refused { owner, why });
    }

    fn let_go(&mut self, owner: Owner) {
        let hands = &mut self.hands[owner.index()];
        let Some(item) = hands.holds.take() else {
            return;
        };
        hands.filled = None;
        self.events.push(Event::LetGo { owner, item });
    }

    fn let_go_of(&mut self, owner: Owner, item: Item) {
        if self.holds(owner) == Some(item) {
            self.let_go(owner);
        }
    }

    fn run_catapult(&mut self, owner: Owner, world: &impl World) {
        let machine = &mut self.catapults[owner.index()];
        let at = machine.middle();
        match machine.wait_on() {
            Some(Done::Shot) => {
                let (from, velocity) = (machine.muzzle(), machine.velocity());
                machine.power = 0.0;
                let mut stones = self.stones.iter();
                let stone = stones.find(|stone| stone.owner == owner && stone.waits);
                let load = stone.map_or(Load::Stone, |stone| stone.load);
                if matches!(load, Load::Furniture(_)) {
                    machine.things.take_first();
                }
                self.orders.push(Order::Launch {
                    load,
                    owner,
                    at: from,
                    velocity,
                });
                self.events.push(Event::CatapultShot { owner, at });
                // A wall can have fallen since the wind-up.
                let landing = aim::landing_of(world, from, velocity, radius(load));
                for stone in &mut self.stones {
                    if stone.owner == owner && stone.waits {
                        stone.waits = false;
                        stone.landing = landing;
                        stone.left = landing.seconds;
                    }
                }
            }
            Some(Done::Loaded) => self.events.push(Event::CatapultLoaded { owner, at }),
            None => {}
        }
        self.wind_up(owner, world);
    }

    /// The catapult looks for a place on the other house, turns there and pulls its arm, for as
    /// long as there are stones.
    fn wind_up(&mut self, owner: Owner, world: &impl World) {
        let machine = &mut self.catapults[owner.index()];
        if machine.state != CatapultState::Ready || machine.stored() == 0 {
            return;
        }
        if !machine.aims() {
            // Half of the stones go for the walls.
            let reach = if self.dice.roll() < 0.5 {
                Reach::Above
            } else {
                Reach::Straight
            };
            let from = machine.muzzle();
            let place = self.dice.place(world, owner.other(), from, reach);
            if !place.is_some_and(|place| machine.aim_at(place)) {
                return;
            }
        }
        if !machine.turn() {
            return;
        }
        // It takes time to gather stones, so things go first.
        let load = match machine.things.first() {
            Some(thing) => Load::Furniture(thing),
            None => {
                machine.loads -= 1;
                Load::Stone
            }
        };
        machine.state = CatapultState::WindingUp {
            left: Catapult::WIND_UP,
        };
        let (at, landing) = (
            machine.middle(),
            aim::landing_of(world, machine.muzzle(), machine.velocity(), radius(load)),
        );
        let id = self.new_id();
        self.stones.push(Stone {
            owner,
            id,
            load,
            landing,
            left: Catapult::WIND_UP + landing.seconds,
            waits: true,
        });
        self.events.push(Event::WindUp { owner, at });
    }

    /// Lets new things for the machines turn up, and picks up what lies beside a person.
    fn gather(&mut self, owner: Owner, person: &Person, world: &impl World) {
        let stock = &mut self.stocks[owner.index()];
        let dice = &mut self.dice;
        stock.grow(&self.yards[owner.index()], world, || dice.roll());
        if person.down {
            return;
        }
        if let Some(Lying { supply, at, .. }) = stock.pick_up(person.feet()) {
            self.events.push(Event::PickedUp { owner, supply, at });
        }
    }

    /// Puts everything that fits into a machine.
    fn load(&mut self, owner: Owner, item: Item) {
        let Some(supply) = item.supply() else { return };
        if self.carries(owner, supply) == 0 {
            return self.refuse(owner, Refusal::NothingToLoad(item));
        }
        let room = item.most_loads().saturating_sub(self.stored(owner, item));
        let carried = &mut self.stocks[owner.index()].carried[supply.index()];
        let mut slots = self.slots.iter_mut();
        let slot = slots.find(|slot| slot.owner == owner && slot.item == item);
        let (loads, at) = match (item, slot.and_then(|slot| slot.body.as_mut())) {
            (Item::Catapult, _) => {
                let machine = &mut self.catapults[owner.index()];
                let at = machine.middle();
                (&mut machine.loads, at)
            }
            (_, Some(body)) => {
                let at = body.middle();
                (&mut body.loads, at)
            }
            (_, None) => return,
        };
        let more = (*carried).min(room);
        *carried -= more;
        *loads += more;
        self.events.push(Event::Filled { owner, item, at });
    }

    fn switch_on(&mut self, owner: Owner, item: Item) {
        let mut slots = self.slots.iter_mut();
        let slot = slots.find(|slot| slot.owner == owner && slot.item == item);
        if let Some(body) = slot.and_then(|slot| slot.body.as_mut()) {
            body.on = true;
            let at = body.middle();
            self.events.push(Event::SwitchedOn { owner, item, at });
        }
    }

    /// What the use key does at a machine that stands there and works.
    fn use_of(&self, owner: Owner, item: Item) -> Option<Use> {
        match item.control() {
            Control::Aimed => Some(Use::TakeHold(item)),
            Control::Loaded(_) => {
                let [loads, most] = self.ammo(owner, item)?;
                (loads < most).then_some(Use::Load(item))
            }
            Control::Automatic => (!self.is_on(owner, item)).then_some(Use::SwitchOn(item)),
        }
    }

    fn fly_planes(&mut self, world: &impl World) {
        self.see_off();
        for slot in &mut self.planes {
            let Some(plane) = slot else { continue };
            let owner = plane.owner;
            let heard = plane.heard();
            if plane.fly() {
                plane.look_down(world);
                plane.loaded = false;
                self.orders.push(Order::Launch {
                    load: plane.load,
                    owner,
                    at: plane.hatch(),
                    velocity: Vec3::ZERO,
                });
                self.events.push(Event::PlaneDropped {
                    owner,
                    load: plane.load,
                    at: plane.hatch(),
                });
            }
            if plane.heard() && !heard {
                self.events.push(Event::PlaneHeard {
                    owner,
                    at: plane.at,
                    left: plane.lands_in(),
                });
            }
            if plane.done() {
                self.leaving.extend(slot.take());
            }
        }
    }

    /// What the use key does for a person now. The closest thing wins, but a room that is about
    /// to fall comes first, and then a repair that has begun.
    fn offer_at(&self, owner: Owner, person: &Person, world: &impl World) -> Option<Use> {
        if person.down || self.tied(owner) {
            return None;
        }
        if let Some(item) = self.holds(owner) {
            return Some(Use::LetGo(item));
        }
        if let Some(haul) = self.hauls(owner) {
            return Some(self.offer_with(owner, person, haul));
        }
        let within = |at: Vec3, reach: f32| {
            let far = person.eye.distance(at);
            (far <= reach).then_some(far)
        };
        let jobs = self
            .jobs(owner)
            .filter_map(|job| Some((job.within(person)?, Use::Repair(*job))));
        let hold = self
            .holdable(owner)
            .filter_map(|(item, at)| Some((within(at, HOLD_REACH)?, self.use_of(owner, item)?)));
        let lift = self
            .liftable(owner)
            .filter_map(|(item, at)| Some((within(at, LIFT_REACH)?, Use::Carry(item))));
        let pile = within(self.pile(owner), HOLD_REACH)
            .filter(|_| self.planks(owner) < MOST_PLANKS && self.has_pile(owner))
            .map(|far| (far, Use::TakePlanks));
        let begun = self.hands[owner.index()].work;
        // The smaller number comes first.
        let turn = |what: &Use| match what {
            Use::Repair(job) if job.kind == JobKind::Cracking => 0,
            Use::Repair(job) if begun.is_some_and(|work| work.is_on(job)) => 1,
            // Somebody points at it, and everything else is only near.
            Use::Take(_) => 2,
            // With empty arms this only says what is missing.
            Use::Load(item) if item.supply().is_none_or(|s| self.carries(owner, s) == 0) => 4,
            _ => 3,
        };
        jobs.chain(hold)
            .chain(lift)
            .chain(pile)
            .chain(self.offer_thing(owner, person, world))
            .min_by(|(a, x), (b, y)| turn(x).cmp(&turn(y)).then(a.total_cmp(b)))
            .map(|(_, what)| what)
    }

    fn use_key(&mut self, owner: Owner, person: &Person, world: &impl World) {
        let i = owner.index();
        let held = self.holds(owner);
        let place = self.holdable(owner).find(|(item, _)| Some(*item) == held);
        // A machine that broke or went away cannot be held.
        let near = place.is_some_and(|(_, at)| person.eye.distance(at) <= LET_GO_REACH);
        if person.down || !near {
            self.let_go(owner);
        }
        if person.down {
            self.drop_haul(owner);
        }
        let pressed = person.intent.act && !self.hands[i].acted;
        let offer = self
            .offer_at(owner, person, world)
            .filter(|_| person.intent.act);
        let Some(Use::Repair(job)) = offer else {
            self.hands[i].work = None;
            match offer.filter(|_| pressed) {
                Some(Use::TakeHold(item)) => {
                    self.hands[i].holds = Some(item);
                    self.hands[i].filled = None;
                    self.events.push(Event::TookHold { owner, item });
                }
                Some(Use::LetGo(_)) => self.let_go(owner),
                Some(Use::Carry(item)) => self.take(owner, person, Cargo::Machine(item), world),
                Some(Use::Load(item)) => self.load(owner, item),
                Some(Use::SwitchOn(item)) => self.switch_on(owner, item),
                Some(Use::Take(thing)) => self.take(owner, person, Cargo::Thing(thing), world),
                Some(Use::Put(item)) => self.put_in(owner, item),
                Some(Use::PutDown | Use::SetUp(..)) => self.put_down(owner, person, world),
                Some(Use::TakePlanks) => {
                    self.hands[i].planks = MOST_PLANKS;
                    self.events.push(Event::TookPlanks { owner });
                }
                _ => {}
            }
            return;
        };
        if job.kind == JobKind::Hole && self.hands[i].planks == 0 {
            self.hands[i].work = None;
            if pressed {
                self.refuse(owner, Refusal::NoPlanks);
            }
            return;
        }
        match Work::go_on(&mut self.hands[i].work, job, STEP) {
            Progress::Nothing => {}
            Progress::Hammer => self.events.push(Event::Hammered { owner, at: job.at }),
            Progress::Done => self.finish(owner, job),
        }
    }

    fn finish(&mut self, owner: Owner, job: Job) {
        let at = job.at;
        match job.kind {
            JobKind::Hole => {
                self.hands[owner.index()].planks -= 1;
                self.orders.push(Order::Patch { owner, job: job.id });
                self.events.push(Event::Nailed { owner, at });
            }
            JobKind::Cracking => {
                self.orders.push(Order::Prop { owner, job: job.id });
                self.events.push(Event::Propped { owner, at });
            }
            JobKind::Machine if job.id > 0 => {
                let slot = &mut self.slots[job.id as usize - 1];
                if let Some(body) = &mut slot.body {
                    body.health = slot.item.health() + slot.tuning.health;
                }
                self.events.push(Event::MachineFixed { owner, at });
            }
            JobKind::Machine => {
                let tuning = self.kit(owner).tuning(Item::Catapult);
                let machine = &mut self.catapults[owner.index()];
                machine.health = Catapult::HEALTH + tuning.health;
                machine.state = CatapultState::Loading { left: machine.load };
                self.events.push(Event::MachineFixed { owner, at });
            }
        }
        // The simulation takes the job off its list only after this step.
        self.jobs.retain(|j| *j != job);
    }

    fn fire(&mut self, owner: Owner, person: &Person, world: &impl World) {
        let intent = person.intent;
        if self.hands[owner.index()].tool != intent.tool {
            // Nobody can hold a machine and something else.
            self.let_go(owner);
            self.hands[owner.index()].filled = None;
        }
        let hands = &mut self.hands[owner.index()];
        hands.pause = (hands.pause - STEP).max(0.0);
        hands.tool = intent.tool;
        if intent.fire && !hands.fired && hands.hauls.is_some() {
            return self.throw_haul(owner, person);
        }
        // Both hands are busy.
        if person.down || hands.busy() {
            hands.filled = None;
            return;
        }
        let pressed = intent.fire && !hands.fired;
        match (hands.holds, intent.tool) {
            (None, Tool::Rocks) => self.throw_rock(owner, person),
            (None, Tool::PLANE) if pressed && self.kit(owner).has(Item::Plane) => {
                self.call(owner, person, world);
            }
            // The other tools have their own step.
            _ => {}
        }
    }

    fn throw_rock(&mut self, owner: Owner, person: &Person) {
        let hands = &mut self.hands[owner.index()];
        if person.intent.fire {
            if over(hands.pause) {
                hands.filled = Some(hands.filled.unwrap_or(0.0) + STEP);
            }
            return;
        }
        let Some(filled) = hands.filled.take() else {
            return;
        };
        hands.pause = Rock::PAUSE;
        let [slow, fast] = Rock::SPEED;
        let speed = slow + (fast - slow) * (filled / Rock::FILL).min(1.0);
        let look = person.intent.look();
        let at = person.eye + look * Rock::HAND;
        self.orders.push(Order::Launch {
            load: Load::Rock,
            owner,
            at,
            velocity: look * speed,
        });
        self.events.push(Event::Threw { owner, at });
    }

    fn call(&mut self, owner: Owner, person: &Person, world: &impl World) {
        if self.plane(owner).is_some() {
            return self.refuse(owner, Refusal::PlaneOnItsWay);
        }
        let coins = self.price(owner, Item::Plane);
        if person.coins < coins {
            return self.refuse(owner, Refusal::TooFewCoins);
        }
        let Some(mark) = mark(owner, person, world) else {
            return self.refuse(owner, Refusal::NothingToMark);
        };
        let id = self.new_id();
        let load = if scramble(self.seed, id) & 1 == 0 {
            Load::Piano
        } else {
            Load::Bathtub
        };
        let plane = Plane::new(owner, load, id, person.eye, mark, world);
        self.events.push(Event::PlaneCalled {
            owner,
            at: plane.at,
        });
        self.orders.push(Order::Pay { owner, coins });
        self.planes[owner.index()] = Some(plane);
    }
}

/// The place on the other side of the fence that a person looks at.
pub(crate) fn mark(owner: Owner, person: &Person, world: &(impl World + ?Sized)) -> Option<Vec3> {
    let far = person.eye + person.intent.look() * MARK_REACH;
    world
        .ray(person.eye, far)
        .filter(|at| Owner::of_side(at.z) != owner)
}

/// Of a ball about as large as what a catapult throws, for working out where it lands, in metres.
fn radius(load: Load) -> f32 {
    match load {
        Load::Furniture(thing) => Cargo::Thing(thing).radius(),
        _ => 0.26,
    }
}

/// How far a place is from the straight way between two points. Endless if it is before the first
/// or behind the last one.
fn beside(from: Vec3, to: Vec3, place: Vec3) -> f32 {
    let way = to - from;
    let share = (place - from).dot(way) / way.length_squared().max(1e-6);
    if (0.0..=1.0).contains(&share) {
        from.lerp(to, share).distance(place)
    } else {
        f32::INFINITY
    }
}

/// The repair that a broken catapult needs.
fn broken(machine: &Catapult) -> Option<Job> {
    (machine.state == CatapultState::Broken).then(|| Job {
        id: 0,
        owner: machine.owner,
        kind: JobKind::Machine,
        at: machine.middle(),
        out: Vec3::Y,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::Moment;

    use super::*;

    /// Counts how long it has run, and shoots a rock when the button goes down.
    #[derive(Debug, Default)]
    pub struct Crank {
        steps: u32,
        let_go: u32,
        heard: u32,
    }

    impl Gadget for Crank {
        fn step(&mut self, input: &Input, cx: &mut Context) {
            self.steps += 1;
            let body = cx.body.as_deref_mut().expect("it is a machine");
            if input.used {
                body.turn(input.person.intent.yaw, 1.0);
            }
            if input.pressed {
                let at = body.middle();
                cx.happens(Item::Crank, Moment::Fires, at);
            }
        }

        fn landed(&mut self, _load: Load, _at: Vec3) {
            self.heard += 1;
        }

        fn let_go(&mut self) {
            self.let_go += 1;
        }

        fn readiness(&self) -> Readiness {
            Readiness::Waiting(self.steps as f32)
        }

        fn power(&self) -> Option<f32> {
            Some(self.let_go as f32)
        }
    }

    struct Lawn;

    impl World for Lawn {
        fn ray(&self, _from: Vec3, _to: Vec3) -> Option<Vec3> {
            None
        }
    }

    const YOU: Owner = Owner::You;

    fn garden() -> (Tools, [Person; 2]) {
        let kits = [Kit::new([Item::Catapult, Item::Crank]), Kit::default()];
        let tools = Tools::with_kits(Owner::BOTH.map(Yard::new), kits, 1);
        let at = tools.body(YOU, Item::Crank).expect("it stands there").at;
        let you = Person {
            eye: at + Vec3::new(0.0, Person::EYES, 1.0),
            ..Person::default()
        };
        (tools, [you, Person::default()])
    }

    /// Presses and lets go of the use key.
    fn act(tools: &mut Tools, people: &mut [Person; 2]) {
        for act in [true, false] {
            people[0].intent.act = act;
            tools.step(people, &[], &Lawn);
        }
    }

    #[test]
    fn a_new_machine_can_be_held_used_broken_and_repaired() {
        let (mut tools, mut people) = garden();
        act(&mut tools, &mut people);
        assert_eq!(tools.holds(YOU), Some(Item::Crank));
        assert_eq!(tools.offer(YOU), Some(Use::LetGo(Item::Crank)));

        (people[0].intent.yaw, people[0].intent.fire) = (0.4, true);
        tools.step(&people, &[], &Lawn);
        let shots = |t: &Tools| {
            let used = |e: &&Event| matches!(e, Event::Used { .. });
            t.events().iter().filter(used).count()
        };
        assert_eq!(shots(&tools), 1);
        tools.step(&people, &[], &Lawn);
        assert_eq!(shots(&tools), 0, "one press is one shot");
        let body = *tools.body(YOU, Item::Crank).expect("it stands there");
        assert_eq!(body.yaw, 0.4);

        tools.hit(Load::Rock, body.middle());
        assert_eq!(tools.holds(YOU), Some(Item::Crank));
        tools.hit(Load::Rock, body.middle());
        assert_eq!(tools.holds(YOU), None);
        assert_eq!(tools.readiness(YOU, Item::Crank), Readiness::Broken);

        people[0].intent = crate::Intent {
            act: true,
            ..Default::default()
        };
        for _ in 0..(4.2 / STEP) as usize {
            tools.step(&people, &[], &Lawn);
        }
        assert_ne!(tools.readiness(YOU, Item::Crank), Readiness::Broken);
        assert_eq!(tools.jobs(YOU).count(), 0);
    }

    #[test]
    fn machines_stand_apart_on_their_own_side() {
        for owner in Owner::BOTH {
            let yard = Yard::new(owner);
            let mut all = vec![yard.catapult];
            all.extend(yard.machines);
            for (i, a) in all.iter().enumerate() {
                assert_eq!(Owner::of_side(a.z), owner);
                for b in &all[i + 1..] {
                    assert!(a.distance(*b) >= 2.5, "{a} and {b}");
                }
            }
        }
    }
}
