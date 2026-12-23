//! Two real houses with tools between them.
#![allow(dead_code, reason = "each test file uses a part")]

pub use feud_core::Owner;
use feud_core::Parcel;
use feud_sim::{Board, Event as Seen, Furniture, Missile, MissileKind, Sim};
use feud_tools::{
    Aim, Event, Intent, Item, Kit, Load, Model, Moment, Order, Part, Person, Readiness, Refusal,
    STEP, Tool, Tools, Vec3, Weapon, World, Yard, aim::aim,
};

pub const YOU: Owner = Owner::You;
pub const THEM: Owner = Owner::Neighbour;

pub struct Houses<'a>(&'a Sim);

impl World for Houses<'_> {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let way = to - from;
        let reach = way.length();
        (reach > 0.0)
            .then(|| self.0.look_at(from, way / reach, reach))?
            .map(|seen| seen.at)
    }

    fn furniture(&self, near: Vec3, reach: f32) -> Option<(Parcel, Vec3)> {
        self.0.parcel(self.0.furniture_near(near, reach)?)
    }
}

fn kind(load: Load) -> MissileKind {
    match load {
        Load::Rock => MissileKind::Rock,
        Load::Stone => MissileKind::Stone,
        Load::Piano => MissileKind::Piano,
        Load::Bathtub => MissileKind::Bathtub,
        Load::Potato => MissileKind::Potato,
        Load::Gnome => MissileKind::Gnome,
        Load::Shard => MissileKind::Shard,
        Load::BowlingBall => MissileKind::BowlingBall,
        Load::FlowerPot => MissileKind::FlowerPot,
        Load::FryingPan => MissileKind::FryingPan,
        Load::Rocket => MissileKind::Rocket,
        Load::Mower => MissileKind::Mower,
        Load::TennisBall => MissileKind::TennisBall,
        Load::Furniture(parcel) => MissileKind::Furniture(parcel),
    }
}

pub struct Fight {
    pub sim: Sim,
    pub tools: Tools,
    pub people: [Person; 2],
    /// What the calls did, and when.
    pub log: Vec<(f32, Item, Moment)>,
    pub refused: Vec<Refusal>,
    pub given: u32,
    pub knocked: usize,
    pub cracked: bool,
    /// Balls and the like that the tools sent.
    pub launched: usize,
    pub seconds: f32,
}

impl Fight {
    /// A brick cottage against the garden shed.
    pub fn new(items: &[Item]) -> Self {
        let campaign = feud_levels::campaign().expect("levels load");
        let person = |x, z| Person {
            eye: Vec3::new(x, 1.6, z),
            coins: 1000,
            ..Person::default()
        };
        let kit = Kit::new(items.iter().copied());
        let mut sim = Sim::new(campaign.pair(0), &campaign.rules);
        // A fridge behind the front wall of each house.
        let fridge = |z: f32| Furniture::new([3.0, 0.95, z], 0.0, [0.35, 0.9, 0.35], 90.0);
        sim.furnish(&[9.2, -9.2].map(fridge));
        Self {
            sim,
            tools: Tools::with_kits(Owner::BOTH.map(Yard::new), [kit; 2], 3),
            people: [person(2.0, 4.0), person(-9.0, -4.0)],
            log: Vec::new(),
            refused: Vec::new(),
            given: 0,
            knocked: 0,
            cracked: false,
            launched: 0,
            seconds: 0.0,
        }
    }

    pub fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round().max(1.0) as u32 {
            self.seconds += STEP;
            for owner in Owner::BOTH {
                self.people[owner.index()].down = self.sim.down(owner) > 0.0;
            }
            self.sim.set_neighbour(Some(self.people[1].feet()));
            self.tools.step(&self.people, &[], &Houses(&self.sim));
            for order in self.tools.orders() {
                match *order {
                    Order::Mud { at, radius } => self.sim.turn_to_mud(at, radius),
                    Order::Hit {
                        at,
                        direction,
                        energy,
                        ..
                    } => self.sim.swing(at, direction, energy),
                    Order::KnockOver { .. } => self.knocked += 1,
                    Order::Launch {
                        load,
                        owner,
                        at,
                        velocity,
                    } => {
                        self.launched += 1;
                        self.sim.launch(Missile {
                            kind: kind(load),
                            owner,
                            at,
                            velocity,
                        });
                    }
                    Order::Carry { object, at } => self.sim.hold_furniture(object.into(), at),
                    Order::Drop { object } => self.sim.drop_furniture(object.into()),
                    Order::Give { from: THEM, coins } => self.given += coins,
                    _ => {}
                }
            }
            for event in self.tools.events() {
                match *event {
                    Event::Refused { why, .. } => self.refused.push(why),
                    Event::Used { item, moment, .. } => {
                        self.log.push((self.seconds, item, moment));
                    }
                    _ => {}
                }
            }
            self.sim
                .set_boards(self.tools.solids().map(|(id, s)| Board {
                    id,
                    owner: s.owner,
                    at: s.at,
                    half: s.half,
                    yaw: s.yaw,
                }));
            self.sim.step(&feud_sim::Intent::default());
            for event in self.sim.events() {
                match *event {
                    Seen::Stopped { board, .. } => self.tools.bumped(board, Load::Rock),
                    Seen::Cracking { .. } => self.cracked = true,
                    _ => {}
                }
            }
        }
    }

    pub fn call(&mut self, who: Owner, call: Item, target: Vec3) {
        let person = &mut self.people[who.index()];
        let Aim { yaw, pitch, .. } = aim(Weapon::Phone, person.eye, target).expect("in sight");
        person.intent = Intent {
            yaw,
            pitch,
            tool: Tool::Item(call),
            ..Intent::default()
        };
        self.run(STEP);
        self.people[who.index()].intent.fire = true;
        self.run(STEP);
        self.people[who.index()].intent.fire = false;
    }

    /// Lets a person look at a place.
    pub fn look(&mut self, who: Owner, target: Vec3) {
        let person = &mut self.people[who.index()];
        let look = aim(Weapon::Phone, person.eye, target).expect("in sight");
        (person.intent.yaw, person.intent.pitch) = (look.yaw, look.pitch);
    }

    /// Keeps the fire button down for a while, and lets it go for one step.
    pub fn fire(&mut self, who: Owner, seconds: f32) {
        self.people[who.index()].intent.fire = true;
        self.run(seconds);
        self.people[who.index()].intent.fire = false;
        self.run(STEP);
    }

    /// Puts a person behind their machine with their hands on it.
    pub fn hold(&mut self, who: Owner, item: Item) {
        let machine = self.tools.body(who, item).expect("it is there");
        let (at, stand) = (machine.at, machine.stand());
        let eye = |at: Vec3| at + Vec3::Y * Person::EYES;
        let person = &mut self.people[who.index()];
        // Close enough to take hold of it, and then the place where the game puts them.
        person.eye = eye(at.lerp(stand, 0.7));
        person.intent.act = true;
        self.run(STEP);
        self.people[who.index()].eye = eye(stand);
        self.people[who.index()].intent.act = false;
        self.run(STEP);
        assert_eq!(self.tools.holds(who), Some(item));
    }

    /// Whether somebody that this person phoned for is still there.
    pub fn is_out(&self, who: Owner, call: Item) -> bool {
        self.tools.readiness(who, call) != Readiness::Ready
    }

    pub fn part(&self, model: Model) -> Part {
        let mut parts = Vec::new();
        self.tools.show(&mut parts);
        let found = parts.into_iter().find(|part| part.model == model);
        found.expect("it is there")
    }

    pub fn when(&self, moment: Moment) -> Vec<f32> {
        let log = self.log.iter().filter(|one| one.2 == moment);
        log.map(|one| one.0).collect()
    }
}
