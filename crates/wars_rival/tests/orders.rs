//! Your family does what you ask, and nothing else.

mod common;

use common::{Plot, tools_with_kits, yard};
use wars_core::{Owner, Who};
use wars_rival::{Character, Command, Doing, Foe, Rival, Scene};
use wars_tools::{Item, Job, JobKind, Kit, Load, Order, Person, STEP, Supply, Tool, Tools, Vec3};

const YOU: Owner = Owner::You;
const GRANDPA: Who = Who::Family(0);
/// Walls of the neighbour's house, and a place in its roof.
const TARGETS: [Vec3; 3] = [
    Vec3::new(-3.0, 1.5, -8.0),
    Vec3::new(3.0, 1.5, -8.0),
    Vec3::new(0.0, 6.0, -11.0),
];

struct Garden {
    helper: Rival,
    tools: Tools,
    foe: Foe,
    coins: u32,
    targets: Vec<Vec3>,
    jobs: Vec<Job>,
    orders: Vec<Order>,
}

impl Garden {
    fn new(who: Character, items: &[Item]) -> Self {
        // These tests are about what they do, so the balance does not matter here.
        let who = Character {
            rest: (1.7, 1.7),
            spread: 1.6,
            ..who
        };
        Self {
            helper: Rival::helper(0, who, yard(YOU), 3),
            tools: tools_with_kits(1, [Kit::new(items.iter().copied()), Kit::new([])]),
            foe: Foe {
                at: Vec3::new(0.0, 0.0, -5.0),
                safe: false,
            },
            coins: 500,
            targets: TARGETS.to_vec(),
            jobs: Vec::new(),
            orders: Vec::new(),
        }
    }

    fn step(&mut self) {
        let scene = Scene {
            foe: self.foe,
            damage: 0.0,
            foe_damage: 0.0,
            coins: self.coins,
            targets: &self.targets,
            tools: &self.tools,
        };
        let helper = self.helper.step(&scene, &Plot);
        // You stand far from everything.
        let you = Person {
            eye: Vec3::new(11.0, Person::EYES, 19.0),
            ..Person::default()
        };
        let them = Person {
            eye: self.foe.at + Vec3::Y * Person::EYES,
            ..Person::default()
        };
        self.tools
            .step_with(&[you, them], &[helper], &self.jobs, &Plot);
        self.orders.extend(self.tools.orders());
        for order in self.tools.orders() {
            match order {
                Order::Patch { job, .. } | Order::Prop { job, .. } => {
                    self.jobs.retain(|one| one.id != *job);
                }
                _ => {}
            }
        }
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP) as u32 {
            self.step();
        }
    }

    /// The way of everything that flew, on the lawn.
    fn shots(&self, what: Load) -> Vec<Vec3> {
        let shots = self.orders.iter().filter_map(|order| match order {
            Order::Launch {
                load,
                owner: YOU,
                velocity,
                ..
            } if *load == what => Some(*velocity),
            _ => None,
        });
        shots.collect()
    }

    fn attack(&mut self, tool: Tool, at: Vec3) {
        self.helper.ask(Command::Attack { tool, at });
    }
}

#[test]
fn they_do_nothing_until_you_ask() {
    let mut garden = Garden::new(Character::grandpa(), &[Item::Catapult]);
    let start = garden.helper.view().at;
    garden.run(40.0);
    assert!(garden.orders.is_empty());
    assert_eq!(garden.helper.view().at, start);
    assert_eq!(garden.tools.carries(GRANDPA, Supply::Stones), 0);
}

#[test]
fn they_attack_the_place_that_you_show_them_until_it_is_gone() {
    for who in [Character::grandpa(), Character::son()] {
        let mut garden = Garden::new(who, &[]);
        garden.attack(Tool::Rocks, TARGETS[0] + Vec3::X * 0.8);
        garden.run(30.0);
        let shots = garden.shots(Load::Rock);
        assert!((5..25).contains(&shots.len()), "{} rocks", shots.len());
        let from = garden.helper.view().at;
        assert!(
            from.distance(yard(YOU).start) < 0.1,
            "they see it from here"
        );
        assert!(garden.helper.command().is_some());

        garden.targets.remove(0);
        garden.run(4.0);
        assert_eq!(
            garden.helper.command(),
            None,
            "they wait for the next place"
        );
        garden.orders.clear();
        garden.run(20.0);
        assert!(garden.shots(Load::Rock).is_empty());
    }
}

#[test]
fn they_use_your_tool_and_throw_rocks_while_it_is_not_ready() {
    let mut garden = Garden::new(Character::son(), &[Item::Gnomes, Item::Hose]);
    garden.attack(Tool::Item(Item::Gnomes), TARGETS[1]);
    garden.run(60.0);
    let gnomes = garden.shots(Load::Gnome).len();
    let rocks = garden.shots(Load::Rock).len();
    assert!(
        gnomes >= 3 && rocks >= 1,
        "{gnomes} gnomes and {rocks} rocks"
    );
}

#[test]
fn they_fire_the_slingshot_and_let_go_of_it_for_something_else() {
    let mut garden = Garden::new(Character::son(), &[Item::Slingshot]);
    let slingshot = Item::Slingshot;
    garden.attack(Tool::Item(slingshot), TARGETS[1]);
    garden.run(20.0);
    assert!(garden.shots(Load::FlowerPot).len() >= 2);
    garden.helper.ask(Command::Repair);
    garden.run(2.0);
    assert_eq!(garden.tools.holds(GRANDPA), None);
}

#[test]
fn one_order_is_one_call() {
    let mut garden = Garden::new(Character::grandpa(), &[Item::Plane]);
    garden.attack(Tool::PLANE, TARGETS[1]);
    garden.run(60.0);
    let paid = |o: &&Order| matches!(o, Order::Pay { owner: YOU, .. });
    assert_eq!(garden.orders.iter().filter(paid).count(), 1);
    assert!(garden.shots(Load::Rock).len() > 3, "then they throw rocks");
}

#[test]
fn they_pester_the_neighbour_but_not_on_the_ground() {
    let mut garden = Garden::new(Character::son(), &[]);
    garden.helper.ask(Command::Pester);
    garden.run(15.0);
    let before = garden.shots(Load::Rock).len();
    assert!(before > 4, "{before}");
    garden.foe.safe = true;
    garden.run(1.0);
    garden.orders.clear();
    garden.run(5.0);
    assert!(garden.shots(Load::Rock).is_empty());
}

#[test]
fn they_keep_the_machines_going() {
    let mut garden = Garden::new(Character::son(), &[Item::Catapult, Item::Laser]);
    garden.helper.ask(Command::Machines);
    // It takes more than half a minute to wind up again.
    garden.run(60.0);
    assert!(garden.tools.is_on(YOU, Item::Laser));
    let stones = garden.shots(Load::Stone).len();
    assert!(stones >= 2, "{stones} stones");
    assert!(garden.shots(Load::Rock).is_empty());

    garden
        .tools
        .hit(Load::Piano, garden.tools.catapult(YOU).middle());
    assert_eq!(garden.tools.jobs(YOU).count(), 0);
    garden.run(1.0);
    assert_eq!(garden.tools.jobs(YOU).count(), 1);
    garden.run(20.0);
    assert_eq!(garden.tools.jobs(YOU).count(), 0, "they repaired it");
}

#[test]
fn they_repair_and_fetch_planks_for_it() {
    let mut garden = Garden::new(Character::grandpa(), &[]);
    let hole = |id: u32| Job {
        id,
        owner: YOU,
        kind: JobKind::Hole,
        at: Vec3::new(id as f32 - 3.0, 1.4, 8.0),
        out: Vec3::NEG_Z,
    };
    garden.jobs = (0..6).map(hole).collect();
    garden.helper.ask(Command::Repair);
    garden.run(5.0);
    assert!(!garden.helper.is_idle());
    garden.run(115.0);
    assert!(garden.helper.is_idle());
    assert!(garden.jobs.is_empty(), "{} are left", garden.jobs.len());
    assert!(garden.helper.command().is_some(), "they look out for more");
}

#[test]
fn they_step_aside_instead_of_throwing_at_your_back() {
    let mut garden = Garden::new(Character::grandpa(), &[]);
    let start = yard(YOU).start;
    let you = start + (TARGETS[0] - start).with_y(0.0).normalize() * 2.0;
    garden.helper.mind([you]);
    garden.attack(Tool::Rocks, TARGETS[0]);
    garden.run(20.0);
    assert!(garden.shots(Load::Rock).len() > 2);
    for order in &garden.orders {
        if let Order::Launch { at, velocity, .. } = order {
            let way = velocity.with_y(0.0).normalize();
            let friend = (you - at).with_y(0.0);
            let aside = (friend - way * friend.dot(way)).length();
            assert!(friend.dot(way) < 0.0 || aside > 0.6, "{aside} m beside you");
        }
    }
}

#[test]
fn a_new_order_works_at_once_and_a_fall_does_not_make_them_forget() {
    let mut garden = Garden::new(Character::son(), &[]);
    garden.attack(Tool::Rocks, TARGETS[0]);
    garden.run(5.0);
    assert!(garden.helper.knock_over());
    garden.run(1.0);
    assert_eq!(garden.helper.view().doing, Doing::Down);
    garden.attack(Tool::Rocks, TARGETS[1]);
    garden.orders.clear();
    garden.run(8.0);
    let shots = garden.shots(Load::Rock);
    assert!(!shots.is_empty());
    assert!(shots.iter().all(|way| way.x > 0.0), "at the new place");
}

#[test]
fn before_the_fight_they_gather_but_neither_attack_nor_start_a_machine() {
    let mut garden = Garden::new(Character::son(), &[Item::Catapult]);
    garden.helper.keep_peace();
    garden.attack(Tool::Rocks, TARGETS[0]);
    garden.run(10.0);
    assert!(garden.shots(Load::Rock).is_empty());
    garden.helper.ask(Command::Machines);
    garden.run(40.0);
    assert!(garden.tools.carries(GRANDPA, Supply::Stones) > 0);
    assert!(garden.shots(Load::Stone).is_empty());

    garden.attack(Tool::Rocks, TARGETS[0]);
    garden.helper.end_peace(0.0);
    garden.run(10.0);
    assert!(
        !garden.shots(Load::Rock).is_empty(),
        "the order still counts"
    );
}
