//! Sends animals to two real houses that really break.

use wars_core::Owner;
use wars_levels::House;
use wars_sim::Sim;
use wars_tools::{
    Event, Intent, Item, Kit, Moment, Order, Person, STEP, Tool, Tools, Vec3, Wall, World, Yard,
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
        let campaign = wars_levels::campaign().expect("levels load");
        let houses: [&House; 2] = [&campaign.houses[COTTAGE], &campaign.houses[house]];
        let yard = |owner: Owner| {
            let turned = |p: Vec3| p * Vec3::new(owner.sign(), 1.0, owner.sign());
            Yard {
                catapult: turned(CATAPULT),
                planks: turned(PLANKS),
                ..Yard::new(owner)
            }
        };
        let kit = Kit::new([
            Item::Catapult,
            Item::Moles,
            Item::Dog,
            Item::Goats,
            Item::Bees,
        ]);
        let person = |z| Person {
            eye: Vec3::new(0.0, 1.6, z),
            ..Person::default()
        };
        Self {
            sim: Sim::new(houses, &campaign.rules),
            tools: Tools::with_kits(Owner::BOTH.map(yard), [kit; 2], 3),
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
        self.sim.step(&wars_sim::Intent::default());
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round() as u32 {
            self.step();
        }
    }

    /// Points at a place on the other side and lets animals go.
    fn send(&mut self, who: Owner, item: Item, at: Vec3) {
        let way = at - self.people[who.index()].eye;
        let intent = Intent {
            yaw: way.x.atan2(-way.z),
            pitch: way.y.atan2(way.x.hypot(way.z)),
            tool: Tool::Item(item),
            ..Intent::default()
        };
        for fire in [false, true, false] {
            self.people[who.index()].intent = Intent { fire, ..intent };
            self.step();
        }
    }

    fn saw(&self, wanted: Moment) -> usize {
        let is = |e: &&Event| matches!(e, Event::Used { moment, .. } if *moment == wanted);
        self.events.iter().filter(is).count()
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
                    fight.send(YOU, Item::Moles, wall(x));
                    fight.run(19.0);
                    assert_eq!(fight.sim.damage_share(THEM), 0.0, "not there yet");
                    let hills = fight.saw(Moment::Warns);
                    assert!((4..12).contains(&hills), "{hills} hills");
                    fight.run(25.0);
                    let damage = fight.sim.damage_share(THEM);
                    println!("house {house}, corner at {x}: {damage:.3}");
                    assert!((0.08..0.45).contains(&damage), "{house} at {x}: {damage}");
                    assert_eq!(fight.sim.damage_share(YOU), 0.0);
                    assert!(fight.tools.animals().is_empty(), "they are home");
                });
            }
        }
    });
}

#[test]
fn the_dog_steals_what_is_closest_to_the_mark() {
    for (x, planks) in [(-5.0, true), (4.0, false)] {
        let mut fight = Fight::against(COTTAGE);
        fight.send(YOU, Item::Dog, wall(x));
        fight.run(1.9);
        assert_eq!(fight.saw(Moment::Works), 0, "too fast to answer");
        fight.run(10.0);
        assert_eq!(fight.saw(Moment::Works), 1);
        assert_eq!(fight.saw(Moment::Ends), 1);
        let broken = fight.tools.catapult(THEM).state == wars_tools::CatapultState::Broken;
        assert_eq!(fight.tools.has_pile(THEM), !planks);
        assert_eq!(broken, !planks);
        fight.run(45.0);
        assert!(fight.tools.has_pile(THEM), "there are new planks");
    }
}

#[test]
fn goats_eat_wooden_walls() {
    std::thread::scope(|all| {
        for x in [-4.0, -2.5, 3.0, 4.5] {
            all.spawn(move || {
                let mut fight = Fight::against(SHED);
                fight.send(YOU, Item::Goats, wall(x));
                fight.run(50.0);
                let (bites, damage) = (fight.saw(Moment::Works), fight.sim.damage_share(THEM));
                println!("goats at {x}: {bites} bites, {damage:.3}");
                assert!(bites >= 5, "{bites} bites at {x}");
                assert!((0.01..0.4).contains(&damage), "at {x}: {damage}");
                assert_eq!(fight.saw(Moment::Ends), 1);
            });
        }
    });
}

#[test]
fn bees_follow_a_person_and_keep_their_hands_busy() {
    let mut fight = Fight::against(COTTAGE);
    fight.send(YOU, Item::Bees, Vec3::new(2.0, 0.0, -5.0));
    fight.run(6.0);
    assert!(fight.tools.tied(THEM));
    assert_eq!(fight.saw(Moment::Works), 1);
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
    assert!(!fight.tools.tied(THEM));
    fight.run(20.0);
    assert!(fight.tools.animals().is_empty());
}

#[test]
fn animals_go_on_and_do_no_harm_after_the_end() {
    for (item, seconds) in [
        (Item::Moles, 1.0),
        (Item::Dog, 1.0),
        (Item::Goats, 1.0),
        (Item::Goats, 6.0),
        (Item::Bees, 1.0),
    ] {
        let mut fight = Fight::against(SHED);
        fight.send(YOU, item, Vec3::new(0.0, 1.0, -8.0));
        fight.run(seconds);
        assert!(!fight.tools.animals().is_empty(), "{item:?}");
        let mut stood = 0;
        let mut steps = 0;
        while !fight.tools.animals().is_empty() {
            let before = fight.tools.animals();
            let people = fight.people;
            fight.tools.rest(&people, &Houses(&fight.sim));
            assert_eq!(fight.tools.orders(), [], "{item:?}");
            stood += u32::from(fight.tools.animals() == before);
            steps += 1;
            assert!(steps < 6000, "{item:?} never goes home");
        }
        assert_eq!(stood, 0, "{item:?} freezes");
    }
}
