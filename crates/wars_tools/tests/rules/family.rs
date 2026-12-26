//! Somebody of your family helps you: by the same rules, and with your things.

use wars_core::{Owner, Who};
use wars_tools::{
    Event, Item, Job, JobKind, Kit, Load, MOST_PLANKS, Order, Person, STEP, Supply, Tool, Tools,
    Use, Vec3, World, Yard,
};

struct Lawn;

impl World for Lawn {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        (from.y > 0.0 && to.y <= 0.0).then(|| from.lerp(to, from.y / (from.y - to.y)))
    }
}

const YOU: Owner = Owner::You;
const GRANDPA: Who = Who::Family(0);

struct Garden {
    tools: Tools,
    you: Person,
    grandpa: Person,
    jobs: Vec<Job>,
    events: Vec<Event>,
    orders: Vec<Order>,
}

impl Garden {
    fn new(items: &[Item]) -> Self {
        let kits = [Kit::new(items.iter().copied()), Kit::new([])];
        let person = |x| Person {
            eye: Vec3::new(x, Person::EYES, 3.0),
            coins: 500,
            ..Person::default()
        };
        Self {
            tools: Tools::with_kits(Owner::BOTH.map(Yard::new), kits, 5),
            you: person(0.0),
            grandpa: person(2.0),
            jobs: Vec::new(),
            events: Vec::new(),
            orders: Vec::new(),
        }
    }

    fn run(&mut self, seconds: f32) {
        let them = Person {
            eye: Vec3::new(0.0, Person::EYES, -4.0),
            ..Person::default()
        };
        for _ in 0..(seconds / STEP).round().max(1.0) as u32 {
            let people = [self.you, them];
            self.tools
                .step_with(&people, &[self.grandpa], &self.jobs, &Lawn);
            self.events.extend(self.tools.events());
            self.orders.extend(self.tools.orders());
        }
    }

    fn launched(&self, what: Load) -> usize {
        let one = |o: &&Order| matches!(o, Order::Launch { load, owner: YOU, .. } if *load == what);
        self.orders.iter().filter(one).count()
    }

    fn body(&self, item: Item) -> Vec3 {
        self.tools.body(YOU, item).expect("it stands there").at
    }
}

fn beside(at: Vec3) -> Vec3 {
    at + Vec3::new(0.0, Person::EYES, 1.0)
}

#[test]
fn both_throw_rocks_at_the_same_time() {
    let mut garden = Garden::new(&[]);
    for fire in [true, false] {
        garden.you.intent.fire = fire;
        garden.grandpa.intent.fire = fire;
        garden.run(0.5);
    }
    assert_eq!(garden.launched(Load::Rock), 2);
    for who in [Who::You, GRANDPA] {
        let threw = |e: &&Event| matches!(e, Event::Threw { who: by, .. } if *by == who);
        assert_eq!(garden.events.iter().filter(threw).count(), 1, "{who:?}");
    }
}

#[test]
fn a_tool_works_for_one_person_at_a_time() {
    let mut garden = Garden::new(&[Item::Gnomes]);
    let gnomes = Tool::Item(Item::Gnomes);
    garden.you.intent.tool = gnomes;
    garden.grandpa.intent.tool = gnomes;
    garden.run(STEP);
    assert_eq!(garden.tools.user(YOU, Item::Gnomes), Some(Who::You));
    garden.grandpa.intent.fire = true;
    garden.run(0.2);
    assert_eq!(garden.tools.user(YOU, Item::Gnomes), Some(GRANDPA));
    garden.you.intent.fire = true;
    garden.run(0.2);
    assert_eq!(garden.tools.user(YOU, Item::Gnomes), Some(GRANDPA));
    garden.grandpa.intent.fire = false;
    garden.run(0.5);
    assert_eq!(garden.tools.user(YOU, Item::Gnomes), Some(Who::You));
}

#[test]
fn a_held_machine_is_not_offered_to_somebody_else_and_breaks_for_them() {
    let slingshot = Item::Slingshot;
    let mut garden = Garden::new(&[slingshot]);
    let at = garden.body(slingshot);
    garden.you.eye = beside(at);
    garden.grandpa.eye = beside(at);
    garden.grandpa.intent.act = true;
    garden.run(STEP);
    garden.grandpa.intent.act = false;
    garden.run(STEP);
    assert_eq!(garden.tools.holds(GRANDPA), Some(slingshot));
    assert_eq!(garden.tools.offer(GRANDPA), Some(Use::LetGo(slingshot)));
    assert_eq!(garden.tools.holds(YOU), None);
    assert_ne!(garden.tools.offer(YOU), Some(Use::TakeHold(slingshot)));

    garden.tools.hit(Load::Piano, at);
    assert_eq!(garden.tools.holds(GRANDPA), None);
}

#[test]
fn each_carries_their_own_and_leaves_things_only_if_told() {
    let mut garden = Garden::new(&[Item::Catapult]);
    garden.run(1.0);
    let first = garden.tools.lying(YOU)[0].at;
    garden.grandpa.eye = first + Vec3::Y * Person::EYES;
    garden.grandpa.intent.leaves = true;
    garden.run(0.5);
    assert_eq!(garden.tools.carries(GRANDPA, Supply::Stones), 0);
    garden.grandpa.intent.leaves = false;
    garden.run(STEP);
    assert_eq!(garden.tools.carries(GRANDPA, Supply::Stones), 1);
    assert_eq!(garden.tools.carries(YOU, Supply::Stones), 0);

    garden.grandpa.eye = beside(garden.tools.catapult(YOU).at);
    garden.grandpa.intent.leaves = true;
    garden.grandpa.intent.act = true;
    garden.run(STEP);
    assert_eq!(garden.tools.carries(GRANDPA, Supply::Stones), 0);
    assert_eq!(
        garden.tools.ammo(YOU, Item::Catapult).map(|a| a[0]),
        Some(1)
    );
}

#[test]
fn they_nail_with_their_own_planks_and_nobody_hears_their_refusals() {
    let mut garden = Garden::new(&[]);
    let hole = |id| Job {
        id,
        owner: YOU,
        kind: JobKind::Hole,
        at: Vec3::new(2.0, 1.4, 4.5),
        out: Vec3::NEG_Z,
    };
    garden.grandpa.eye = Vec3::new(2.0, Person::EYES, 3.2);
    garden.grandpa.intent.yaw = std::f32::consts::PI;
    garden.grandpa.intent.act = true;
    for id in 0..=MOST_PLANKS {
        garden.jobs = vec![hole(id)];
        let patched = |g: &Garden| {
            let patch = |o: &&Order| matches!(o, Order::Patch { .. });
            g.orders.iter().filter(patch).count() as u32
        };
        let before = patched(&garden);
        for _ in 0..600 {
            garden.run(STEP);
            if patched(&garden) > before {
                break;
            }
        }
        garden.jobs.clear();
        garden.grandpa.intent.act = false;
        garden.run(STEP);
        garden.grandpa.intent.act = true;
        assert_eq!(patched(&garden), (id + 1).min(MOST_PLANKS));
    }
    assert_eq!(garden.tools.planks(GRANDPA), 0);
    assert_eq!(garden.tools.planks(YOU), MOST_PLANKS);
    let refused = |e: &&Event| matches!(e, Event::Refused { .. });
    assert_eq!(garden.events.iter().filter(refused).count(), 0);
}

#[test]
fn a_call_costs_your_coins() {
    let mut garden = Garden::new(&[Item::Plane]);
    garden.grandpa.intent.tool = Tool::PLANE;
    garden.grandpa.intent.pitch = -0.15;
    garden.run(STEP);
    garden.grandpa.intent.fire = true;
    garden.run(STEP);
    let paid = |o: &&Order| matches!(o, Order::Pay { owner: YOU, .. });
    assert_eq!(garden.orders.iter().filter(paid).count(), 1);
}
