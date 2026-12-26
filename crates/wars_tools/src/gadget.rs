//! What a new tool must bring. [`Tools`](crate::Tools) does everything that all of them share:
//! which one is in the hand, holding a machine, what breaks it and how it is repaired.
//!
//! To add a tool:
//! 1. Add an [`Item`] and answer the questions there.
//! 2. Write a [`Gadget`] in the file of its group, and build it in [`build`].
//! 3. If it shows something new, add a [`Model`] and draw it in `wars_app/src/things.rs`.

use std::fmt::Debug;

use glam::Vec3;
use wars_core::Owner;

use crate::{
    Animal, Attack, Cannon, CloudKind, Cue, Event, Fate, Flyer, Goods, Item, Laser, Load, Moment,
    Mover, Order, Paint, Person, Pile, Refusal, Shield, Solid, Threat, Tuning, Use, World,
    animals::Animals,
    arms::first_met,
    auto::{Dice, Reach},
    calls::{Crane, Line, Pizza, Storm, Vehicle, WaterTruck, WeatherService},
    defence::{ButterflyNet, CardboardHouse, Rug, Trampoline},
    house::{Magnet, TennisMachine, Vacuum, Washer},
    support::{Barbecue, PartySpeaker, RemoteCar},
};

/// One tool of one person, for a whole fight.
pub trait Gadget: Debug + Send + Sync {
    /// Lets one step pass. This runs in every step, also when nobody uses the tool or its machine
    /// is broken.
    fn step(&mut self, input: &Input, cx: &mut Context);

    /// Something has landed. Machines are damaged already, so most tools need nothing here.
    fn landed(&mut self, _load: Load, _at: Vec3) {}

    /// Water comes down on everything within `reach` metres.
    fn splashed(&mut self, _at: Vec3, _reach: f32) {}

    /// A room of a house has lost its support and is about to fall.
    fn creaks(&mut self, _at: Vec3) {}

    /// The person has taken something else in the hand, let go of the machine, or fallen over.
    fn let_go(&mut self) {}

    /// The machine broke just now.
    fn broke(&mut self) {}

    /// The other side has a leaf blower on. `in_wind` says whether a place is in its wind, which
    /// blows along `look`.
    fn blown(&mut self, _in_wind: &dyn Fn(Vec3) -> bool, _look: Vec3) {}

    /// For the display.
    fn readiness(&self) -> Readiness {
        Readiness::Ready
    }

    /// Power of the shot while the fire button is down, from 0 to 1.
    fn power(&self) -> Option<f32> {
        None
    }

    /// What will roll over the other lawn if this person lets go at full power, and in how many
    /// seconds they can.
    fn swings(&self, _owner: Owner, _person: &Person) -> Option<(Flyer, f32)> {
        None
    }

    /// The sign for the right moment to click, while it is in the hand.
    fn cue(&self) -> Option<Cue> {
        None
    }

    /// How many things are in it, for a tool that catches.
    fn holds(&self) -> usize {
        0
    }

    /// What finds its own way to the other side because of this tool, for whoever wants to stop it.
    fn movers(&self, _out: &mut Vec<Mover>) {}

    /// Somebody has stopped one of them. Returns whether it was from this tool.
    fn meet(&mut self, _id: u32, _fate: Fate) -> bool {
        false
    }

    /// Where it lies or stands on the lawn, if the use key does something with it there.
    fn lies(&self) -> Option<Vec3> {
        None
    }

    /// What the use key does with it, and where. It takes it up if nothing else is said.
    fn key(&self, item: Item) -> Option<(Vec3, Use)> {
        Some((self.lies()?, Use::TakeUp(item)))
    }

    /// The person has pressed the use key there.
    fn use_key(&mut self) {}

    /// Whether the keys for walking steer it now, so that the person stands still.
    fn drives(&self) -> bool {
        false
    }

    /// Where something is that this person has sent out and must find again.
    fn out(&self) -> Option<Sent> {
        None
    }

    /// Where the other side attacks something that is not the house.
    fn decoy(&self) -> Option<Vec3> {
        None
    }

    /// A laser burns its box.
    fn burnt(&mut self) {}

    /// What is about to land, on either side.
    fn threats(&self, _out: &mut Vec<Threat>) {}

    /// A box that stops what the other side sends, such as a shield or a truck. A broken machine
    /// has none.
    fn solid(&self, _body: Option<&Body>) -> Option<Solid> {
        None
    }

    /// Something hit that box. A machine breaks when this takes its last health.
    fn bumped(&mut self, _load: Load, _body: Option<&mut Body>) {}

    /// What stands, flies or runs around because of this tool. `body` is its machine.
    fn show(&self, _body: Option<&Body>, _out: &mut Vec<Part>) {}

    /// A truck or crane that is on the road because of this tool.
    fn vehicle(&self) -> Option<Vehicle> {
        None
    }

    /// Animals that are out because of this tool.
    fn animals(&self, _out: &mut Vec<Animal>) {}

    /// Bad weather over the other house because of this tool.
    fn storm(&self) -> Option<Storm> {
        None
    }
}

/// Makes the tool for an item. The catapult and the plane are older than this, and [`Tools`]
/// runs them itself.
///
/// [`Tools`]: crate::Tools
pub(crate) fn build(item: Item, owner: Owner, tuning: Tuning) -> Option<Box<dyn Gadget>> {
    if let Some(kind) = item.storm() {
        return Some(Box::new(WeatherService::new(kind, item)));
    }
    match item {
        Item::Catapult | Item::Plane => None,
        // See above.
        Item::Storm | Item::Thundercloud | Item::Hail | Item::Cyclone => None,
        Item::Crane => Some(Box::new(Line::<Crane>::default())),
        Item::WaterTruck => Some(Box::new(Line::<WaterTruck>::default())),
        Item::Pizza => Some(Box::new(Line::<Pizza>::default())),
        Item::Gnomes
        | Item::BowlingBall
        | Item::PaintBalloon
        | Item::FryingPan
        | Item::Slingshot
        | Item::Fireworks
        | Item::Lawnmower
        | Item::Hose
        | Item::LeafBlower => crate::garden::build(item, owner),
        Item::Cannon => Some(Box::new(Cannon::new(tuning))),
        Item::Laser => Some(Box::new(Laser::new(owner, tuning))),
        Item::Mattress | Item::Mirror => Some(Box::new(Shield::new(item))),
        Item::Trampoline => Some(Box::new(Trampoline::default())),
        Item::ButterflyNet => Some(Box::new(ButterflyNet::new(owner, tuning.amount))),
        Item::Rug => Some(Box::new(Rug::default())),
        Item::CardboardHouse => Some(Box::new(CardboardHouse::default())),
        Item::Barbecue => Some(Box::new(Barbecue::default())),
        Item::RemoteCar => Some(Box::new(RemoteCar::new(owner))),
        Item::PartySpeaker => Some(Box::new(PartySpeaker::default())),
        Item::TennisMachine => Some(Box::new(TennisMachine::default())),
        Item::Vacuum => Some(Box::new(Vacuum::default())),
        Item::Washer => Some(Box::new(Washer::default())),
        Item::Magnet => Some(Box::new(Magnet::default())),
        Item::Moles | Item::Dog | Item::Goats | Item::Bees => {
            Some(Box::new(Animals::new(item, owner)))
        }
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
    /// Smoke hides them, so nothing can aim at them.
    pub hidden: bool,
    /// Everything in both gardens that can be stolen now.
    pub loot: &'a [Loot],
    /// It is in the hand, or the person holds on to the machine, and they have a hand free.
    pub used: bool,
    /// The fire button is down, or went down in this step. Both are false unless `used`.
    pub fire: bool,
    pub pressed: bool,
}

impl Input<'_> {
    /// Both people, for what hits whoever is in the way. `owner` is the one with this tool.
    pub fn both(&self, owner: Owner) -> [(Owner, &Person); 2] {
        [(owner, self.person), (owner.other(), self.foe)]
    }
}

/// Where a tool puts what it wants to happen.
pub struct Context<'a> {
    pub owner: Owner,
    pub world: &'a dyn World,
    /// Every box that stops things, on both sides, as it was before this step. See
    /// [`crate::Tools::solids`].
    pub solids: &'a [(u32, Solid)],
    /// Every truck and crane of both sides, as it was before this step.
    pub(crate) traffic: &'a [Vehicle],
    /// Another cloud of this side is over the other house already.
    pub(crate) clouded: bool,
    /// The machines and shields in both gardens, without the catapults, as they were before this
    /// step.
    pub bodies: &'a [Body],
    /// The machine, if the tool is one. Turn it with [`Body::turn`].
    pub body: Option<&'a mut Body>,
    /// A magnet holds the machine somewhere else, so it does nothing.
    pub pulled: bool,
    pub tuning: Tuning,
    /// Where the plane of the other side is, while it still has its load.
    pub foe_plane: Option<Vec3>,
    /// What flies and is about to hit this side, the most urgent first.
    pub attacks: &'a [Attack],
    /// What finds its own way against this side.
    pub movers: &'a [Mover],
    /// What lies ready on the other side for the machines there, and the pile of planks.
    pub goods: &'a [(Goods, Vec3)],
    /// The paint of this person on the other house.
    pub(crate) paint: &'a mut Option<Paint>,
    /// Where the machines of the other side stand that are not broken.
    pub foe_machines: &'a [Vec3],
    /// The same in every run of the same fight.
    pub seed: u32,
    pub(crate) next_id: &'a mut u32,
    pub(crate) dice: &'a mut Dice,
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
    /// This person has stopped something that flew, by the number of its [`crate::Flyer`].
    Stopped {
        owner: Owner,
        id: u32,
        perfect: bool,
    },
    /// This person has stopped a [`Mover`].
    Meet {
        owner: Owner,
        id: u32,
        fate: Fate,
        perfect: bool,
    },
    /// Something that finds its own way has run into the box of a tool of this person, instead of
    /// flying there in the simulation.
    Bump {
        owner: Owner,
        item: Item,
        load: Load,
        id: u32,
        at: Vec3,
    },
    /// The mirror of this person has turned a laser around.
    SentLightBack { owner: Owner, at: Vec3 },
    /// Water of this person takes the paint of the other side off.
    Wash { owner: Owner, at: Vec3, reach: f32 },
    /// Keeps the hands of a person busy, so that they cannot throw, aim, hold on or repair.
    Tie { owner: Owner, seconds: f32 },
    /// Music makes a person dance. That keeps their hands busy too.
    Dance { owner: Owner, seconds: f32 },
    /// Everybody on this side has eaten well, and is quick for a while.
    Feed { owner: Owner, seconds: f32 },
    /// The car takes something off the lawn of this side.
    Grab { from: Owner, goods: Goods, at: Vec3 },
    /// The car of this person puts something down. `home` says whether it is theirs now, or stays
    /// where it is.
    Bring {
        to: Owner,
        goods: Goods,
        at: Vec3,
        home: bool,
    },
    /// The plane of this person loses its load where it is now.
    ScarePlane { owner: Owner },
    /// The leaf blower of a person sends light things of the other side back.
    Wind {
        owner: Owner,
        from: Vec3,
        look: Vec3,
        reach: f32,
    },
    /// Takes one hit off every machine whose middle is within `reach` of a line.
    Singe { from: Vec3, to: Vec3, reach: f32 },
    /// Takes one hit off this thing of a person.
    Wear { owner: Owner, item: Item },
    /// Holds a machine of this person somewhere else, where nobody can use it. It is back at home
    /// in the first step without this.
    Pull { owner: Owner, item: Item, at: Vec3 },
    /// Takes the pile of planks, or a part of a machine, which breaks.
    Steal(Loot),
    /// Brings back what was stolen.
    GiveBack(Loot),
    /// Leaves a cloud or a puddle behind.
    Leave { kind: CloudKind, at: Vec3 },
    /// Water, or a mower, that sends all animals within `reach` metres home, bees included.
    Splash { at: Vec3, reach: f32 },
}

/// Something in a garden that can be stolen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loot {
    /// Whose it is.
    pub owner: Owner,
    /// The machine, or `None` for the pile of planks.
    pub item: Option<Item>,
    pub at: Vec3,
}

impl Context<'_> {
    /// A number for a [`Threat`] or another thing that lasts.
    pub fn new_id(&mut self) -> u32 {
        *self.next_id += 1;
        *self.next_id
    }

    /// A random place of the other house that still stands, for a machine that shoots from `from`.
    /// It goes for the paint of its owner first.
    pub fn target(&mut self, from: Vec3, reach: Reach) -> Option<Vec3> {
        let foe = self.owner.other();
        if !self.dice.is_fixed(foe)
            && let (Some(paint), Some(body)) = (self.paint.as_mut(), self.body.as_ref())
            && let Some(at) = paint.target(self.world, foe, body.item, (from, reach))
        {
            return Some(at);
        }
        self.dice.place(self.world, self.owner.other(), from, reach)
    }

    /// Where the cardboard house of `side` is in a straight way.
    pub fn cardboard(&self, side: Owner, way: [Vec3; 2]) -> Option<Vec3> {
        let solids = self.solids.iter().map(|(_, solid)| *solid);
        let theirs = solids.filter(|one| one.owner == side && one.item == Item::CardboardHouse);
        first_met(&theirs.collect::<Vec<_>>(), way[0], way[1]).map(|(_, at)| at)
    }

    /// The same for something that finds its own way and runs into it now, which hurts it.
    pub fn runs_into(
        &mut self,
        side: Owner,
        (id, load): (u32, Load),
        way: [Vec3; 2],
    ) -> Option<Vec3> {
        let at = self.cardboard(side, way)?;
        self.effects.push(Effect::Bump {
            owner: side,
            item: Item::CardboardHouse,
            load,
            id,
            at,
        });
        Some(at)
    }

    /// A new number from 0 to 1. It is the same in every run of the same fight.
    pub fn roll(&mut self) -> f32 {
        self.dice.roll()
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
    /// What is in it, for a machine that is [loaded](crate::Control::Loaded).
    pub loads: u32,
    /// Things from a house that go before that.
    pub things: Pile,
    /// Whether an [automatic](crate::Control::Automatic) machine was switched on.
    pub on: bool,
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
            loads: 0,
            things: Pile::default(),
            on: false,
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

    /// Everything that it can shoot.
    #[must_use]
    pub fn stored(&self) -> u32 {
        self.loads + self.things.count()
    }

    /// Whether it can work by itself now: it is whole and on.
    pub(crate) fn runs(&self) -> bool {
        self.on && !self.broken()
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

/// Something that a person has sent out and steers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sent {
    pub at: Vec3,
    pub yaw: f32,
    /// How many things it carries.
    pub cargo: usize,
}

/// What a tool is doing, for the display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Readiness {
    Ready,
    /// There is nothing in it to shoot. See [`crate::Supply`].
    Empty,
    /// Nobody has switched it on.
    Off,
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

    /// A long thing that stands on `from` and is stretched to reach `to`.
    #[must_use]
    pub fn between(model: Model, from: Vec3, to: Vec3) -> Self {
        let way = to - from;
        let length = way.length();
        let up = way.y / length.max(f32::EPSILON);
        Self {
            // Up leans to the front when the front goes down.
            pitch: -libm::acosf(up.clamp(-1.0, 1.0)),
            stretch: length / model.length(),
            ..Self::new(model, from, libm::atan2f(way.x, -way.z))
        }
    }
}

/// Everything that tools show, for `wars_app/src/things.rs`. Add yours to the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    /// The pile that repairs start from.
    Planks,
    FryingPan,
    /// The fork alone. The straps of rubber are [`Model::Band`]s.
    Slingshot,
    FlowerPot,
    /// What the other side has shot, and what lies in the garden now.
    LyingStone,
    LyingPiano,
    LyingBathtub,
    /// For the cannon. It lies in the garden.
    Potato,
    FireworkBox,
    Rocket,
    Lawnmower,
    /// Where the jet of a hose lands.
    Splash,
    /// These are 1 m long, upwards from their origin: a strap of rubber, a part of the jet of a hose
    /// and a gust of wind with leaves.
    Band,
    Jet,
    Gust,
    /// Vehicles stand on their origin.
    WaterTruck,
    /// A splash in the jet of the water truck. The origin is the middle.
    Water,
    /// Without its arm.
    Crane,
    /// Both are 10 m long and 1 m long, upwards from their origin.
    CraneArm,
    Cable,
    /// The origin is the middle.
    WreckingBall,
    /// On a scooter, with a pile of pizzas.
    Courier,
    /// The carriage. The barrel turns about its own origin.
    Cannon,
    CannonBarrel,
    /// The stand. The head turns about its own origin.
    Laser,
    LaserHead,
    /// Light that burns, and the thin line before it. One metre upwards from the origin.
    Beam,
    BeamLine,
    /// Where the light burns.
    Glare,
    /// Shields stand on their origin.
    Mattress,
    MattressTorn,
    Mirror,
    MirrorBroken,
    TennisMachine,
    /// The origin is where it turns on the machine.
    TennisBarrel,
    /// In the hands. The origin is the eye.
    Vacuum,
    Washer,
    Magnet,
    /// A heap of soil that moles pushed up.
    Molehill,
    /// The origin is the middle of its mat.
    Trampoline,
    /// Its spring, 1 m upwards from the origin.
    Spring,
    /// A splash of paint. It lies flat, with the wall below it.
    Paint,
    /// The origin is the middle of its ring, with the handle towards whoever holds it.
    ButterflyNet,
    /// What lies in a net, or on the lawn after somebody stopped it. The origin is its middle.
    Caught(Load),
    CaughtBees,
    /// In the arms. The origin is its middle.
    RugRolled,
    /// It lies flat, and its middle is the origin. It is 2 m wide and 3 m long, and its stretch makes
    /// it shorter, not higher.
    Rug,
    /// One metre upwards from the origin.
    Cord,
    /// The painted front of a house, 3 m wide and 2.5 m high. It stands on its origin.
    CardboardHouse,
    CardboardTorn,
    /// In the arms. The origin is its middle.
    CardboardFolded,
    /// It stands on its origin, and its grate is 0.85 m high.
    Grill,
    /// In the arms. The origin is its middle.
    GrillFolded,
    /// A row of sausages. The origin is the middle of the grate below them.
    SausagePale,
    SausageGolden,
    SausageBlack,
    /// A jeep of 0.9 m with a tall flag. It stands on its origin, and its bed is 0.35 m high.
    ToyCar,
    /// In the hands. The origin is its middle.
    RemoteControl,
    /// One plank. The origin is its middle.
    Plank,
    /// In both arms. The origin is the middle of its bottom.
    PartySpeaker,
}

impl Model {
    /// Metres from one end to the other, for what reaches [between](Part::between) two places.
    fn length(self) -> f32 {
        match self {
            Self::CraneArm => 10.0,
            _ => 1.0,
        }
    }
}
