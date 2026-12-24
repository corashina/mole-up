//! Trucks, cranes, couriers and planes of both sides at once. None may go through another.

use wars_core::Owner;
use wars_tools::{
    Event, Item, Kit, Load, Model, Moment, Part, Person, Solid, Tool, Tools, Vec3, Weapon, World,
    Yard, aim::aim,
};

const CALLS: [Item; 4] = [Item::Crane, Item::WaterTruck, Item::Pizza, Item::Plane];
/// Half the size of a courier on the scooter, and of the ball of a crane, in metres.
const COURIER: Vec3 = Vec3::new(0.9, 1.0, 0.4);
const BALL: Vec3 = Vec3::splat(0.6);
const TOUCH: Vec3 = Vec3::splat(0.4);
/// Half the size of a plane. It may fly in any direction.
const PLANE: Vec3 = Vec3::new(5.0, 1.8, 5.0);

/// Flat lawn, and nothing else.
struct Lawn;

impl World for Lawn {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        (to.y < 0.0).then(|| from.lerp(to, from.y / (from.y - to.y)))
    }
}

/// The same numbers in every run.
struct Dice(u32);

impl Dice {
    fn below(&mut self, most: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) % most
    }

    fn between(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.below(1000) as f32 / 999.0
    }
}

struct Street {
    tools: Tools,
    people: [Person; 2],
    seconds: f32,
    /// The fight has ended.
    over: bool,
    /// Vehicles in the step before.
    before: Vec<(u32, Solid)>,
}

impl Street {
    fn new() -> Self {
        let kit = Kit::new(CALLS);
        let person = |owner: Owner| Person {
            eye: Vec3::new(0.0, 1.6, 4.0 * owner.sign()),
            coins: 1_000_000,
            ..Person::default()
        };
        Self {
            tools: Tools::with_kits(Owner::BOTH.map(Yard::new), [kit; 2], 1),
            people: Owner::BOTH.map(person),
            seconds: 0.0,
            over: false,
            before: Vec::new(),
        }
    }

    fn call(&mut self, who: Owner, item: Item, target: Vec3) {
        let person = &mut self.people[who.index()];
        let look = aim(Weapon::Phone, person.eye, target).expect("in sight");
        person.intent.yaw = look.yaw;
        person.intent.pitch = look.pitch;
        person.intent.tool = Tool::Item(item);
        self.step();
        self.people[who.index()].intent.fire = true;
        self.step();
        self.people[who.index()].intent.fire = false;
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / wars_tools::STEP) as u32 {
            self.step();
        }
    }

    fn step(&mut self) {
        self.seconds += wars_tools::STEP;
        if self.over {
            self.tools.rest(&self.people, &Lawn);
            assert_eq!(self.tools.orders(), [], "it does something after the end");
        } else {
            self.tools.step(&self.people, &[], &Lawn);
        }
        self.check();
    }

    fn vehicles(&self) -> Vec<(u32, Solid)> {
        self.tools.solids().collect()
    }

    /// Nothing is inside another thing, and nothing jumps.
    fn check(&mut self) {
        let vehicles = self.vehicles();
        let mut parts = Vec::new();
        self.tools.show(&mut parts);
        let all = |model: Model| -> Vec<Part> {
            parts.iter().filter(|p| p.model == model).copied().collect()
        };
        let when = self.seconds;
        let called = self.tools.events().iter().any(|event| {
            let Event::Used { moment, .. } = event else {
                return false;
            };
            *moment == Moment::Called
        });
        for (i, (id, one)) in vehicles.iter().enumerate() {
            for (_, other) in &vehicles[i + 1..] {
                let inside = meet((one.at, one.half), (other.at, other.half));
                assert!(!inside, "{one:?} is in {other:?} after {when} s");
            }
            for ball in all(Model::WreckingBall) {
                // It may touch the side of a cab, which can be its own.
                let inside = meet((ball.at, BALL), (one.at, one.half - TOUCH));
                assert!(
                    !inside,
                    "a ball at {} is in {one:?} after {when} s",
                    ball.at
                );
            }
            for courier in all(Model::Courier) {
                let middle = courier.at + Vec3::Y * COURIER.y;
                let inside = meet((middle, COURIER), (one.at, one.half));
                assert!(!inside, "{} rides into {one:?} after {when} s", courier.at);
            }
            let before = self.before.iter().find(|(old, _)| old == id);
            if let Some((_, before)) = before.filter(|_| !called) {
                let way = before.at.distance(one.at);
                assert!(way < 0.6, "{one:?} jumps {way} m after {when} s");
            }
        }
        let planes: Vec<_> = self.tools.planes().map(|one| one.position(1.0)).collect();
        for (i, one) in planes.iter().enumerate() {
            for other in &planes[i + 1..] {
                assert!(!meet((*one, PLANE), (*other, PLANE)), "after {when} s");
            }
        }
        self.before = vehicles;
    }
}

/// Whether two boxes along the axes, by middle and half size, share some space.
fn meet(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> bool {
    (a.0 - b.0).abs().cmplt(a.1 + b.1).all()
}

#[test]
fn the_truck_and_the_crane_of_one_caller_stop_one_behind_the_other() {
    for (first, second) in [
        (Item::Crane, Item::WaterTruck),
        (Item::WaterTruck, Item::Crane),
    ] {
        for owner in Owner::BOTH {
            let mut street = Street::new();
            let target = Vec3::new(4.0, 0.0, -9.0 * owner.sign());
            street.call(owner, first, target);
            street.run(0.5);
            street.call(owner, second, target);
            street.run(9.0);
            assert_eq!(street.vehicles().len(), 2, "{first:?} first, for {owner:?}");
            street.run(60.0);
            assert_eq!(street.vehicles().len(), 0);
        }
    }
}

#[test]
fn all_that_both_sides_can_call_at_once_keeps_apart() {
    let mut street = Street::new();
    for item in CALLS {
        for owner in Owner::BOTH {
            street.call(owner, item, Vec3::new(5.0, 0.0, -9.0 * owner.sign()));
        }
    }
    street.run(60.0);
}

/// Six hours of calls at random times and places, while rocks chase some of the drivers away.
#[test]
fn nothing_on_the_road_ever_goes_through_another() {
    let mut most = 0;
    for seed in 0..100 {
        let mut dice = Dice(seed);
        let mut street = Street::new();
        for _ in 0..60 {
            let owner = Owner::BOTH[dice.below(2) as usize];
            let item = CALLS[dice.below(4) as usize];
            let x = dice.between(-9.0, 9.0);
            let z = dice.between(2.0, 22.0) * -owner.sign();
            street.call(owner, item, Vec3::new(x, 0.0, z));
            let wait = dice.between(0.0, 5.0);
            street.run(wait);
            let vehicles = street.vehicles();
            most = most.max(vehicles.len());
            if !vehicles.is_empty() && dice.below(5) == 0 {
                let (id, _) = vehicles[dice.below(vehicles.len() as u32) as usize];
                for _ in 0..4 {
                    street.tools.bumped(id, Load::Rock);
                }
            }
        }
    }
    assert_eq!(most, 4, "all four at once at some time");
}

#[test]
fn all_that_is_on_the_road_leaves_after_the_end() {
    for seed in 0..40 {
        let mut dice = Dice(seed);
        let mut street = Street::new();
        for item in CALLS {
            for owner in Owner::BOTH {
                let x = dice.between(-9.0, 9.0);
                street.call(owner, item, Vec3::new(x, 0.0, -9.0 * owner.sign()));
                street.run(dice.between(0.0, 3.0));
            }
        }
        street.over = true;
        street.run(60.0);
        assert_eq!(street.vehicles(), []);
        assert_eq!(street.tools.planes().count(), 0);
        let mut parts = Vec::new();
        street.tools.show(&mut parts);
        assert!(parts.iter().all(|part| part.model != Model::Courier));
    }
}
