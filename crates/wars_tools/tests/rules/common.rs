//! Two real houses with tools between them.
#![allow(dead_code, reason = "each test file uses a part")]

pub use wars_core::Owner;
use wars_core::Parcel;
use wars_levels::Plot;
use wars_sim::{
    Board, Burst, BurstKind, Event as Seen, Furniture, Missile, MissileKind, Sim, Strike, Whirl,
};
use wars_tools::{
    Aim, Event, Flyer, Intent, Item, Kit, Load, Model, Moment, Order, Part, Person, Readiness,
    Refusal, STEP, Tool, Tools, Vec3, Wall, Weapon, World, Yard, aim::aim,
};

pub const YOU: Owner = Owner::You;
pub const THEM: Owner = Owner::Neighbour;

pub struct Houses<'a>(&'a Sim);

impl<'a> Houses<'a> {
    pub fn of(sim: &'a Sim) -> Self {
        Self(sim)
    }
}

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

    fn ahead(&self, eye: Vec3, look: Vec3, reach: f32) -> Option<(Parcel, Vec3)> {
        self.0.parcel(self.0.furniture_ahead(eye, look, reach)?)
    }

    fn corner(&self, side: Owner, near: Vec3) -> Option<Vec3> {
        self.0.corner(side, near)
    }

    fn wood(&self, side: Owner, near: Vec3) -> Option<Wall> {
        let (at, out) = self.0.wooden_wall(side, near)?;
        Some(Wall { at, out })
    }

    fn flying(&self) -> Vec<Flyer> {
        let flying = self.0.flying().iter().filter(|one| one.lies.is_none());
        let flying = flying.map(|one| Flyer {
            id: one.id,
            load: load(one.missile.kind),
            owner: one.missile.owner,
            at: one.missile.at,
            velocity: one.missile.velocity,
        });
        flying.collect()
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
        Load::Balloon => MissileKind::Balloon,
        Load::Hailstone => MissileKind::Hailstone,
        Load::Furniture(parcel) => MissileKind::Furniture(parcel),
    }
}

fn load(kind: MissileKind) -> Load {
    let known = [
        Load::Rock,
        Load::Stone,
        Load::Piano,
        Load::Bathtub,
        Load::Potato,
        Load::Gnome,
        Load::Shard,
        Load::BowlingBall,
        Load::FlowerPot,
        Load::Balloon,
    ];
    let mut known = known.into_iter();
    let found = known.find(|load| self::kind(*load) == kind);
    found.unwrap_or(Load::TennisBall)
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
    /// What landed, and whether it hit a house.
    pub hits: Vec<(MissileKind, bool)>,
    /// Where things came down.
    pub landed: Vec<Vec3>,
    /// What went off.
    pub bursts: Vec<BurstKind>,
    /// Balls and the like that the tools sent.
    pub launched: usize,
    pub seconds: f32,
}

impl Fight {
    /// A brick cottage against the garden shed. A fridge stands behind the front wall of each.
    pub fn new(items: &[Item]) -> Self {
        let campaign = wars_levels::campaign().expect("levels load");
        let mut sim = Sim::new(campaign.pair(0), &campaign.rules);
        let fridge = |z: f32| Furniture::new([3.0, 0.95, z], 0.0, [0.35, 0.9, 0.35], 90.0);
        sim.furnish(&[9.2, -9.2].map(fridge));
        Self::with(sim, items)
    }

    /// The same as in the game: the house of the neighbour with this number, and all furniture.
    pub fn at(level: usize, items: &[Item]) -> Self {
        let campaign = wars_levels::campaign().expect("levels load");
        let houses = campaign.pair(level);
        let plot = Plot::new(houses, &campaign.rules);
        let furniture = Owner::BOTH.into_iter().flat_map(|owner| {
            let home = wars_homes::home(houses[owner.index()]);
            wars_homes::furniture(&home, &plot, owner).collect::<Vec<_>>()
        });
        let furniture: Vec<_> = furniture
            .map(|b| Furniture {
                hangs: b.hangs.map(|at| at.to_array().into()),
                name: b.name,
                ..Furniture::new(b.middle.to_array(), b.yaw, b.half.to_array(), b.mass)
            })
            .collect();
        let mut sim = Sim::new(houses, &campaign.rules);
        sim.furnish(&furniture);
        Self::with(sim, items)
    }

    fn with(sim: Sim, items: &[Item]) -> Self {
        let person = |x, z| Person {
            eye: Vec3::new(x, 1.6, z),
            coins: 1000,
            ..Person::default()
        };
        let kit = Kit::new(items.iter().copied());
        Self {
            sim,
            tools: Tools::with_kits(Owner::BOTH.map(Yard::new), [kit; 2], 3),
            people: [person(2.0, 4.0), person(-9.0, -4.0)],
            log: Vec::new(),
            refused: Vec::new(),
            given: 0,
            knocked: 0,
            cracked: false,
            hits: Vec::new(),
            landed: Vec::new(),
            bursts: Vec::new(),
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
            self.sim
                .stand_at(Owner::Neighbour, Some(self.people[1].feet()), 0.0);
            self.tools.step(&self.people, &[], &Houses(&self.sim));
            for order in self.tools.orders() {
                match *order {
                    Order::Take { id } => self.sim.take(id),
                    Order::Return {
                        id,
                        owner,
                        velocity,
                    } => self.sim.send_back(id, owner, velocity),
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
                    Order::Carry { object, at, yaw } => {
                        self.sim.hold_furniture(object.into(), at, yaw);
                    }
                    Order::Drop { object } => self.sim.drop_furniture(object.into()),
                    Order::Give { from: THEM, coins } => self.given += coins,
                    Order::Strike {
                        load,
                        owner,
                        at,
                        velocity,
                    } => self.sim.strike(Strike {
                        kind: kind(load),
                        owner,
                        at,
                        velocity,
                    }),
                    Order::Soak {
                        at,
                        radius,
                        seconds,
                    } => self.sim.soak(at, radius, seconds),
                    Order::Blow {
                        owner,
                        from,
                        look,
                        reach,
                    } => self.sim.blow(owner, from, look, reach),
                    Order::Burn { from, to, .. } => self.sim.burn(from, to),
                    Order::Undermine {
                        side,
                        corner,
                        from,
                        to,
                    } => self.sim.undermine(side, corner, from, to),
                    Order::Bite { at, direction } => self.sim.bite(at, direction),
                    Order::Burst { kind, owner, at } => self.sim.burst(Burst { kind, owner, at }),
                    Order::Eat {
                        at,
                        radius,
                        seconds,
                    } => self.sim.eat(at, radius, seconds),
                    Order::Whirl {
                        at,
                        radius,
                        height,
                        speed,
                    } => self.sim.whirl(Whirl {
                        at,
                        radius,
                        height,
                        speed,
                    }),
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
            self.sim.step(&wars_sim::Intent::default());
            for event in self.sim.events() {
                match *event {
                    Seen::Stopped { id, board, .. } => {
                        self.tools.shielded(board, id);
                        self.tools.bumped(board, Load::Rock);
                    }
                    Seen::BlownBack { id, owner, .. } => self.tools.blown_back(owner, id),
                    Seen::Burst { kind, at, .. } => {
                        self.bursts.push(kind);
                        self.tools.went_off(kind, at);
                    }
                    Seen::Cracking { .. } => self.cracked = true,
                    Seen::Hit {
                        kind, at, material, ..
                    } => {
                        self.hits.push((kind, material.is_some()));
                        self.landed.push(at);
                        if let MissileKind::Furniture(parcel) = kind {
                            self.tools.hit(Load::Furniture(parcel), at);
                        }
                    }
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

    /// Puts a thing from your house into your catapult, wherever it is.
    pub fn serve(&mut self, object: usize) {
        self.sim
            .hold_furniture(object, Vec3::new(-4.0, 1.0, 5.0), 0.0);
        self.sim.drop_furniture(object);
        let person = &mut self.people[0];
        person.eye = Vec3::new(-4.0, 1.6, 6.8);
        person.intent.lifts = true;
        self.look(YOU, Vec3::new(-4.0, 1.0, 5.0));
        for act in [true, false, true, false] {
            self.people[0].intent.act = act;
            self.run(STEP);
        }
        assert_eq!(self.tools.waiting(YOU, Item::Catapult).count(), 1);
    }

    /// Puts a person beside their machine, and presses the use key once.
    pub fn press_key(&mut self, who: Owner, item: Item) {
        let at = match self.tools.body(who, item) {
            // Close enough to reach it.
            Some(body) => body.at.lerp(body.stand(), 0.7),
            None => self.tools.catapult(who).at + Vec3::Z * who.sign(),
        };
        let person = &mut self.people[who.index()];
        person.eye = at + Vec3::Y * Person::EYES;
        person.intent.act = true;
        self.run(STEP);
        self.people[who.index()].intent.act = false;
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
