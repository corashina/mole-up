//! What has happened in this fight so far, as far as the hints care.

use std::f32::consts::TAU;

use wars_sim::{Event as Seen, Owner, STEP, Sim, Vector, Who};
use wars_tools::{Catapult, CatapultState, Event, Item, JobKind, Refusal, Supply, Tools};
use wars_ui::GameAction;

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

/// Something the player did, or that was done to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// A rock of theirs hit the other house.
    HitHouse,
    PickedUpStone,
    Loaded,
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
    /// They opened the window that explains the tools.
    OpenedTools,
}

const DEEDS: usize = Deed::OpenedTools as usize + 1;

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
    /// How many tools the player has brought.
    pub tools: usize,
    pub has_catapult: bool,
    pub has_trampoline: bool,
    /// The tool in the hand.
    pub chosen: Option<Item>,
    /// The number of the key that takes the plane. A plane without a key is only in the window with
    /// all tools.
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

    /// Places for the arrow.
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
        Self {
            last_yaw: None,
            last_feet: sim.person().feet,
            since: [f32::INFINITY; DEEDS],
            turned: 0.0,
            walked: 0.0,
            coins: 0,
            plane_price: 0,
            tools: 0,
            has_catapult: false,
            has_trampoline: false,
            chosen: None,
            plane_key: None,
            family_key: None,
            loaded: 0,
            stones: 0,
            catapult_broken: false,
            planks: 0,
            plane: false,
            in_danger: false,
            stuck: false,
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
        self.tools = kit.items().count();
        self.has_catapult = kit.has(Item::Catapult);
        self.has_trampoline = kit.has(Item::Trampoline);
        self.chosen = tools.chosen(YOU);
        let keys = GameAction::TOOLS.len();
        let mut row = kit.items().take(keys);
        self.plane_key = row.position(|item| item == Item::Plane);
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
