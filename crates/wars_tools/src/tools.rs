use glam::Vec3;
use wars_core::{BurstKind, Owner, Parcel, Who};

use crate::{
    Animal, Attack, Body, Cargo, Catapult, CatapultState, Context, Control, Cooking, Cue, Effect,
    Event, Flyer, Gadget, Goods, HOLD_REACH, Haul, Input, Item, Job, JobKind, Kit, Load, Loot,
    Lying, MACHINES, MOST_CARRIED, MOST_PLANKS, Model, Mover, Moving, Order, Paint, Part, Person,
    Pile, Plane, Reach, Readiness, Refusal, SHIELDS, STEP, Sent, Size, Solid, Storm, Supply,
    Threat, Tool, Tuning, Use, Way,
    aim::{self, Landing},
    attack::Attacks,
    auto::Dice,
    calls::Vehicle,
    catapult::{Done, LET_GO_REACH},
    clouds::{Cloud, Clouds},
    defence::rolls,
    gadget, over,
    repair::{Progress, Work},
    scramble,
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

    /// Everything in the air now. What has come to rest does not count.
    fn flying(&self) -> Vec<Flyer> {
        Vec::new()
    }
}

/// A piece of a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub at: Vec3,
    /// Level direction out of the house.
    pub out: Vec3,
}

/// Paint in the eyes keeps the hands busy for this long, in seconds.
const BLIND: f32 = 2.0;
/// Water washes paint off that is this much farther away than it reaches, in metres.
const WASHES: f32 = 0.6;

/// Seconds until there are new planks after somebody stole the pile.
const NEW_PLANKS: f32 = 45.0;

/// How much faster a repair goes after a good sausage. It takes 40% less time.
const HELPS: f32 = 1.0 / 0.6;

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
struct Slot {
    owner: Owner,
    item: Item,
    tuning: Tuning,
    gadget: Box<dyn Gadget>,
    body: Option<Body>,
    /// Where the machine stands, while something pulls it away.
    pulled: Option<Vec3>,
    /// Who uses it now.
    used: Option<Who>,
}

/// What one person is doing.
#[derive(Clone, Copy, Debug, Default)]
struct Hands {
    /// The machine that this person holds on to.
    holds: Option<Item>,
    /// What is in both arms.
    hauls: Option<Haul>,
    /// The fire button threw that, and is still down.
    spent: bool,
    /// Seconds for which something else keeps the hands busy.
    tied: f32,
    /// Seconds for which music keeps the feet busy.
    dances: f32,
    /// Smoke hides this person.
    hidden: bool,
    /// Seconds for which the fire button has filled the power.
    filled: Option<f32>,
    /// Seconds until the next rock can be thrown.
    pause: f32,
    tool: Tool,
    fired: bool,
    acted: bool,
    planks: u32,
    /// What they carry to machines, by [`Supply::index`].
    carried: [u32; 3],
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

/// What the tools see of each other in one step.
struct Around {
    solids: Vec<(u32, Solid)>,
    traffic: Vec<Vehicle>,
    bodies: Vec<Body>,
    attacks: [Vec<Attack>; 2],
    /// By the side that they go against.
    movers: [Vec<Mover>; 2],
    /// By the side where it lies.
    goods: [Vec<(Goods, Vec3)>; 2],
}

/// All tools of both sides in one fight.
pub struct Tools {
    kits: [Kit; 2],
    yards: [Yard; 2],
    /// By [`Who::index`].
    hands: [Hands; Who::ALL.len()],
    catapults: [Catapult; 2],
    planes: [Option<Plane>; 2],
    /// Planes that have done their work and fly away.
    leaving: Vec<Plane>,
    stones: Vec<Stone>,
    slots: Vec<Slot>,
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
    /// Gas, acid and more that stays where a weapon went off.
    clouds: Clouds,
    /// What flies between the gardens.
    attacks: Attacks,
    /// What somebody swings and will roll over the other lawn, by the [`Owner::index`] of theirs.
    swings: [Option<Attack>; 2],
    /// The paint of each person on the other house, by [`Owner::index`].
    paints: [Option<Paint>; 2],
    /// Where balloons burst since the last step.
    splats: Vec<Vec3>,
    /// Seconds for which each side is quick after a good sausage.
    fed: [f32; 2],
    /// Coins for what the car of each side brought home.
    sold: [u32; 2],
    jobs: Vec<Job>,
    seed: u32,
    next_id: u32,
    orders: Vec<Order>,
    events: Vec<Event>,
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
                    used: None,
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
            clouds: Clouds::default(),
            attacks: Attacks::default(),
            swings: [None, None],
            paints: [None, None],
            splats: Vec::new(),
            fed: [0.0; 2],
            sold: [0; 2],
            kits,
            yards,
            hands: [Hands {
                planks: MOST_PLANKS,
                ..Hands::default()
            }; Who::ALL.len()],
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
        self.step_with(people, &[], jobs, world);
    }

    /// The same with those of your family who help you, by the number of [`Who::family`]. They use
    /// what you have brought: your tools, your machines and your coins.
    pub fn step_with(
        &mut self,
        people: &[Person; 2],
        family: &[Person],
        jobs: &[Job],
        world: &impl World,
    ) {
        let crew: Vec<_> = Who::ALL
            .into_iter()
            .zip(people.iter().chain(family))
            .collect();
        self.orders.clear();
        self.events.clear();
        self.drop_lost();
        self.attacks.follow(&world.flying(), world);
        self.splash(&crew, world);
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
            self.grow(owner, world);
            for &(who, person) in crew.iter().filter(|one| one.0.side() == owner) {
                self.pick_up(who, person);
                self.use_key(who, person, world);
                self.fire(who, person, world);
            }
        }
        for owner in Owner::BOTH {
            let mut places = std::mem::take(&mut self.places[owner.index()]);
            places.clear();
            places.extend(self.holdable(owner).map(|(_, at)| at));
            self.places[owner.index()] = places;
        }
        self.find_loot();
        self.run_all(&crew, world);
        self.clouds.step(&crew, &mut self.orders, &mut self.effects);
        self.apply_effects();
        self.carry_on(&crew, world);
        for &(who, person) in &crew {
            let owner = who.side();
            let offer = self.offer_at(who, person, world);
            let kit = self.kit(owner);
            let tool = person.intent.tool;
            let marks = tool.marks() && kit.can_hold(tool) && !person.down;
            let hands = &mut self.hands[who.index()];
            hands.fired = person.intent.fire;
            hands.acted = person.intent.act;
            hands.offer = offer;
            let anywhere = matches!(tool, Tool::Item(item) if !item.needs_mark());
            hands.can_mark = marks && (anywhere || mark(owner, person, world).is_some());
            hands.tied = (hands.tied - STEP).max(0.0);
            hands.dances = (hands.dances - STEP).max(0.0);
            hands.hidden = self.clouds.hides(person);
        }
        for owner in Owner::BOTH {
            self.swings[owner.index()] = self.slots.iter().find_map(|slot| {
                let who = slot.used.filter(|who| who.side() == owner)?;
                let (_, person) = crew.iter().find(|one| one.0 == who)?;
                let (flyer, wait) = slot.gadget.swings(owner, person)?;
                let attack = Attack::new(flyer, world);
                let left = attack.left + wait;
                Some(Attack { left, ..attack })
            });
        }
        for left in self.no_pile.iter_mut().chain(&mut self.fed) {
            *left = (*left - STEP).max(0.0);
        }
    }

    /// Paint reaches the eyes of a person, or a house. Then it lasts for a while.
    fn splash(&mut self, crew: &[(Who, &Person)], world: &impl World) {
        /// From the middle line of a person, in metres.
        const TOUCHES: f32 = 0.8;
        for at in std::mem::take(&mut self.splats) {
            let hit = crew.iter().find(|(_, person)| {
                let eye = person.eye;
                let nearest = eye.with_y(at.y.clamp(eye.y - Person::EYES, eye.y));
                nearest.distance(at) < TOUCHES
            });
            if let Some(&(who, _)) = hit {
                self.let_go(who);
                self.drop_haul(who);
                let hands = &mut self.hands[who.index()];
                hands.tied = hands.tied.max(BLIND);
                self.events.push(Event::Painted {
                    who,
                    at,
                    seconds: BLIND,
                });
                continue;
            }
            let foe = Owner::of_side(at.z);
            if let Some(paint) = Paint::new(world, foe, at) {
                self.paints[foe.other().index()] = Some(paint);
                let owner = foe.other();
                self.events.push(Event::Splashed { owner, at });
            }
        }
        for owner in Owner::BOTH {
            let Some(mut paint) = self.paints[owner.index()].take() else {
                continue;
            };
            let kit = self.kit(owner);
            let machines = kit.items().filter(|item| {
                let shoots = item.way() == Way::Machine && item.control() != Control::Aimed;
                let full = self.is_on(owner, *item) || self.stored(owner, *item) > 0;
                shoots && full && self.readiness(owner, *item) != Readiness::Broken
            });
            if paint.lasts(world, owner.other(), machines) {
                self.paints[owner.index()] = Some(paint);
            }
        }
    }

    /// The paint of this person on the other house.
    #[must_use]
    pub fn paint(&self, owner: Owner) -> Option<&Paint> {
        self.paints[owner.index()].as_ref()
    }

    /// What flies and is about to hit this side, the most urgent first.
    #[must_use]
    pub fn attacks(&self, side: Owner) -> Vec<Attack> {
        self.attacks.against(side)
    }

    /// The sign for the right moment to click, for what this person has in the hand.
    #[must_use]
    pub fn cue(&self, who: impl Into<Who>) -> Option<Cue> {
        let who = who.into();
        let mut slots = self.slots.iter();
        // Whoever stands at the barbecue needs no tool in the hand.
        let cooks = self.offer(who) == Some(Use::Cook(Cooking::TakeOff));
        let slot = slots.find(|slot| match cooks {
            true => slot.owner == who.side() && slot.item == Item::Barbecue,
            false => slot.used == Some(who),
        });
        slot?.gadget.cue()
    }

    /// What finds its own way against this side now: what drives, hops, runs or steers itself, and a
    /// ball that rolls on its lawn.
    #[must_use]
    pub fn movers(&self, side: Owner) -> Vec<Mover> {
        let mut all = Vec::new();
        for slot in &self.slots {
            slot.gadget.movers(&mut all);
        }
        let balls = self.attacks.flyers();
        let balls = balls.filter(|one| rolls(one.load, one.at, side));
        all.extend(balls.map(|one| Mover {
            id: one.id,
            what: Moving::Thing(one.load),
            owner: one.owner,
            at: one.at,
            velocity: one.velocity.with_y(0.0),
            runs: true,
        }));
        all.retain(|one| one.owner != side);
        all
    }

    /// The cardboard house on this side, while it stands: where the other side attacks it.
    #[must_use]
    pub fn decoy(&self, side: Owner) -> Option<Vec3> {
        let mut slots = self.slots.iter().filter(|slot| slot.owner == side);
        slots.find_map(|slot| slot.gadget.decoy())
    }

    /// Where a tool of this person lies or stands on the lawn, such as the rug.
    #[must_use]
    pub fn lies(&self, owner: Owner, item: Item) -> Option<Vec3> {
        self.slot(owner, item)?.gadget.lies()
    }

    /// How many things this person has in the net.
    #[must_use]
    pub fn caught(&self, owner: Owner) -> usize {
        let net = self.slot(owner, Item::ButterflyNet);
        net.map_or(0, |net| net.gadget.holds())
    }

    /// Tells the tools that the thing with this number flew against a box, see [`Self::bumped`]. A
    /// shield gets coins for it.
    pub fn shielded(&mut self, solid: u32, id: u32) {
        let Some(slot) = self.slots.get(solid as usize) else {
            return;
        };
        let load = self.attacks.load(id);
        let shield = slot.item.way() == Way::Shield && load.is_some_and(|load| !load.ploughs());
        let holds = shield || slot.item == Item::CardboardHouse;
        if holds {
            self.stopped(slot.owner, id, false);
        }
    }

    /// Tells the tools that the leaf blower of this person sent something back.
    pub fn blown_back(&mut self, owner: Owner, id: u32) {
        self.stopped(owner, id, false);
    }

    fn stopped(&mut self, owner: Owner, id: u32, perfect: bool) {
        let paid = self.attacks.stopped(owner, id, perfect);
        self.events.extend(paid);
    }

    /// The bowling ball that somebody on the other side swings now, as it would fly at full power. It
    /// has no number yet.
    #[must_use]
    pub fn swing(&self, side: Owner) -> Option<Attack> {
        self.swings[side.other().index()]
    }

    /// The coins that a side has got from its tools in this fight: for blocks, and for what its car
    /// brought home.
    #[must_use]
    pub fn earned(&self, owner: Owner) -> u32 {
        self.attacks.coins[owner.index()] + self.sold[owner.index()]
    }

    /// Everything on this side that a car can take.
    fn goods(&self, side: Owner) -> Vec<(Goods, Vec3)> {
        let lying = self.stocks[side.index()].at_rest();
        let lying = lying.map(|one| (Goods::Supply(one.supply), one.at));
        let pile = self.has_pile(side);
        let pile = pile.then(|| (Goods::Planks, self.pile(side)));
        lying.chain(pile).collect()
    }

    /// The car of a person puts something down.
    fn bring(&mut self, to: Owner, goods: Goods, at: Vec3, home: bool) {
        /// Coins for what nobody needs.
        const PRICE: u32 = 10;
        let mine = to.index();
        let side = Owner::of_side(at.z).index();
        match goods {
            Goods::Supply(supply) if !home || self.stocks[mine].wants(supply) => {
                self.stocks[side].put(supply, at);
            }
            Goods::Planks if !home => self.no_pile[to.other().index()] = 0.0,
            Goods::Planks if self.hands[mine].planks < MOST_PLANKS => {
                self.hands[mine].planks = MOST_PLANKS;
                self.events.push(Event::TookPlanks { owner: to });
            }
            _ => {
                self.sold[mine] += PRICE;
                self.events.push(Event::Sold {
                    owner: to,
                    at,
                    coins: PRICE,
                });
            }
        }
    }

    /// Whether this person steers the remote-controlled car, and so does not walk.
    #[must_use]
    pub fn drives(&self, who: impl Into<Who>) -> bool {
        let who = who.into();
        let mut slots = self.slots.iter();
        slots.any(|slot| slot.used == Some(who) && slot.gadget.drives())
    }

    /// Where something is that this person has sent out, such as the remote-controlled car.
    #[must_use]
    pub fn out(&self, owner: Owner, item: Item) -> Option<Sent> {
        self.slot(owner, item)?.gadget.out()
    }

    /// Where a sausage of this person cooks, and how close it is to golden.
    #[must_use]
    pub fn cooks(&self, owner: Owner) -> Option<(Vec3, Cue)> {
        let gadget = &self.slot(owner, Item::Barbecue)?.gadget;
        Some((gadget.lies()?, gadget.cue()?))
    }

    /// Whether music makes this person dance.
    #[must_use]
    pub fn dances(&self, who: impl Into<Who>) -> bool {
        self.hands[who.into().index()].dances > 0.0
    }

    /// Whether smoke hides this person, so that nobody can aim at them.
    #[must_use]
    pub fn hidden(&self, who: impl Into<Who>) -> bool {
        self.hands[who.into().index()].hidden
    }

    /// Seconds for which this side is still quick after a good sausage.
    #[must_use]
    pub fn fed(&self, owner: Owner) -> f32 {
        self.fed[owner.index()]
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
    fn run_all(&mut self, crew: &[(Who, &Person)], world: &impl World) {
        self.dice.decoys = Owner::BOTH.map(|owner| self.decoy(owner));
        let vehicles = self.slots.iter().filter_map(|slot| slot.gadget.vehicle());
        let around = Around {
            solids: self.solids().collect(),
            traffic: vehicles.collect(),
            bodies: self.bodies().copied().collect(),
            attacks: Owner::BOTH.map(|owner| self.attacks.against(owner)),
            movers: Owner::BOTH.map(|owner| self.movers(owner)),
            goods: Owner::BOTH.map(|owner| self.goods(owner)),
        };
        for slot in 0..self.slots.len() {
            self.run(slot, crew, world, &around);
        }
    }

    fn run(&mut self, index: usize, crew: &[(Who, &Person)], world: &impl World, around: &Around) {
        let user = self.user_of(index, crew);
        let clouded = self.clouded(index);
        let slot = &mut self.slots[index];
        let owner = slot.owner;
        if slot.used.is_some() && slot.used != user {
            slot.gadget.let_go();
        }
        slot.used = user;
        let used = user.is_some();
        let user = user.unwrap_or(owner.into());
        let person = crew[user.index()].1;
        let input = Input {
            person,
            foe: crew[owner.other().index()].1,
            hidden: self.hands[owner.other().index()].hidden,
            loot: &self.loot,
            used,
            fire: used && person.intent.fire,
            pressed: used && person.intent.fire && !self.hands[user.index()].fired,
        };
        let mut cx = Context {
            owner,
            world,
            solids: &around.solids,
            traffic: &around.traffic,
            clouded,
            bodies: &around.bodies,
            body: slot.body.as_mut(),
            pulled: slot.pulled.is_some(),
            tuning: slot.tuning,
            foe_plane: self.planes[owner.other().index()]
                .as_ref()
                .filter(|plane| plane.close() && plane.left > 0.0)
                .map(|plane| plane.position(1.0)),
            attacks: &around.attacks[owner.index()],
            movers: &around.movers[owner.index()],
            goods: &around.goods[owner.other().index()],
            paint: &mut self.paints[owner.index()],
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

    /// Whether another tool of the same side has a cloud over the other house, where only one fits.
    fn clouded(&self, index: usize) -> bool {
        let owner = self.slots[index].owner;
        let mut others = self.slots.iter().enumerate();
        others.any(|(i, slot)| i != index && slot.owner == owner && slot.gadget.storm().is_some())
    }

    /// Who uses a tool now. There is only one of each, so somebody who fires keeps it until they let
    /// go of the button, and then you come before those who help you.
    fn user_of(&self, index: usize, crew: &[(Who, &Person)]) -> Option<Who> {
        let slot = &self.slots[index];
        let has = |one: &&(Who, &Person)| {
            let (who, person) = **one;
            let hands = &self.hands[who.index()];
            let chosen = match hands.holds {
                Some(item) => item == slot.item,
                None => slot.body.is_none() && person.intent.tool == Tool::Item(slot.item),
            };
            who.side() == slot.owner && chosen && !person.down && !hands.busy()
        };
        let turn = |one: &&(Who, &Person)| match one.1.intent.fire {
            true if slot.used == Some(one.0) => 0,
            true => 1,
            false => 2,
        };
        crew.iter().filter(has).min_by_key(turn).map(|one| one.0)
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
            Effect::Dance { owner, seconds } => {
                self.apply(Effect::Tie { owner, seconds });
                let hands = &mut self.hands[owner.index()];
                hands.dances = hands.dances.max(seconds);
            }
            Effect::Feed { owner, seconds } => self.fed[owner.index()] = seconds,
            Effect::Grab { from, goods, at } => match goods {
                Goods::Supply(supply) => self.stocks[from.index()].grab(supply, at),
                Goods::Planks => self.no_pile[from.index()] = NEW_PLANKS,
            },
            Effect::Bring {
                to,
                goods,
                at,
                home,
            } => self.bring(to, goods, at, home),
            Effect::Singe { from, to, reach } => self.harm_if(1, |_, item, middle| {
                item.way() == Way::Machine && beside(from, to, middle) <= reach
            }),
            Effect::Wear { owner, item } => {
                self.harm_if(1, |whose, one, _| (whose, one) == (owner, item));
                let mut slots = self.slots.iter_mut();
                if let Some(slot) = slots.find(|slot| (slot.owner, slot.item) == (owner, item)) {
                    slot.gadget.burnt();
                }
            }
            Effect::ScarePlane { owner } => {
                if let Some(plane) = &mut self.planes[owner.index()]
                    && plane.drop_now()
                {
                    let (at, size) = (plane.position(1.0), plane.load.size());
                    let paid = self.attacks.pay(owner.other(), size, false, at);
                    self.events.push(paid);
                }
            }
            Effect::Stopped { owner, id, perfect } => self.stopped(owner, id, perfect),
            Effect::Meet {
                owner,
                id,
                fate,
                perfect,
            } => {
                let movers = self.movers(owner);
                let Some(one) = movers.into_iter().find(|one| one.id == id) else {
                    return;
                };
                if self.slots.iter_mut().any(|slot| slot.gadget.meet(id, fate)) {
                    let paid = self.attacks.met(owner, (id, one.size()), perfect, one.at);
                    self.events.extend(paid);
                }
            }
            Effect::Bump {
                owner,
                item,
                load,
                id,
                at,
            } => {
                let mut slots = self.slots.iter_mut();
                let slot = slots.find(|slot| slot.owner == owner && slot.item == item);
                if let Some(slot) = slot {
                    slot.gadget.bumped(load, None);
                    let paid = self.attacks.met(owner, (id, load.size()), false, at);
                    self.events.extend(paid);
                }
            }
            Effect::SentLightBack { owner, at } => {
                let paid = self.attacks.pay(owner, Size::Medium, false, at);
                self.events.push(paid);
            }
            Effect::Wash { owner, at, reach } => {
                let theirs = &mut self.paints[owner.other().index()];
                theirs.take_if(|paint| paint.at.distance(at) < reach + WASHES);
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
            Effect::Leave { kind, at } => self.clouds.add(kind, at),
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

    /// The storms that somebody ordered and that are there now, at most one for each side.
    pub fn storms(&self) -> impl Iterator<Item = Storm> + '_ {
        self.slots.iter().filter_map(|slot| slot.gadget.storm())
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

    /// Tells the tools that something went off.
    pub fn went_off(&mut self, kind: BurstKind, at: Vec3) {
        let blast = kind.blast();
        self.harm(at, blast.reach, blast.harm);
        self.clouds.went_off(kind, at);
        if kind == BurstKind::Paint {
            self.splats.push(at);
        }
    }

    /// Gas, acid and more that stays where a weapon went off.
    #[must_use]
    pub fn clouds(&self) -> &[Cloud] {
        self.clouds.all()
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
        for who in Who::ALL {
            if who.side() == owner && self.holds(who) == Some(item) {
                self.let_go(who);
            }
        }
    }

    /// Damages every machine that is close to a place.
    fn harm(&mut self, at: Vec3, reach: f32, harm: u32) {
        self.harm_if(harm, |_, _, middle| middle.distance(at) <= reach);
    }

    /// Damages everything that `reaches` picks by its owner, its item and its middle.
    fn harm_if(&mut self, harm: u32, reaches: impl Fn(Owner, Item, Vec3) -> bool) {
        for i in 0..self.catapults.len() {
            let machine = &mut self.catapults[i];
            let there = self.kits[machine.owner.index()].has(Item::Catapult);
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
            if !near || body.away || body.broken() {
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
    pub fn carries(&self, who: impl Into<Who>, supply: Supply) -> u32 {
        self.hands[who.into().index()].carried[supply.index()]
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
    pub fn holds(&self, who: impl Into<Who>) -> Option<Item> {
        self.hands[who.into().index()].holds
    }

    /// Whether somebody on this side holds on to a machine.
    fn is_held(&self, owner: Owner, item: Item) -> bool {
        let mut side = Who::ALL.into_iter().filter(|who| who.side() == owner);
        side.any(|who| self.holds(who) == Some(item))
    }

    /// Who uses a tool now, or has it in the hand.
    #[must_use]
    pub fn user(&self, owner: Owner, item: Item) -> Option<Who> {
        self.slot(owner, item)?.used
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
    pub fn stand(&self, who: impl Into<Who>) -> Option<Vec3> {
        let who = who.into();
        match self.holds(who)? {
            item if item.way() == Way::Shield => None,
            item => self.body(who.side(), item).map(Body::stand),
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
        out.extend(self.paints.iter().flatten().map(Paint::part));
    }

    /// What an item is doing, for the display.
    #[must_use]
    pub fn readiness(&self, owner: Owner, item: Item) -> Readiness {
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
        if item.storm().is_some()
            && let Some(other) = Item::ALL.iter().copied().find(|other| {
                let slot = self.slot(owner, *other).filter(|_| *other != item);
                slot.is_some_and(|slot| slot.gadget.storm().is_some())
            })
        {
            // Only one cloud fits over a house.
            return match self.readiness(owner, other) {
                Readiness::Waiting(left) => Readiness::Waiting(left),
                _ => Readiness::Waiting(1.0),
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
    pub fn tied(&self, who: impl Into<Who>) -> bool {
        self.hands[who.into().index()].tied > 0.0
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
        catapult.into_iter().chain(others)
    }

    /// Where the middles of the machines of this person are that stand there and work.
    pub fn machines(&self, owner: Owner) -> impl Iterator<Item = Vec3> {
        let there = self.holdable(owner);
        there
            .filter(|(item, _)| item.way() == Way::Machine)
            .map(|(_, at)| at)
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
            (body.on, body.loads, body.things) = (false, 0, Pile::default());
        }
        let idle = people.map(|person| Person {
            intent: crate::Intent::default(),
            ..person
        });
        for who in Who::ALL {
            self.drop_haul(who);
        }
        let crew: Vec<_> = Who::ALL.into_iter().zip(&idle).collect();
        self.run_all(&crew, world);
        for (slot, kept) in self.slots.iter_mut().zip(kept) {
            if let (Some(body), Some(kept)) = (&mut slot.body, kept) {
                (body.on, body.loads, body.things) = (kept.on, kept.loads, kept.things);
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
    pub fn can_mark(&self, who: impl Into<Who>) -> bool {
        self.hands[who.into().index()].can_mark
    }

    /// Power of the throw or shot while the fire button is down, from 0 to 1.
    #[must_use]
    pub fn power(&self, who: impl Into<Who>) -> Option<f32> {
        let who = who.into();
        let hands = &self.hands[who.index()];
        let mut slots = self.slots.iter();
        if let Some(slot) = slots.find(|slot| slot.used == Some(who)) {
            return slot.gadget.power();
        }
        hands.filled.map(|t| (t / Rock::FILL).min(1.0))
    }

    #[must_use]
    pub fn planks(&self, who: impl Into<Who>) -> u32 {
        self.hands[who.into().index()].planks
    }

    /// Where the pile of planks lies.
    #[must_use]
    pub fn pile(&self, owner: Owner) -> Vec3 {
        self.yards[owner.index()].planks
    }

    /// The tool that this person has chosen. `None` for rocks.
    #[must_use]
    pub fn chosen(&self, who: impl Into<Who>) -> Option<Item> {
        match self.hands[who.into().index()].tool {
            Tool::Item(item) => Some(item),
            Tool::Rocks => None,
        }
    }

    /// What the use key would do now, for a sign on the screen.
    #[must_use]
    pub fn offer(&self, who: impl Into<Who>) -> Option<Use> {
        self.hands[who.into().index()].offer
    }

    /// Share of the present repair that is done, from 0 to 1.
    #[must_use]
    pub fn work(&self, who: impl Into<Who>) -> Option<f32> {
        self.hands[who.into().index()]
            .work
            .as_ref()
            .map(Work::share)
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

    /// Nobody needs to know why somebody who helps did not do something.
    fn refuse(&mut self, who: Who, why: Refusal) {
        if who.is_main() {
            let owner = who.side();
            self.events.push(Event::Refused { owner, why });
        }
    }

    /// Lets somebody else take over what this person holds.
    pub fn hand_over(&mut self, who: impl Into<Who>) {
        self.let_go(who);
    }

    fn let_go(&mut self, who: impl Into<Who>) {
        let who = who.into();
        let owner = who.side();
        let hands = &mut self.hands[who.index()];
        let Some(item) = hands.holds.take() else {
            return;
        };
        hands.filled = None;
        self.events.push(Event::LetGo { owner, item });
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
            let foe = owner.other();
            let paint = self.paints[owner.index()].as_mut();
            let paint = paint.filter(|_| !self.dice.is_fixed(foe));
            let place = paint
                .and_then(|paint| paint.target(world, foe, Item::Catapult, (from, reach)))
                .or_else(|| self.dice.place(world, foe, from, reach));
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

    /// Lets new things for the machines turn up.
    fn grow(&mut self, owner: Owner, world: &impl World) {
        let dice = &mut self.dice;
        let yard = &self.yards[owner.index()];
        self.stocks[owner.index()].grow(yard, world, || dice.roll());
    }

    /// Picks up what lies beside a person.
    fn pick_up(&mut self, who: Who, person: &Person) {
        let owner = who.side();
        let carried = &mut self.hands[who.index()].carried;
        let full = carried.iter().sum::<u32>() >= MOST_CARRIED;
        if person.down || full || person.intent.leaves {
            return;
        }
        let found = self.stocks[owner.index()].pick_up(person.feet());
        if let Some(Lying { supply, at, .. }) = found {
            carried[supply.index()] += 1;
            self.events.push(Event::PickedUp { owner, supply, at });
        }
    }

    /// Puts everything that fits into a machine.
    fn load(&mut self, who: Who, item: Item) {
        let owner = who.side();
        let Some(supply) = item.supply() else { return };
        if self.carries(who, supply) == 0 {
            return self.refuse(who, Refusal::NothingToLoad(item));
        }
        let room = item.most_loads().saturating_sub(self.stored(owner, item));
        let carried = &mut self.hands[who.index()].carried[supply.index()];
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
    fn offer_at(&self, who: Who, person: &Person, world: &impl World) -> Option<Use> {
        let owner = who.side();
        if person.down || self.tied(who) {
            return None;
        }
        if let Some(item) = self.holds(who) {
            return Some(Use::LetGo(item));
        }
        if let Some(haul) = self.hauls(who) {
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
            .filter(|(item, _)| !self.is_held(owner, *item))
            .filter_map(|(item, at)| Some((within(at, HOLD_REACH)?, self.use_of(owner, item)?)));
        let pile = within(self.pile(owner), HOLD_REACH)
            .filter(|_| self.planks(who) < MOST_PLANKS && self.has_pile(owner))
            .map(|far| (far, Use::TakePlanks));
        // Those who help leave them alone.
        let lying = self.slots.iter();
        let lying = lying.filter(|slot| slot.owner == owner && who.is_main());
        let lying = lying.filter_map(|slot| {
            let (at, what) = slot.gadget.key(slot.item)?;
            Some((within(at, HOLD_REACH)?, what))
        });
        let begun = self.hands[who.index()].work;
        // The smaller number comes first.
        let turn = |what: &Use| match what {
            Use::Repair(job) if job.kind == JobKind::Cracking => 0,
            Use::Repair(job) if begun.is_some_and(|work| work.is_on(job)) => 1,
            // Somebody points at it, and everything else is only near.
            Use::Take(_) => 2,
            // With empty arms this only says what is missing. With full ones it is why they came, also
            // when a shield stands closer.
            Use::Load(item) if item.supply().is_none_or(|s| self.carries(who, s) == 0) => 5,
            Use::Load(_) | Use::Cook(Cooking::TakeOff) => 3,
            _ => 4,
        };
        jobs.chain(hold)
            .chain(pile)
            .chain(lying)
            .chain(self.offer_thing(owner, person, world))
            .min_by(|(a, x), (b, y)| turn(x).cmp(&turn(y)).then(a.total_cmp(b)))
            .map(|(_, what)| what)
    }

    fn use_key(&mut self, who: Who, person: &Person, world: &impl World) {
        let owner = who.side();
        let i = who.index();
        let held = self.holds(who);
        let place = self.holdable(owner).find(|(item, _)| Some(*item) == held);
        // A machine that broke or went away cannot be held.
        let near = place.is_some_and(|(_, at)| person.eye.distance(at) <= LET_GO_REACH);
        if person.down || !near {
            self.let_go(who);
        }
        if person.down {
            self.drop_haul(who);
        }
        let pressed = person.intent.act && !self.hands[i].acted;
        let offer = self
            .offer_at(who, person, world)
            .filter(|_| person.intent.act);
        let Some(Use::Repair(job)) = offer else {
            self.hands[i].work = None;
            match offer.filter(|_| pressed) {
                Some(Use::TakeHold(item)) => {
                    self.hands[i].holds = Some(item);
                    self.hands[i].filled = None;
                    self.events.push(Event::TookHold { owner, item });
                }
                Some(Use::LetGo(_)) => self.let_go(who),
                Some(Use::Load(item)) => self.load(who, item),
                Some(Use::SwitchOn(item)) => self.switch_on(owner, item),
                Some(Use::Take(thing)) => self.take(who, person, Cargo::Thing(thing), world),
                Some(Use::Put(item)) => self.put_in(who, item),
                Some(Use::PutDown) => {
                    self.put_down(who, person);
                }
                Some(Use::TakeUp(item)) => {
                    self.press_at(owner, item);
                    let at = person.eye;
                    self.events.push(Event::PutDown { owner, at });
                }
                Some(Use::Cook(_)) => self.press_at(owner, Item::Barbecue),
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
                self.refuse(who, Refusal::NoPlanks);
            }
            return;
        }
        let step = STEP * if self.fed(owner) > 0.0 { HELPS } else { 1.0 };
        match Work::go_on(&mut self.hands[i].work, job, step) {
            Progress::Nothing => {}
            Progress::Hammer => self.events.push(Event::Hammered { owner, at: job.at }),
            Progress::Done => self.finish(who, job),
        }
    }

    /// Somebody presses the use key where a tool lies or stands.
    fn press_at(&mut self, owner: Owner, item: Item) {
        let mut slots = self.slots.iter_mut();
        let slot = slots.find(|slot| slot.owner == owner && slot.item == item);
        if let Some(slot) = slot {
            slot.gadget.use_key();
        }
    }

    fn finish(&mut self, who: impl Into<Who>, job: Job) {
        let who = who.into();
        let owner = who.side();
        let at = job.at;
        match job.kind {
            JobKind::Hole => {
                self.hands[who.index()].planks -= 1;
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

    fn fire(&mut self, who: Who, person: &Person, world: &impl World) {
        let intent = person.intent;
        if self.hands[who.index()].tool != intent.tool {
            // Nobody can hold a machine and something else.
            self.let_go(who);
            self.hands[who.index()].filled = None;
        }
        let hands = &mut self.hands[who.index()];
        hands.pause = (hands.pause - STEP).max(0.0);
        hands.tool = intent.tool;
        if intent.fire && !hands.fired && hands.hauls.is_some() {
            return self.throw_haul(who, person);
        }
        // Both hands are busy.
        if person.down || hands.busy() {
            hands.filled = None;
            return;
        }
        let pressed = intent.fire && !hands.fired;
        match (hands.holds, intent.tool) {
            (None, Tool::Rocks) => self.throw_rock(who, person),
            (None, Tool::PLANE) if pressed && self.kit(who.side()).has(Item::Plane) => {
                self.call(who, person, world);
            }
            // The other tools have their own step.
            _ => {}
        }
    }

    fn throw_rock(&mut self, who: Who, person: &Person) {
        let owner = who.side();
        let hands = &mut self.hands[who.index()];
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
        self.events.push(Event::Threw { who, at });
    }

    fn call(&mut self, who: Who, person: &Person, world: &impl World) {
        let owner = who.side();
        if self.plane(owner).is_some() {
            return self.refuse(who, Refusal::PlaneOnItsWay);
        }
        let coins = self.price(owner, Item::Plane);
        if person.coins < coins {
            return self.refuse(who, Refusal::TooFewCoins);
        }
        let Some(mark) = mark(owner, person, world) else {
            return self.refuse(who, Refusal::NothingToMark);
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
