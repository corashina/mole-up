use glam::Vec3;
use mole_core::Owner;

use crate::{
    AnimalKind, Animals, CALL_PRICE, Catapult, CatapultState, Event, HOLD_REACH, Job, JobKind,
    Load, MOST_PLANKS, Order, Person, Plane, Refusal, STEP, Threat, ThreatKind, Tool, Use,
    aim::{self, Landing},
    animals::{Loot, Moment, Pack, Turn},
    catapult::{self, Done, LET_GO_REACH},
    over,
    repair::{Progress, Work},
};

/// How far away a place can be marked for the plane, in metres.
const MARK_REACH: f32 = 60.0;

/// Radius of the catapult's stone in metres, for working out where it lands.
const STONE: f32 = 0.26;

/// What the tools must know about the houses and the lawn.
pub trait World {
    /// The first thing on the straight way between two points: a house, rubble or the lawn.
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3>;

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

/// Seconds until there are new planks after the dog took them.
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
}

/// What one person is doing.
#[derive(Clone, Copy, Debug, Default)]
struct Hands {
    /// Holds on to the catapult.
    on_catapult: bool,
    /// Seconds for which the fire button has filled the power.
    filled: Option<f32>,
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

/// A stone in the catapult or in the air.
#[derive(Clone, Copy, Debug)]
struct Stone {
    owner: Owner,
    id: u32,
    landing: Landing,
    left: f32,
    /// Has not left yet, so it is gone if the catapult breaks.
    waits: bool,
}

/// All tools of both sides in one fight.
pub struct Tools {
    yards: [Yard; 2],
    hands: [Hands; 2],
    catapults: [Catapult; 2],
    planes: [Option<Plane>; 2],
    stones: Vec<Stone>,
    jobs: Vec<Job>,
    animals: Pack,
    /// Seconds until each side has its pile of planks again.
    no_pile: [f32; 2],
    seed: u32,
    next_id: u32,
    orders: Vec<Order>,
    events: Vec<Event>,
}

impl Tools {
    /// `yards` are yours and the neighbour's, as by [`Owner::index`]. The same `seed` gives the
    /// same fight.
    #[must_use]
    pub fn new(yards: [Yard; 2], seed: u32) -> Self {
        Self {
            yards,
            hands: [Hands {
                planks: MOST_PLANKS,
                ..Hands::default()
            }; 2],
            catapults: Owner::BOTH.map(|o| Catapult::new(o, yards[o.index()].catapult)),
            planes: [None; 2],
            stones: Vec::new(),
            jobs: Vec::new(),
            animals: Pack::default(),
            no_pile: [0.0; 2],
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
        self.jobs.clear();
        self.jobs.extend_from_slice(jobs);
        self.jobs.extend(self.catapults.iter().filter_map(broken));
        self.fly_planes(world);
        self.run_animals(people, world);
        self.stones.retain_mut(|stone| {
            stone.left -= STEP;
            !over(stone.left)
        });
        for owner in Owner::BOTH {
            self.run_catapult(owner, world);
            let mut person = people[owner.index()];
            if self.animals.busy(owner, person.eye) {
                // Waves the bees away and lets go of everything.
                person.down = true;
            }
            let person = &person;
            self.use_key(owner, person);
            self.fire(owner, person, people, world);
            let offer = self.offer_at(owner, person);
            let marks = person.intent.tool != Tool::Rocks && !person.down;
            let hands = &mut self.hands[owner.index()];
            hands.fired = person.intent.fire;
            hands.acted = person.intent.act;
            hands.offer = offer;
            hands.can_mark = marks && mark(owner, person, world).is_some();
        }
    }

    /// Tells the machines that something landed.
    pub fn hit(&mut self, load: Load, at: Vec3) {
        self.animals.hit(load, at, &mut self.events);
        for i in 0..self.catapults.len() {
            let machine = &mut self.catapults[i];
            let near = machine.middle().distance(at) <= load.reach();
            if !near || machine.state == CatapultState::Broken {
                continue;
            }
            let (owner, place) = (machine.owner, machine.middle());
            machine.health = machine.health.saturating_sub(load.harm());
            if machine.health > 0 {
                self.events.push(Event::MachineHit { owner, at: place });
                continue;
            }
            self.break_machine(owner);
            self.events.push(Event::MachineBroke { owner, at: place });
        }
    }

    fn break_machine(&mut self, owner: Owner) {
        let machine = &mut self.catapults[owner.index()];
        machine.state = CatapultState::Broken;
        machine.power = 0.0;
        self.stones.retain(|s| s.owner != owner || !s.waits);
        self.let_go(owner);
    }

    /// Sends every animal home that is within `radius` metres of a place, with water for example.
    pub fn scare(&mut self, at: Vec3, radius: f32) {
        self.animals.scare(at, radius, &mut self.events);
    }

    /// A room is about to fall. Animals that dig or eat within `radius` metres go home in time.
    pub fn run_clear(&mut self, at: Vec3, radius: f32) {
        self.animals.run_clear(at, radius);
    }

    /// The animals that this person has let go, until they are home again.
    #[must_use]
    pub fn animals(&self, owner: Owner) -> Option<&Animals> {
        self.animals.of(owner)
    }

    /// Seconds until these animals of a person have rested. They can go out at 0 if no others are
    /// out.
    #[must_use]
    pub fn animals_rest(&self, owner: Owner, kind: AnimalKind) -> f32 {
        self.animals.wait(owner, kind)
    }

    /// Whether bees keep this person's hands busy.
    #[must_use]
    pub fn stung(&self, owner: Owner, eye: Vec3) -> bool {
        self.animals.busy(owner, eye)
    }

    /// Whether the pile of planks is there. The dog may have it.
    #[must_use]
    pub fn has_pile(&self, owner: Owner) -> bool {
        over(self.no_pile[owner.index()])
    }

    fn run_animals(&mut self, people: &[Person; 2], world: &impl World) {
        for wait in &mut self.no_pile {
            *wait = (*wait - STEP).max(0.0);
        }
        let mut taken = Vec::new();
        let mut turn = Turn {
            people,
            world,
            orders: &mut self.orders,
            events: &mut self.events,
        };
        self.animals
            .step(&mut turn, |side, loot, what| taken.push((side, loot, what)));
        for (side, loot, what) in taken {
            let back = matches!(what, Moment::Drops(_));
            match loot {
                Loot::Planks => {
                    self.no_pile[side.index()] = if back { 0.0 } else { NEW_PLANKS };
                }
                Loot::Part(_) if back => {
                    // Its owner may have made a new part already.
                    if self.catapult(side).state == CatapultState::Broken {
                        self.fix_machine(side);
                    }
                }
                Loot::Part(_) => self.break_machine(side),
            }
        }
    }

    fn send_animals(
        &mut self,
        owner: Owner,
        kind: AnimalKind,
        people: &[Person; 2],
        world: &impl World,
    ) {
        let Some(mark) = mark(owner, &people[owner.index()], world) else {
            return self.refuse(owner, Refusal::NothingToMark);
        };
        let side = owner.other();
        let machine = self.catapult(side);
        let mut loot = Vec::new();
        if machine.state != CatapultState::Broken {
            loot.push((Loot::Part(0), machine.at));
        }
        if self.has_pile(side) {
            loot.push((Loot::Planks, self.pile(side)));
        }
        let id = self.new_id();
        let mut turn = Turn {
            people,
            world,
            orders: &mut self.orders,
            events: &mut self.events,
        };
        if let Err(why) = self.animals.send(owner, kind, id, mark, &loot, &mut turn) {
            self.refuse(owner, why);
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

    #[must_use]
    pub fn catapult(&self, owner: Owner) -> &Catapult {
        &self.catapults[owner.index()]
    }

    /// Whether this person holds on to the catapult.
    #[must_use]
    pub fn on_catapult(&self, owner: Owner) -> bool {
        self.hands[owner.index()].on_catapult
    }

    /// The plane that this person has called, until it is out of sight.
    #[must_use]
    pub fn plane(&self, owner: Owner) -> Option<&Plane> {
        self.planes[owner.index()].as_ref()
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
        let full = if hands.on_catapult {
            catapult::FILL
        } else {
            Rock::FILL
        };
        hands.filled.map(|t| (t / full).min(1.0))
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
            kind: ThreatKind::Catapult,
            at: s.landing.at,
            radius: Load::Stone.reach(),
            left: s.left,
        });
        let planes = self.planes.iter().flatten();
        let planes = planes
            .filter(|p| p.heard() && p.lands_in() > 0.0)
            .map(|p| Threat {
                id: p.id,
                kind: ThreatKind::Plane,
                at: p.at,
                radius: p.load.reach(),
                left: p.lands_in(),
            });
        stones
            .chain(planes)
            .filter(move |t| Owner::of_side(t.at.z) == side)
            .chain(self.animals.threats(side))
    }

    fn new_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    fn refuse(&mut self, owner: Owner, why: Refusal) {
        self.events.push(Event::Refused { owner, why });
    }

    fn let_go(&mut self, owner: Owner) {
        let hands = &mut self.hands[owner.index()];
        if hands.on_catapult {
            hands.on_catapult = false;
            hands.filled = None;
            self.events.push(Event::LetGo { owner });
            let machine = &mut self.catapults[owner.index()];
            if machine.state == CatapultState::Ready {
                machine.power = 0.0;
            }
        }
    }

    fn run_catapult(&mut self, owner: Owner, world: &impl World) {
        let machine = &mut self.catapults[owner.index()];
        let at = machine.middle();
        match machine.wait_on() {
            Some(Done::Shot) => {
                let (from, velocity) = (machine.muzzle(), machine.velocity());
                machine.power = 0.0;
                self.orders.push(Order::Launch {
                    load: Load::Stone,
                    owner,
                    at: from,
                    velocity,
                });
                self.events.push(Event::CatapultShot { owner, at });
                // A wall can have fallen since the wind-up.
                let landing = aim::landing_of(world, from, velocity, STONE);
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
    }

    fn fly_planes(&mut self, world: &impl World) {
        for slot in &mut self.planes {
            let Some(plane) = slot else { continue };
            let owner = plane.owner;
            let heard = plane.heard();
            if plane.fly() {
                plane.look_down(world);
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
            if plane.gone() {
                *slot = None;
            }
        }
    }

    /// What the use key does for a person now. The closest thing wins, but a room that is about
    /// to fall comes first, and then a repair that has begun.
    fn offer_at(&self, owner: Owner, person: &Person) -> Option<Use> {
        if person.down {
            return None;
        }
        if self.on_catapult(owner) {
            return Some(Use::LetGo);
        }
        let within = |at: Vec3, reach: f32| {
            let far = person.eye.distance(at);
            (far <= reach).then_some(far)
        };
        let jobs = self
            .jobs(owner)
            .filter_map(|job| Some((job.within(person)?, Use::Repair(*job))));
        let machine = self.catapult(owner);
        let hold = within(machine.middle(), HOLD_REACH)
            .filter(|_| machine.state != CatapultState::Broken)
            .map(|far| (far, Use::TakeHold));
        let pile = within(self.pile(owner), HOLD_REACH)
            .filter(|_| self.planks(owner) < MOST_PLANKS && self.has_pile(owner))
            .map(|far| (far, Use::TakePlanks));
        let begun = self.hands[owner.index()].work;
        // The smaller number comes first.
        let turn = |what: &Use| match what {
            Use::Repair(job) if job.kind == JobKind::Cracking => 0,
            Use::Repair(job) if begun.is_some_and(|work| work.is_on(job)) => 1,
            _ => 2,
        };
        jobs.chain(hold)
            .chain(pile)
            .min_by(|(a, x), (b, y)| turn(x).cmp(&turn(y)).then(a.total_cmp(b)))
            .map(|(_, what)| what)
    }

    fn use_key(&mut self, owner: Owner, person: &Person) {
        let i = owner.index();
        let far = person.eye.distance(self.catapults[i].middle()) > LET_GO_REACH;
        if person.down || far {
            self.let_go(owner);
        }
        let pressed = person.intent.act && !self.hands[i].acted;
        let offer = self.offer_at(owner, person).filter(|_| person.intent.act);
        let Some(Use::Repair(job)) = offer else {
            self.hands[i].work = None;
            match offer.filter(|_| pressed) {
                Some(Use::TakeHold) => {
                    self.hands[i].on_catapult = true;
                    self.hands[i].filled = None;
                    self.events.push(Event::TookHold { owner });
                }
                Some(Use::LetGo) => self.let_go(owner),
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
            JobKind::Machine => {
                self.fix_machine(owner);
                self.events.push(Event::MachineFixed { owner, at });
            }
        }
        // The simulation takes the job off its list only after this step.
        self.jobs.retain(|j| *j != job);
    }

    fn fix_machine(&mut self, owner: Owner) {
        let machine = &mut self.catapults[owner.index()];
        machine.health = Catapult::HEALTH;
        machine.state = CatapultState::Loading {
            left: Catapult::LOAD,
        };
    }

    fn fire(&mut self, owner: Owner, person: &Person, people: &[Person; 2], world: &impl World) {
        let intent = person.intent;
        if self.hands[owner.index()].tool != intent.tool {
            // Nobody can hold the catapult and something else.
            self.let_go(owner);
            self.hands[owner.index()].filled = None;
        }
        let hands = &mut self.hands[owner.index()];
        hands.pause = (hands.pause - STEP).max(0.0);
        hands.tool = intent.tool;
        // Both hands are busy.
        if person.down || hands.work.is_some() {
            hands.filled = None;
            return;
        }
        if hands.on_catapult {
            self.pull_catapult(owner, person, world);
        } else if intent.tool == Tool::Rocks {
            self.throw_rock(owner, person);
        } else if intent.fire && !hands.fired {
            match intent.tool {
                Tool::Animals(kind) => self.send_animals(owner, kind, people, world),
                _ => self.call(owner, person, world),
            }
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

    fn pull_catapult(&mut self, owner: Owner, person: &Person, world: &impl World) {
        let hands = &mut self.hands[owner.index()];
        let machine = &mut self.catapults[owner.index()];
        if machine.state != CatapultState::Ready {
            hands.filled = None;
            let pressed = person.intent.fire && !hands.fired;
            if pressed {
                self.refuse(owner, Refusal::Loading);
            }
            return;
        }
        machine.turn(person.intent.yaw);
        if person.intent.fire {
            let filled = hands.filled.unwrap_or(0.0) + STEP;
            hands.filled = Some(filled);
            machine.power = (filled / catapult::FILL).min(1.0);
            return;
        }
        if hands.filled.take().is_none() {
            return;
        }
        machine.state = CatapultState::WindingUp {
            left: Catapult::WIND_UP,
        };
        let (at, landing) = (
            machine.middle(),
            aim::landing_of(world, machine.muzzle(), machine.velocity(), STONE),
        );
        let id = self.new_id();
        self.stones.push(Stone {
            owner,
            id,
            landing,
            left: Catapult::WIND_UP + landing.seconds,
            waits: true,
        });
        self.events.push(Event::WindUp { owner, at });
    }

    fn call(&mut self, owner: Owner, person: &Person, world: &impl World) {
        if self.plane(owner).is_some() {
            return self.refuse(owner, Refusal::PlaneOnItsWay);
        }
        if person.coins < CALL_PRICE {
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
        self.orders.push(Order::Pay {
            owner,
            coins: CALL_PRICE,
        });
        self.planes[owner.index()] = Some(plane);
    }
}

/// The place on the other side of the fence that a person looks at.
fn mark(owner: Owner, person: &Person, world: &impl World) -> Option<Vec3> {
    let far = person.eye + person.intent.look() * MARK_REACH;
    world
        .ray(person.eye, far)
        .filter(|at| Owner::of_side(at.z) != owner)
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

/// A number that looks random. The same input gives the same number on every computer.
fn scramble(seed: u32, n: u32) -> u32 {
    let mut h = seed ^ n.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}
