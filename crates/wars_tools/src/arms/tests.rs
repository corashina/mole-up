use std::f32::consts::PI;

use wars_core::Owner;

use super::*;
use crate::{
    Event, Intent, Item, Job, Kit, Load, Model, Moment, Order, Part, Person, Readiness, Threat,
    Tools, World, Yard,
};

const YOU: Owner = Owner::You;
const THEM: Owner = Owner::Neighbour;

/// A lawn, and a wall for each house, 8 m from the fence and 6 m high.
struct Walls;

impl World for Walls {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let cut = |a: f32, b: f32| (a * b < 0.0).then(|| a / (a - b));
        let lawn = cut(from.y, to.y);
        let walls = [-8.0, 8.0].map(|z| {
            let share = cut(from.z - z, to.z - z)?;
            let at = from.lerp(to, share);
            (at.x.abs() < 10.0 && at.y < 6.0).then_some(share)
        });
        let first = walls.into_iter().flatten().chain(lawn).reduce(f32::min)?;
        Some(from.lerp(to, first))
    }
}

/// Both sides have both machines and both shields.
struct Garden {
    tools: Tools,
    people: [Person; 2],
    orders: Vec<Order>,
    events: Vec<Event>,
}

impl Garden {
    fn new() -> Self {
        let kit = Kit::new([Item::Cannon, Item::Laser, Item::Mattress, Item::Mirror]);
        Self {
            tools: Tools::with_kits(Owner::BOTH.map(Yard::new), [kit; 2], 1),
            people: [Person::default(); 2],
            orders: Vec::new(),
            events: Vec::new(),
        }
    }

    /// Your machine is loaded or switched on, and goes for a place.
    fn with(item: Item, target: Vec3) -> Self {
        let mut garden = Self::new();
        garden.start(item, target);
        garden
    }

    fn start(&mut self, item: Item, target: Vec3) {
        self.tools.make_ready(YOU, item);
        self.tools.fix_target(THEM, Some(target));
    }

    /// Runs until something happens to a machine.
    fn until(&mut self, item: Item, moment: Moment) {
        let before = self.count(item, moment);
        for _ in 0..7200 {
            self.step();
            if self.count(item, moment) > before {
                return;
            }
        }
        panic!("{item:?} never does {moment:?}");
    }

    fn at(&self, who: Owner, item: Item) -> Vec3 {
        self.tools.body(who, item).expect("it is in the kit").at
    }

    fn whole(&self, who: Owner, item: Item) -> bool {
        self.tools.readiness(who, item) != Readiness::Broken
    }

    /// Puts a person close behind a place.
    fn go_to(&mut self, who: Owner, at: Vec3) {
        let person = &mut self.people[who.index()];
        person.eye = at + Vec3::new(0.0, 1.6, who.sign() * 1.5);
        person.intent.yaw = crate::ahead(who);
    }

    fn step(&mut self) {
        self.tools.step(&self.people, &[], &Walls);
        self.orders.extend_from_slice(self.tools.orders());
        self.events.extend_from_slice(self.tools.events());
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round().max(1.0) as u32 {
            self.step();
        }
    }

    fn act(&mut self, who: Owner) {
        for act in [true, false] {
            self.people[who.index()].intent.act = act;
            self.step();
        }
    }

    /// Lets a person carry a shield to a place, so that they look at `yaw` there.
    fn put(&mut self, who: Owner, item: Item, place: Vec3, yaw: f32) {
        self.go_to(who, self.at(who, item));
        self.act(who);
        assert_eq!(self.tools.holds(who), Some(item));
        let intent = Intent {
            yaw,
            ..Intent::default()
        };
        self.people[who.index()].intent = intent;
        let from = self.people[who.index()].eye;
        for step in 1..=60 {
            let to = place - intent.look() + Vec3::Y * 1.6;
            self.people[who.index()].eye = from.lerp(to, step as f32 / 60.0);
            self.step();
        }
        self.act(who);
        assert_eq!(self.tools.holds(who), None);
        // Out of the way.
        self.people[who.index()].eye = Vec3::new(15.0, 1.6, who.sign() * 9.0);
    }

    fn threat(&self) -> Option<Threat> {
        Owner::BOTH
            .iter()
            .find_map(|side| self.tools.threats(*side).next())
    }

    fn parts(&self, model: Model) -> Vec<Part> {
        let mut parts = Vec::new();
        self.tools.show(&mut parts);
        parts.retain(|part| part.model == model);
        parts
    }

    /// The straight parts of the burning light now.
    fn burns(&self) -> Vec<(Vec3, Vec3)> {
        let burns = self.tools.orders().iter().filter_map(|order| match order {
            Order::Burn { from, to, .. } => Some((*from, *to)),
            _ => None,
        });
        burns.collect()
    }

    fn count(&self, item: Item, moment: Moment) -> usize {
        let is = |event: &&Event| matches!(event, Event::Used { item: i, moment: m, .. } if (*i, *m) == (item, moment));
        self.events.iter().filter(is).count()
    }

    /// Something of the other side meets a shield.
    fn bump(&mut self, who: Owner, item: Item, load: Load) {
        let mut solids = self.tools.solids();
        let (number, _) = solids
            .find(|(_, solid)| (solid.owner, solid.item) == (who, item))
            .expect("it stands there");
        drop(solids);
        self.tools.bumped(number, load);
    }
}

#[test]
fn the_cannon_shoots_one_round_for_each_heap_until_it_is_empty() {
    let mut garden = Garden::with(Item::Cannon, Vec3::new(0.0, 2.0, -8.0));
    let heaps = Item::Cannon.most_loads();
    assert_eq!(garden.tools.ammo(YOU, Item::Cannon), Some([heaps; 2]));
    garden.run(2.0);
    assert_eq!(garden.count(Item::Cannon, Moment::Fires), 3);
    let left = garden.tools.ammo(YOU, Item::Cannon);
    assert_eq!(left, Some([heaps - 1, heaps]));
    let ready = |garden: &Garden| garden.tools.readiness(YOU, Item::Cannon);
    assert!(matches!(ready(&garden), Readiness::Waiting(_)));
    garden.run((Cannon::FILL + 2.0) * heaps as f32);
    assert_eq!(garden.count(Item::Cannon, Moment::Works), heaps as usize);
    assert_eq!(ready(&garden), Readiness::Empty);
    let theirs = garden.tools.readiness(THEM, Item::Cannon);
    assert_eq!(theirs, Readiness::Empty, "nobody has loaded it");
}

#[test]
fn the_laser_warns_for_two_seconds_and_burns_for_four_again_and_again() {
    let target = Vec3::new(3.0, 2.0, -8.0);
    let mut garden = Garden::with(Item::Laser, target);
    garden.run(0.5);
    let threat = garden.threat().expect("it warns");
    assert_eq!(Owner::of_side(threat.at.z), THEM);
    assert!(threat.at.distance(target) < 0.1, "{threat:?}");
    assert_eq!(garden.parts(Model::BeamLine).len(), 1);
    garden.run(Laser::WARM - 0.5 - STEP);
    assert_eq!(garden.orders, []);
    garden.run(2.0 * STEP);
    assert_eq!(garden.threat(), None);
    assert_eq!(garden.parts(Model::Beam).len(), 1);
    garden.run(Laser::BURN);
    let burns = |o: &&Order| matches!(o, Order::Burn { .. });
    let seconds = garden.orders.iter().filter(burns).count() as f32 * STEP;
    assert!((seconds - Laser::BURN).abs() < 0.1, "{seconds} s");
    assert_eq!(garden.parts(Model::Beam), []);
    // Nobody has to come back for the next one.
    garden.until(Item::Laser, Moment::Fires);
    let moments = [Moment::Warns, Moment::Fires, Moment::Ends];
    assert_eq!(moments.map(|m| garden.count(Item::Laser, m)), [2, 2, 1]);
}

#[test]
fn a_mirror_sends_the_beam_back_and_breaks_the_laser() {
    let mut garden = Garden::new();
    let laser = garden.at(YOU, Item::Laser);
    garden.put(THEM, Item::Mirror, laser.with_z(-4.0), PI);
    garden.start(Item::Laser, laser.with_y(1.2).with_z(-8.0));
    garden.run(0.5);
    let threat = garden.threat().expect("it warns");
    assert!(threat.at.z > 0.0, "the owner is warned: {threat:?}");
    garden.until(Item::Laser, Moment::Fires);
    assert_eq!(garden.burns().len(), 2);
    garden.until(Item::Laser, Moment::Ends);
    assert!(!garden.whole(YOU, Item::Laser));
    assert!(garden.whole(THEM, Item::Laser) && garden.whole(THEM, Item::Mirror));
    assert_eq!(garden.count(Item::Mirror, Moment::Stopped), 1);
    assert_eq!(garden.parts(Model::Beam), []);
}

#[test]
fn a_mattress_stops_five_rocks_and_a_mirror_none() {
    let mut garden = Garden::new();
    for _ in 0..5 {
        assert!(garden.whole(THEM, Item::Mattress));
        garden.bump(THEM, Item::Mattress, Load::Rock);
    }
    assert!(!garden.whole(THEM, Item::Mattress));
    garden.bump(THEM, Item::Mirror, Load::Potato);
    assert!(!garden.whole(THEM, Item::Mirror));
    garden.step();
    assert_eq!(
        garden.tools.solids().filter(|s| s.1.owner == THEM).count(),
        0
    );
    // Each takes four seconds to repair.
    for item in [Item::Mattress, Item::Mirror] {
        garden.go_to(THEM, garden.at(THEM, item));
        garden.people[1].intent.act = true;
        garden.run(4.2);
        garden.people[1].intent.act = false;
        garden.step();
        assert!(garden.whole(THEM, item), "{item:?}");
    }
    let jobs: Vec<&Job> = garden.tools.jobs(THEM).collect();
    assert!(jobs.is_empty(), "{jobs:?}");
}
