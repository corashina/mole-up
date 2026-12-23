//! Sends animals to two real houses that really break.

use mole_core::Owner;
use mole_levels::House;
use mole_sim::Sim;
use mole_tools::{
    AnimalDoing, AnimalKind, Event, Intent, Load, Loot, Moment, Order, Person, Refusal, STEP,
    ThreatKind, Tool, Tools, Vec3, Wall, World, Yard,
};

struct Houses<'a>(&'a Sim);

impl World for Houses<'_> {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let way = to - from;
        let reach = way.length();
        (reach > 0.0)
            .then(|| self.0.look_at(from, way / reach, reach))?
            .map(|seen| seen.at)
    }

    fn corner(&self, side: Owner, near: Vec3) -> Option<Vec3> {
        self.0.corner(side, near)
    }

    fn wood(&self, side: Owner, near: Vec3) -> Option<Wall> {
        let (at, out) = self.0.wooden_wall(side, near)?;
        Some(Wall { at, out })
    }
}

/// You stand in front of the cottage, and the neighbour in front of the house with this number.
struct Fight {
    sim: Sim,
    tools: Tools,
    people: [Person; 2],
    events: Vec<Event>,
}

const SHED: usize = 0;
const COTTAGE: usize = 2;
const PLANKS: Vec3 = Vec3::new(5.0, 0.0, 6.0);
const CATAPULT: Vec3 = Vec3::new(-4.0, 0.0, 4.5);
const YOU: Owner = Owner::You;
const THEM: Owner = Owner::Neighbour;

impl Fight {
    fn against(house: usize) -> Self {
        let campaign = mole_levels::campaign().expect("levels load");
        let houses: [&House; 2] = [&campaign.houses[COTTAGE], &campaign.houses[house]];
        let yard = |owner: Owner| {
            let turned = |p: Vec3| p * Vec3::new(owner.sign(), 1.0, owner.sign());
            Yard {
                catapult: turned(CATAPULT),
                planks: turned(PLANKS),
            }
        };
        let person = |z| Person {
            eye: Vec3::new(0.0, 1.6, z),
            ..Person::default()
        };
        Self {
            sim: Sim::new(houses, &campaign.rules),
            tools: Tools::new(Owner::BOTH.map(yard), 3),
            people: [person(4.0), person(-4.0)],
            events: Vec::new(),
        }
    }

    fn step(&mut self) {
        self.tools.step(&self.people, &[], &Houses(&self.sim));
        self.events.extend(self.tools.events());
        for order in self.tools.orders() {
            match *order {
                Order::Undermine {
                    side,
                    corner,
                    from,
                    to,
                } => self.sim.undermine(side, corner, from, to),
                Order::Bite { at, direction } => self.sim.bite(at, direction),
                _ => {}
            }
        }
        self.sim.step(&mole_sim::Intent::default());
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round() as u32 {
            self.step();
        }
    }

    /// Points at a place on the other side and lets animals go.
    fn send(&mut self, who: Owner, kind: AnimalKind, at: Vec3) {
        let way = at - self.people[who.index()].eye;
        let intent = Intent {
            yaw: way.x.atan2(-way.z),
            pitch: way.y.atan2(way.x.hypot(way.z)),
            tool: Tool::Animals(kind),
            ..Intent::default()
        };
        for fire in [false, true, false] {
            self.people[who.index()].intent = Intent { fire, ..intent };
            self.step();
        }
    }

    fn saw(&self, wanted: Moment) -> usize {
        let is = |e: &&Event| matches!(e, Event::Animal { what, .. } if *what == wanted);
        self.events.iter().filter(is).count()
    }

    fn refused(&self) -> Option<Refusal> {
        self.events.iter().find_map(|e| match e {
            Event::Refused { why, .. } => Some(*why),
            _ => None,
        })
    }

    /// A rock lands beside the animals that `who` sent.
    fn rock_beside(&mut self, who: Owner) {
        let at = self.tools.animals(who).expect("they are out").at;
        self.tools.hit(Load::Rock, at + Vec3::X);
        self.events.extend(self.tools.events());
    }
}

/// A place on the front wall of the neighbour's house.
fn wall(x: f32) -> Vec3 {
    Vec3::new(x, 1.0, -8.0)
}

#[test]
fn moles_bring_a_corner_down_and_no_more() {
    std::thread::scope(|all| {
        for house in [SHED, COTTAGE] {
            for x in [-4.5, 4.5] {
                all.spawn(move || {
                    let mut fight = Fight::against(house);
                    fight.send(YOU, AnimalKind::Moles, wall(x));
                    fight.run(19.0);
                    assert_eq!(fight.sim.damage_share(THEM), 0.0, "not there yet");
                    let hills = fight.saw(Moment::Hill);
                    assert!((4..12).contains(&hills), "{hills} hills");
                    fight.run(25.0);
                    let damage = fight.sim.damage_share(THEM);
                    println!("house {house}, corner at {x}: {damage:.3}");
                    assert!((0.08..0.45).contains(&damage), "{house} at {x}: {damage}");
                    assert_eq!(fight.sim.damage_share(YOU), 0.0);
                    assert!(fight.tools.animals(YOU).is_none(), "they are home");
                });
            }
        }
    });
}

#[test]
fn a_rock_beside_the_newest_hill_sends_the_moles_home() {
    let mut fight = Fight::against(COTTAGE);
    fight.send(YOU, AnimalKind::Moles, wall(4.5));
    fight.run(10.0);
    let old = fight.tools.animals(YOU).expect("they are out").hills[0];
    fight.tools.hit(Load::Rock, old);
    assert_eq!(fight.saw(Moment::Scared), 0, "they have left the old hill");
    fight.rock_beside(YOU);
    assert_eq!(fight.saw(Moment::Scared), 1);
    fight.run(20.0);
    assert_eq!(fight.sim.damage_share(THEM), 0.0);
    fight.send(YOU, AnimalKind::Moles, wall(4.5));
    assert_eq!(fight.refused(), Some(Refusal::AnimalsRest));
}

#[test]
fn the_attacked_side_sees_moles_coming_and_need_not_run() {
    let mut fight = Fight::against(COTTAGE);
    fight.send(YOU, AnimalKind::Moles, wall(4.5));
    fight.run(5.0);
    let threat = fight.tools.threats(THEM).next().expect("they are warned");
    assert_eq!(threat.kind, ThreatKind::Animal(AnimalKind::Moles));
    assert!((14.0..16.0).contains(&threat.left), "{}", threat.left);
    assert_eq!(threat.radius, 0.0);
    assert_eq!(fight.tools.threats(YOU).count(), 0);
}

#[test]
fn the_dog_steals_what_is_closest_to_the_mark() {
    for (x, loot) in [(-5.0, Loot::Planks), (4.0, Loot::Part(0))] {
        let mut fight = Fight::against(COTTAGE);
        fight.send(YOU, AnimalKind::Dog, wall(x));
        fight.run(1.9);
        assert_eq!(fight.saw(Moment::Takes(loot)), 0, "too fast to answer");
        fight.run(10.0);
        assert_eq!(fight.saw(Moment::Takes(loot)), 1);
        assert_eq!(fight.saw(Moment::Home), 1);
        let broken = fight.tools.catapult(THEM).state == mole_tools::CatapultState::Broken;
        assert_eq!(fight.tools.has_pile(THEM), loot != Loot::Planks);
        assert_eq!(broken, loot != Loot::Planks);
        fight.run(45.0);
        assert!(fight.tools.has_pile(THEM), "there are new planks");
    }
}

#[test]
fn a_scared_dog_drops_what_it_has() {
    let mut fight = Fight::against(COTTAGE);
    fight.send(YOU, AnimalKind::Dog, wall(-5.0));
    while fight.tools.has_pile(THEM) {
        fight.step();
    }
    fight.rock_beside(YOU);
    fight.run(0.1);
    assert!(fight.tools.has_pile(THEM));
    assert_eq!(fight.saw(Moment::Drops(Loot::Planks)), 1);
    fight.run(6.0);
    assert_eq!(fight.saw(Moment::Home), 1);
}

#[test]
fn goats_eat_wood_and_refuse_brick() {
    let mut fight = Fight::against(COTTAGE);
    fight.send(YOU, AnimalKind::Goats, wall(3.0));
    assert_eq!(fight.refused(), Some(Refusal::NoWood));
    std::thread::scope(|all| {
        for x in [-4.0, -2.5, 3.0, 4.5] {
            all.spawn(move || {
                let mut fight = Fight::against(SHED);
                fight.send(YOU, AnimalKind::Goats, wall(x));
                fight.run(50.0);
                let (bites, damage) = (fight.saw(Moment::Bites), fight.sim.damage_share(THEM));
                println!("goats at {x}: {bites} bites, {damage:.3}");
                assert!(bites >= 5, "{bites} bites at {x}");
                assert!((0.01..0.4).contains(&damage), "at {x}: {damage}");
                assert_eq!(fight.saw(Moment::Home), 1);
            });
        }
    });
}

#[test]
fn bees_follow_a_person_and_keep_their_hands_busy() {
    let mut fight = Fight::against(COTTAGE);
    fight.send(YOU, AnimalKind::Bees, Vec3::new(2.0, 0.0, -5.0));
    fight.run(6.0);
    let eye = fight.people[1].eye;
    assert!(fight.tools.stung(THEM, eye));
    assert_eq!(fight.saw(Moment::Swarms), 1);
    fight.people[1].intent.tool = Tool::Rocks;
    for fire in [true, false] {
        fight.people[1].intent.fire = fire;
        fight.run(0.5);
    }
    let threw = |e: &Event| matches!(e, Event::Threw { .. });
    assert!(!fight.events.iter().any(threw), "both hands wave");
    // Whoever walks away is free.
    for _ in 0..120 {
        fight.people[1].eye.x -= 3.2 * STEP;
        fight.step();
    }
    assert!(!fight.tools.stung(THEM, fight.people[1].eye));
    fight.run(20.0);
    assert!(fight.tools.animals(YOU).is_none());
}

#[test]
fn both_sides_send_animals_by_the_same_rules() {
    let mut fight = Fight::against(COTTAGE);
    fight.send(THEM, AnimalKind::Dog, Vec3::new(5.0, 0.3, 6.0));
    fight.send(YOU, AnimalKind::Dog, Vec3::new(-5.0, 0.3, -6.0));
    fight.run(12.0);
    for owner in Owner::BOTH {
        assert!(!fight.tools.has_pile(owner), "{owner:?}");
    }
}

#[test]
fn only_one_kind_is_out_at_a_time_and_water_scares_even_bees() {
    let mut fight = Fight::against(COTTAGE);
    fight.send(YOU, AnimalKind::Bees, Vec3::new(2.0, 0.0, -5.0));
    fight.send(YOU, AnimalKind::Dog, wall(4.0));
    assert_eq!(fight.refused(), Some(Refusal::AnimalsOut));
    fight.run(2.0);
    fight.rock_beside(YOU);
    assert_eq!(fight.saw(Moment::Scared), 0);
    let at = fight.tools.animals(YOU).expect("they are out").at;
    fight.tools.scare(at, 1.0);
    let doing = fight.tools.animals(YOU).expect("still there").doing;
    assert_eq!(doing, AnimalDoing::Startled);
}
