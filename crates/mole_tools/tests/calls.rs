//! Phones for the water truck, the crane and the pizza, on two real houses.

use mole_core::Owner;
use mole_sim::{Board, Event as Seen, Missile, MissileKind, RoomStatus, Sim};
use mole_tools::{
    Aim, Event, Intent, Item, Kit, Load, Model, Moment, Order, Part, Person, Readiness, Refusal,
    STEP, Tool, Tools, Vec3, Weapon, World, Yard, aim::aim,
};

const YOU: Owner = Owner::You;
const THEM: Owner = Owner::Neighbour;

struct Houses<'a>(&'a Sim);

impl World for Houses<'_> {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let way = to - from;
        let reach = way.length();
        (reach > 0.0)
            .then(|| self.0.look_at(from, way / reach, reach))?
            .map(|seen| seen.at)
    }
}

struct Fight {
    sim: Sim,
    tools: Tools,
    people: [Person; 2],
    /// What the calls did, and when.
    log: Vec<(f32, Item, Moment)>,
    refused: Vec<Refusal>,
    given: u32,
    knocked: usize,
    cracked: bool,
    seconds: f32,
}

impl Fight {
    /// A brick cottage against the garden shed.
    fn new() -> Self {
        let campaign = mole_levels::campaign().expect("levels load");
        let person = |x, z| Person {
            eye: Vec3::new(x, 1.6, z),
            coins: 1000,
            ..Person::default()
        };
        let kit = Kit::new([Item::Crane, Item::WaterTruck, Item::Pizza]);
        Self {
            sim: Sim::new(campaign.pair(0), &campaign.rules),
            tools: Tools::with_kits(Owner::BOTH.map(Yard::new), [kit; 2], 3),
            people: [person(2.0, 4.0), person(-9.0, -4.0)],
            log: Vec::new(),
            refused: Vec::new(),
            given: 0,
            knocked: 0,
            cracked: false,
            seconds: 0.0,
        }
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round().max(1.0) as u32 {
            self.seconds += STEP;
            self.tools.step(&self.people, &[], &Houses(&self.sim));
            for order in self.tools.orders() {
                match *order {
                    Order::Mud { at, radius } => self.sim.turn_to_mud(at, radius),
                    Order::Hit {
                        at,
                        direction,
                        energy,
                        ..
                    } => _ = self.sim.hit(at, direction, energy),
                    Order::KnockOver { .. } => self.knocked += 1,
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
            self.sim.step(&mole_sim::Intent::default());
            for event in self.sim.events() {
                match *event {
                    Seen::Stopped { board, .. } => self.tools.bumped(board, Load::Rock),
                    Seen::Cracking { .. } => self.cracked = true,
                    _ => {}
                }
            }
        }
    }

    fn call(&mut self, who: Owner, call: Item, target: Vec3) {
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

    /// Whether somebody that this person phoned for is still there.
    fn is_out(&self, who: Owner, call: Item) -> bool {
        self.tools.readiness(who, call) != Readiness::Ready
    }

    fn part(&self, model: Model) -> Part {
        let mut parts = Vec::new();
        self.tools.show(&mut parts);
        let found = parts.into_iter().find(|part| part.model == model);
        found.expect("it is there")
    }

    fn when(&self, moment: Moment) -> Vec<f32> {
        let log = self.log.iter().filter(|one| one.2 == moment);
        log.map(|one| one.0).collect()
    }
}

/// Corners and middles of the front of the neighbour's house, on the lawn.
fn lawn(x: f32) -> Vec3 {
    Vec3::new(x, 0.0, -7.7)
}

#[test]
fn the_water_truck_turns_the_ground_to_mud_after_a_warning() {
    let mut fight = Fight::new();
    fight.call(YOU, Item::WaterTruck, lawn(5.0));
    let mut warned = 0.0_f32;
    while fight.when(Moment::Fires).is_empty() {
        fight.run(STEP);
        let threat = fight.tools.threats(THEM).next();
        warned = warned.max(threat.map_or(0.0, |t| t.left));
        assert!(threat.is_none_or(|t| t.item == Item::WaterTruck));
        assert!(fight.seconds < 20.0, "it never comes");
    }
    assert!(warned > 2.0, "{warned}");
    let at = lawn(5.0);
    fight.run(20.0);
    assert!(fight.sim.soil().wet_near(at - Vec3::Y));
    assert!(fight.cracked, "a room loses its hold");
    assert!(!fight.is_out(YOU, Item::WaterTruck));
}

#[test]
fn rocks_chase_the_water_truck_away() {
    let mut fight = Fight::new();
    fight.call(YOU, Item::WaterTruck, lawn(5.0));
    fight.run(8.5);
    let at = fight.part(Model::WaterTruck).at + Vec3::Y * 1.5;
    for _ in 0..4 {
        fight.sim.launch(Missile {
            kind: MissileKind::Rock,
            owner: THEM,
            at: at - Vec3::X * 5.0,
            velocity: Vec3::new(14.0, 1.5, 0.0),
        });
    }
    fight.run(1.0);
    assert_eq!(fight.when(Moment::Stopped).len(), 1, "{:?}", fight.log);
    fight.run(12.0);
    assert!(!fight.is_out(YOU, Item::WaterTruck));
    assert!(!fight.cracked);
}

#[test]
fn the_crane_hits_the_marked_place_three_times() {
    let mut fight = Fight::new();
    let target = Vec3::new(-2.5, 4.0, -8.0);
    fight.call(YOU, Item::Crane, target);
    fight.run(5.0);
    let threat = fight.tools.threats(THEM).next().expect("warns");
    let lands = fight.seconds + threat.left;
    fight.run(25.0);
    let hits = fight.when(Moment::Works);
    assert_eq!(fight.when(Moment::Fires).len(), 3);
    assert!(!hits.is_empty() && hits.len() <= 3, "{hits:?}");
    assert!((hits[0] - lands).abs() < 0.7, "{hits:?}, not {lands}");
    assert!(fight.sim.damage_share(THEM) > 0.03);
    assert!(!fight.is_out(YOU, Item::Crane));
}

#[test]
fn whoever_opens_the_door_keeps_their_coins() {
    let mut fight = Fight::new();
    fight.call(YOU, Item::Pizza, Vec3::new(0.0, 9.0, 9.0));
    fight.run(6.5);
    let door = fight.tools.threats(THEM).next().expect("rings").at;
    assert!(door.distance(fight.part(Model::Courier).at) < 0.1);
    fight.run(5.0);
    fight.people[1].eye = door + Vec3::new(0.5, 1.6, 0.0);
    fight.run(4.5);
    assert_eq!(fight.when(Moment::Works).len(), 1);
    assert_eq!(fight.tools.threats(THEM).count(), 0);
    assert_eq!(fight.given, 0);
}

#[test]
fn a_pizza_that_nobody_wants_is_paid_anyway() {
    let mut fight = Fight::new();
    fight.people[1].coins = 25;
    fight.call(YOU, Item::Pizza, lawn(0.0));
    fight.run(25.0);
    assert_eq!(fight.when(Moment::Works).len(), 0);
    assert_eq!(fight.when(Moment::Ends).len(), 1);
    assert_eq!(fight.given, 25);
}

#[test]
fn nobody_comes_twice_at_once_or_for_nothing() {
    let mut fight = Fight::new();
    fight.call(YOU, Item::Crane, Vec3::new(0.0, 9.0, 9.0));
    fight.call(YOU, Item::Crane, lawn(0.0));
    fight.call(YOU, Item::Crane, lawn(1.0));
    fight.people[0].coins = 10;
    fight.call(YOU, Item::WaterTruck, lawn(0.0));
    assert_eq!(
        fight.refused,
        [
            Refusal::NothingToMark,
            Refusal::LineBusy,
            Refusal::TooFewCoins
        ]
    );
}

/// `cargo test --release -p mole_tools --test calls balance -- --ignored --nocapture`
#[test]
#[ignore = "prints the balance"]
fn balance() {
    let places = [-5.0, -2.5, 0.0, 2.5, 5.0].map(lawn);
    let walls = [(-3.5, 1.2), (3.5, 1.2), (-2.5, 4.0), (0.0, 4.5), (3.0, 7.0)];
    let walls = walls.map(|(x, y)| Vec3::new(x, y, -7.9));
    std::thread::scope(|scope| {
        for (call, places) in [(Item::WaterTruck, places), (Item::Crane, walls)] {
            for sides in [(YOU, THEM), (THEM, YOU)] {
                scope.spawn(move || {
                    for place in places {
                        let place = if sides.0 == YOU {
                            place
                        } else {
                            place * Vec3::new(-1.0, 1.0, -1.0)
                        };
                        let mut fight = Fight::new();
                        fight.call(sides.0, call, place);
                        fight.run(40.0);
                        let fallen = fight.sim.rooms().iter();
                        let fallen = fallen.filter(|r| r.status == RoomStatus::Fallen).count();
                        let share = fight.sim.damage_share(sides.1);
                        println!(
                            "{call:?} on {:?} at {place}: {share:.3}, {fallen} rooms",
                            sides.1
                        );
                    }
                });
            }
        }
    });
}
