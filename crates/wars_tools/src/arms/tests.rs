use std::f32::consts::{FRAC_PI_4, PI};

use wars_core::Owner;

use super::*;
use crate::{
    Effect, Event, Intent, Item, Job, Kit, Load, Model, Moment, Order, Part, Person, Readiness,
    Threat, Tools, Use, World, Yard, aim::landing,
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
        for _ in 0..2400 {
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

    fn end(&self) -> Vec3 {
        self.burns().last().expect("it burns").1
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
fn potatoes_hit_the_place_that_the_cannon_chose() {
    for target in [
        Vec3::new(-4.0, 1.0, -8.0),
        Vec3::new(-3.0, 5.0, -8.0),
        Vec3::new(4.5, 0.6, -8.0),
    ] {
        let mut garden = Garden::with(Item::Cannon, target);
        garden.until(Item::Cannon, Moment::Works);
        assert_eq!(garden.orders.len(), 3);
        for order in &garden.orders {
            let Order::Launch {
                load: Load::Potato,
                at,
                velocity,
                ..
            } = *order
            else {
                panic!("a potato, not {order:?}");
            };
            let landed = landing(&Walls, at, velocity);
            assert!(landed.at.distance(target) < 0.3, "{landed:?} at {target}");
            assert!(landed.seconds < 0.7);
        }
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
    let seconds = garden.orders.len() as f32 * STEP;
    assert!((seconds - Laser::BURN).abs() < 0.1, "{seconds} s");
    assert_eq!(garden.parts(Model::Beam), []);
    // Nobody has to come back for the next one.
    garden.until(Item::Laser, Moment::Fires);
    let moments = [Moment::Warns, Moment::Fires, Moment::Ends];
    assert_eq!(moments.map(|m| garden.count(Item::Laser, m)), [2, 2, 1]);
}

#[test]
fn a_burning_beam_moves_slowly_over_the_house() {
    for x in [-4.0, 4.0] {
        let mut garden = Garden::with(Item::Laser, Vec3::new(x, 2.0, -8.0));
        garden.until(Item::Laser, Moment::Fires);
        let from = garden.end();
        garden.run(1.0);
        let moved = from.distance(garden.end());
        assert!((1.0..5.0).contains(&moved), "{moved} m in a second");
        garden.run(Laser::BURN - 1.5);
        assert!(garden.end().x.abs() < 10.0, "{}", garden.end());
        let closer = garden.end().x * x.signum() < from.x * x.signum();
        assert!(closer, "from {from} to {}", garden.end());
    }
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
fn a_turned_mirror_sends_the_beam_aside() {
    let mut garden = Garden::new();
    let laser = garden.at(YOU, Item::Laser);
    let place = laser.with_z(-4.0);
    garden.put(THEM, Item::Mirror, place, PI + FRAC_PI_4);
    garden.start(Item::Laser, place.with_y(1.2).with_z(-8.0));
    garden.until(Item::Laser, Moment::Fires);
    let [(_, turn), (_, end)] = garden.burns()[..] else {
        panic!("{:?}", garden.burns());
    };
    assert!(turn.distance(place.with_y(1.2)) < 0.3, "{turn}");
    assert!((end.z - turn.z).abs() < 3.0, "{end}");
    assert!((end.x - turn.x).abs() > 20.0, "{end}");
}

#[test]
fn a_mattress_stops_a_beam_until_it_burns_through() {
    let mut garden = Garden::new();
    let laser = garden.at(YOU, Item::Laser);
    garden.put(THEM, Item::Mattress, laser.with_z(-4.0), PI);
    garden.start(Item::Laser, laser.with_y(1.2).with_z(-8.0));
    garden.until(Item::Laser, Moment::Fires);
    garden.run(0.3);
    assert!((garden.end().z + 4.0).abs() < 0.2, "{}", garden.end());
    garden.run(2.5);
    assert!(!garden.whole(THEM, Item::Mattress));
    assert!((garden.end().z + 8.0).abs() < 0.1, "{}", garden.end());
}

#[test]
fn a_beam_sits_on_what_it_draws() {
    let mut garden = Garden::with(Item::Laser, Vec3::new(4.0, 5.0, -8.0));
    garden.until(Item::Laser, Moment::Fires);
    let ([part], (from, to)) = (&garden.parts(Model::Beam)[..], garden.burns()[0]) else {
        panic!("one straight beam");
    };
    // The top of an upright thing, after its front has gone up by `pitch`.
    let top = crate::aim::launch(part.yaw, part.pitch + std::f32::consts::FRAC_PI_2, 1.0);
    assert!((part.at + top * part.stretch).distance(to) < 0.01);
    assert_eq!(part.at, from);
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

#[test]
fn two_potatoes_break_a_machine() {
    let mut garden = Garden::new();
    let at = garden.at(THEM, Item::Cannon) + Vec3::Y;
    garden.tools.hit(Load::Potato, at);
    assert!(garden.whole(THEM, Item::Cannon));
    garden.tools.hit(Load::Potato, at);
    assert!(!garden.whole(THEM, Item::Cannon));
}

#[test]
fn a_shield_goes_where_its_owner_looks_and_stays_on_their_side() {
    let mut garden = Garden::new();
    let place = Vec3::new(1.0, 0.0, 3.0);
    garden.put(YOU, Item::Mattress, place, 0.0);
    let at = garden.at(YOU, Item::Mattress);
    assert!(at.distance(place) < 1e-3, "{at}");
    garden.put(YOU, Item::Mattress, place.with_z(-0.5), 0.0);
    assert!(garden.at(YOU, Item::Mattress).z > 0.5);
    // In front of a wall, not in it.
    garden.put(YOU, Item::Mirror, place.with_z(8.5), PI);
    let at = garden.at(YOU, Item::Mirror);
    assert!((7.6..7.9).contains(&at.z), "{at}");
}

#[test]
fn a_carried_shield_goes_along_and_stops_nothing() {
    let mut garden = Garden::new();
    let stopping = |garden: &Garden| garden.tools.solids().count();
    assert_eq!(stopping(&garden), 4);
    let at = garden.at(YOU, Item::Mirror);
    garden.go_to(YOU, at);
    garden.step();
    assert_eq!(garden.tools.offer(YOU), Some(Use::TakeHold(Item::Mirror)));
    garden.act(YOU);
    assert_eq!(stopping(&garden), 3);
    assert_eq!(garden.tools.stand(YOU), None, "its owner walks freely");
    for _ in 0..60 {
        garden.people[0].eye.x += 0.05;
        garden.step();
    }
    assert_eq!(garden.tools.holds(YOU), Some(Item::Mirror));
    assert!(garden.at(YOU, Item::Mirror).x > at.x + 2.5);
    // Whoever falls over drops it.
    garden.people[0].down = true;
    garden.run(2.0 * STEP);
    assert_eq!((garden.tools.holds(YOU), stopping(&garden)), (None, 4));
}

#[test]
fn a_beam_singes_machines_beside_it_but_no_mirror() {
    let mut garden = Garden::new();
    for item in [Item::Cannon, Item::Mirror] {
        let at = garden.at(THEM, item) + Vec3::Y * 0.9;
        let aside = Vec3::X * 3.0;
        let (from, to) = (at - aside, at + aside);
        for _ in 0..4 {
            garden.tools.apply(Effect::Singe {
                from,
                to,
                reach: 0.7,
            });
        }
    }
    assert!(!garden.whole(THEM, Item::Cannon));
    assert!(garden.whole(THEM, Item::Mirror));
    assert!(garden.whole(THEM, Item::Laser));
}
