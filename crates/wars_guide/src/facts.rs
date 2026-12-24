//! What has happened in this fight so far, as far as the hints care.

use std::f32::consts::TAU;

use wars_sim::{Event as Seen, Owner, STEP, Sim, Vector, Who};
use wars_tools::{
    Catapult, CatapultState, Event, Item, JobKind, Refusal, Spot, Supply, Tool, Tools, Use,
};
use wars_ui::GameAction;

use crate::route::Walls;

/// The arrow for a throw points this high up on the other house, in metres.
const THROW_AT: f32 = 2.0;
/// Middle of a person above the feet, in metres.
const BELT: f32 = 0.9;
/// This much more than the reach of a hit still feels like danger, in metres.
const TOO_CLOSE: f32 = 0.5;
/// Holes higher above the feet than this are out of reach from the same floor, in metres.
const REACHABLE: f32 = 3.0;

/// Nobody walks or falls this far in one step, in metres.
const LEAP: f32 = 1.0;

/// People go to a place this far in front of their house, in metres.
const IN_FRONT: f32 = 2.5;

/// Something the player did, or that was done to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// A rock of theirs hit the other house.
    HitHouse,
    PickedUpStone,
    Loaded,
    /// A machine stands in the front garden now.
    SetUp,
    Called,
    Nailed,
    TookPlanks,
    Propped,
    Fixed,
    WasHit,
    /// They wanted to nail planks without having one.
    LackedPlanks,
    /// They went back to their garden at once.
    WentHome,
    AskedFamily,
}

const DEEDS: usize = Deed::AskedFamily as usize + 1;

pub struct Facts {
    last_yaw: Option<f32>,
    last_feet: Vector,
    /// Seconds since each deed.
    since: [f32; DEEDS],

    /// Radians the view has turned, metres walked.
    pub turned: f32,
    pub walked: f32,
    pub coins: u32,
    /// What the plane costs this player.
    pub plane_price: u32,
    /// What the player has brought, once it is out of the shed.
    pub has_catapult: bool,
    /// The number of the key that takes the plane. A plane without a key is only in the arsenal.
    pub plane_key: Option<usize>,
    /// The key that asks somebody of the family who has come along.
    pub family_key: Option<GameAction>,
    /// Stones in the catapult, and in the player's arms.
    pub loaded: u32,
    pub stones: u32,
    pub catapult_broken: bool,
    pub planks: u32,
    /// The player's plane is on its way.
    pub plane: bool,
    /// Something heavy lands where the player stands.
    pub in_danger: bool,
    /// The player can't get away from where they are.
    pub stuck: bool,

    /// The player's house stands between them and the fence, or they are in it.
    pub behind_house: bool,
    pub carries_machine: bool,
    /// The nearest machine in the shed, and where to go or look with the one that the player carries.
    pub in_shed: Option<Vector>,
    pub its_place: Option<Vector>,

    pub your_house: Walls,
    /// Places for the arrow.
    pub front: Vector,
    pub their_house: Vector,
    pub catapult: Vector,
    pub pile: Vector,
    /// The nearest stone in the garden.
    pub stone: Option<Vector>,
    /// The nearest hole and the nearest cracking room of the player's house.
    pub hole: Option<Vector>,
    pub cracking: Option<Vector>,
}

impl Facts {
    pub fn new(sim: &Sim) -> Self {
        let theirs = sim.pieces().iter().filter(|p| p.owner == Owner::Neighbour);
        let (sum, count) = theirs.fold((Vector::ZERO, 0.0_f32), |(sum, count), piece| {
            (sum + piece.centre(), count + 1.0)
        });
        let their_house = sum / count.max(1.0);
        let yours = sim.pieces().iter().filter(|p| p.owner == Owner::You);
        let [low, high] = yours.map(|piece| piece.centre()).fold(
            [Vector::INFINITY, Vector::NEG_INFINITY],
            |[low, high], at| [low.min(at), high.max(at)],
        );
        Self {
            last_yaw: None,
            last_feet: sim.person().feet,
            since: [f32::INFINITY; DEEDS],
            turned: 0.0,
            walked: 0.0,
            coins: 0,
            plane_price: 0,
            has_catapult: false,
            plane_key: None,
            family_key: None,
            loaded: 0,
            stones: 0,
            catapult_broken: false,
            planks: 0,
            plane: false,
            in_danger: false,
            stuck: false,
            behind_house: false,
            carries_machine: false,
            in_shed: None,
            its_place: None,
            your_house: Walls {
                low: [low.x, low.z],
                high: [high.x, high.z],
            },
            front: Vector::new(3.0, 1.0, low.z - IN_FRONT),
            their_house: Vector::new(their_house.x, THROW_AT, their_house.z),
            catapult: Vector::ZERO,
            pile: Vector::ZERO,
            stone: None,
            hole: None,
            cracking: None,
        }
    }

    pub fn step(&mut self, sim: &Sim, tools: &Tools, events: &[Event], coins: u32, yaw: f32) {
        for since in &mut self.since {
            *since += STEP;
        }
        self.coins = coins;
        self.follow_person(sim, yaw);
        self.follow_tools(tools, events);
        self.look_around(sim, tools);
    }

    fn follow_person(&mut self, sim: &Sim, yaw: f32) {
        // Turning past half a circle jumps by a whole one.
        let turned = (yaw - self.last_yaw.unwrap_or(yaw)).abs();
        self.turned += turned.min(TAU - turned);
        self.last_yaw = Some(yaw);
        let person = sim.person();
        self.stuck = person.stuck();
        if person.feet.distance(self.last_feet) > LEAP {
            self.note(Deed::WentHome);
        }
        self.last_feet = person.feet;
        self.behind_house = person.feet.z > self.your_house.low[1];
        let velocity = person.velocity;
        self.walked += velocity.x.hypot(velocity.z) * STEP;
        for event in sim.events() {
            match *event {
                Seen::Hit {
                    owner: Owner::You,
                    at,
                    material: Some(_),
                    ..
                } if Owner::of_side(at.z) == Owner::Neighbour => self.note(Deed::HitHouse),
                Seen::KnockedOver { who: Who::You, .. } => self.note(Deed::WasHit),
                _ => {}
            }
        }
    }

    fn follow_tools(&mut self, tools: &Tools, events: &[Event]) {
        const YOU: Owner = Owner::You;
        for event in events {
            let deed = match *event {
                Event::PickedUp {
                    owner: YOU,
                    supply: Supply::Stones,
                    ..
                } => Deed::PickedUpStone,
                Event::Filled {
                    owner: YOU,
                    item: Item::Catapult,
                    ..
                } => Deed::Loaded,
                Event::SetUp { owner: YOU, .. } => Deed::SetUp,
                Event::PlaneCalled { owner: YOU, .. } => Deed::Called,
                Event::Nailed { owner: YOU, .. } => Deed::Nailed,
                Event::TookPlanks { owner: YOU } => Deed::TookPlanks,
                Event::Propped { owner: YOU, .. } => Deed::Propped,
                Event::MachineFixed { owner: YOU, .. } => Deed::Fixed,
                Event::Refused {
                    owner: YOU,
                    why: Refusal::NoPlanks,
                } => Deed::LackedPlanks,
                _ => continue,
            };
            self.note(deed);
        }
        let catapult: &Catapult = tools.catapult(YOU);
        self.catapult = catapult.middle();
        self.catapult_broken = catapult.state == CatapultState::Broken;
        let kit = tools.kit(YOU);
        self.has_catapult = kit.has(Item::Catapult) && !tools.waits(YOU, Item::Catapult);
        self.carries_machine = tools.moves(YOU).is_some();
        // Whoever is in the front garden only has to look the right way.
        let far = matches!(tools.offer(YOU), Some(Use::SetUp(_, Spot::Away)));
        let place = tools.moves(YOU).and_then(|i| tools.usual_place(YOU, i));
        self.its_place = place.map(|at| {
            if far {
                at + Vector::Y
            } else {
                self.their_house
            }
        });
        let keys = GameAction::TOOLS.len();
        let mut carried = kit.carried().take(keys);
        self.plane_key = carried.position(|tool| tool == Tool::PLANE);
        self.plane_price = tools.price(YOU, Item::Plane);
        self.loaded = catapult.loads;
        self.stones = tools.carries(YOU, Supply::Stones);
        self.planks = tools.planks(YOU);
        self.pile = tools.pile(YOU);
        self.plane = tools.plane(YOU).is_some();
    }

    fn look_around(&mut self, sim: &Sim, tools: &Tools) {
        let feet = sim.person().feet;
        let belt = feet + Vector::Y * BELT;
        self.in_danger = tools
            .threats(Owner::You)
            .any(|threat| threat.lands() && threat.at.distance(belt) < threat.radius + TOO_CLOSE);
        let nearest = |kind: JobKind| {
            tools
                .jobs(Owner::You)
                .filter(|job| job.kind == kind && job.at.y < feet.y + REACHABLE)
                .map(|job| job.at)
                .min_by(|a, b| a.distance(belt).total_cmp(&b.distance(belt)))
        };
        let stones = tools.lying(Owner::You).iter();
        let stones = stones.filter(|one| one.supply == Supply::Stones);
        self.stone = stones
            .map(|one| one.at)
            .min_by(|a, b| a.distance(feet).total_cmp(&b.distance(feet)));
        let waiting = tools.stowed(Owner::You);
        self.in_shed = waiting
            .filter_map(|item| tools.place(Owner::You, item))
            .min_by(|a, b| a.distance(feet).total_cmp(&b.distance(feet)))
            .map(|at| at + Vector::Y);
        self.hole = nearest(JobKind::Hole);
        self.cracking = nearest(JobKind::Cracking);
    }

    pub fn note(&mut self, deed: Deed) {
        self.since[deed as usize] = 0.0;
    }

    /// Whether this happened just now.
    pub fn just(&self, deed: Deed) -> bool {
        self.since[deed as usize] < 0.5
    }
}
