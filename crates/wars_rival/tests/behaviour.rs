//! One habit of the neighbour at a time.

mod common;

use common::{Plot, tools, yard};
use wars_core::Owner;
use wars_rival::{Character, Doing, Foe, Rival, Scene};
use wars_tools::{
    Intent, Item, Job, JobKind, Kit, Load, Order, Person, STEP, Supply, Tools, Vec3, World,
};

const ME: Owner = Owner::Neighbour;
const TARGETS: [Vec3; 3] = [
    Vec3::new(-2.0, 1.5, 8.0),
    Vec3::new(2.0, 1.5, 8.0),
    Vec3::new(0.0, 6.0, 11.0),
];

/// The neighbour on the plot, with a player who does what a test wants.
struct Garden {
    rival: Rival,
    tools: Tools,
    foe: Foe,
    player: Person,
    foe_damage: f32,
    coins: u32,
    jobs: Vec<Job>,
    orders: Vec<Order>,
    intent: Intent,
}

impl Garden {
    fn new(seed: u64) -> Self {
        Self::with(Character::pensioner(), seed)
    }

    fn with(who: Character, seed: u64) -> Self {
        Self {
            rival: Rival::new(ME, who, yard(ME), seed),
            tools: tools(1),
            foe: Foe {
                at: Vec3::new(0.0, 0.0, 6.0),
                safe: false,
            },
            player: Person::default(),
            foe_damage: 0.0,
            coins: 0,
            jobs: Vec::new(),
            orders: Vec::new(),
            intent: Intent::default(),
        }
    }

    fn step(&mut self, world: &impl World) {
        let scene = Scene {
            foe: self.foe,
            damage: 0.0,
            foe_damage: self.foe_damage,
            coins: self.coins,
            targets: &TARGETS,
            tools: &self.tools,
        };
        let person = self.rival.step(&scene, world);
        self.intent = person.intent;
        self.tools.step(&[self.player, person], &self.jobs, world);
        self.orders.extend(self.tools.orders());
        for order in self.tools.orders() {
            if let Order::Patch { job, .. } = order {
                self.jobs.retain(|j| j.id != *job);
            }
        }
    }

    /// Runs for this many seconds, and counts the steps in which `check` was true.
    fn count(&mut self, seconds: f32, mut check: impl FnMut(&Self) -> bool) -> usize {
        (0..(seconds / STEP) as u32)
            .filter(|_| {
                self.step(&Plot);
                check(self)
            })
            .count()
    }

    fn run(&mut self, seconds: f32) {
        self.count(seconds, |_| false);
    }

    fn at(&self) -> Vec3 {
        self.rival.view().at
    }

    fn doing(&self) -> Doing {
        self.rival.view().doing
    }
}

fn hole() -> Job {
    Job {
        id: 4,
        owner: ME,
        kind: JobKind::Hole,
        at: Vec3::new(-2.0, 1.0, -8.0),
        out: Vec3::Z,
    }
}

#[test]
fn nobody_attacks_in_the_first_ten_seconds() {
    for seed in 0..20 {
        let mut garden = Garden::new(seed);
        garden.coins = 500;
        let early = |g: &Garden| g.intent.fire || !g.tools.orders().is_empty();
        assert_eq!(garden.count(9.9, early), 0);
        // Somebody who loads the catapult first throws nothing for a while.
        let attacks = garden.count(15.0, |g| g.intent.fire || !g.tools.orders().is_empty());
        assert!(attacks > 0, "in game {seed}");
    }
}

#[test]
fn a_repair_goes_on_until_the_hole_is_closed() {
    for seed in 0..20 {
        let mut garden = Garden::new(seed);
        garden.jobs.push(hole());
        garden.count(60.0, |g| {
            assert!(!g.intent.act || g.doing() != Doing::Standing || g.jobs.is_empty());
            false
        });
        assert!(garden.jobs.is_empty(), "the hole is still there");
        assert_eq!(garden.tools.planks(ME), 2);
        assert_ne!(garden.doing(), Doing::Repairing);
    }
}

#[test]
fn a_broken_catapult_is_put_together_again() {
    let mut garden = Garden::new(5);
    garden.run(1.0);
    let place = garden.tools.catapult(ME).middle();
    garden.tools.hit(Load::Piano, place);
    assert_eq!(garden.tools.jobs(ME).count(), 0, "listed in the next step");
    garden.run(0.1);
    assert_eq!(garden.tools.jobs(ME).count(), 1);
    garden.run(40.0);
    assert_eq!(garden.tools.jobs(ME).count(), 0);
}

#[test]
fn a_cracking_room_close_by_comes_before_everything_else() {
    let mut saved = 0;
    for seed in 0..20 {
        let mut garden = Garden::new(seed);
        garden.run(15.0 + seed as f32);
        // Beside them, inside the house.
        let at = Vec3::new(garden.at().x.clamp(-4.0, 4.0), 1.6, -8.6);
        garden.jobs.push(Job {
            id: 9,
            kind: JobKind::Cracking,
            at,
            out: Vec3::Y,
            ..hole()
        });
        garden.run(5.0);
        let props = |o: &Order| matches!(o, Order::Prop { job: 9, .. });
        saved += usize::from(garden.orders.iter().any(props));
    }
    assert!(saved >= 15, "saved only {saved} of 20 rooms");
}

#[test]
fn a_hit_knocks_over_once_and_two_hits_send_the_neighbour_into_hiding() {
    let mut hid = 0;
    for seed in 0..20 {
        let mut garden = Garden::new(seed);
        garden.run(1.0);
        assert!(garden.rival.knock_over());
        let at = garden.at();
        garden.count(2.9, |g| {
            assert_eq!(g.doing(), Doing::Down);
            assert!(!g.intent.fire && !g.intent.act);
            false
        });
        assert_eq!(garden.at(), at);
        assert!(!garden.rival.knock_over(), "hit again on the ground");
        garden.run(3.3);
        assert!(garden.rival.knock_over(), "still safe after six seconds");
        let hidden = garden.count(15.0, |g| {
            let hides = g.doing() == Doing::Hiding;
            let foe = g.foe.at + Vec3::Y * 1.6;
            assert!(!hides || Plot.ray(g.at() + Vec3::Y * 0.9, foe).is_some());
            hides
        });
        hid += usize::from(hidden > 0);
    }
    assert!(hid >= 15, "hid only {hid} of 20 times");
}

#[test]
fn the_neighbour_walks_around_rubble() {
    let mut garden = Garden::new(9);
    let (min, max) = (Vec3::new(-6.0, 0.0, -7.5), Vec3::new(1.0, 0.0, -5.5));
    garden.rival.nav_mut().set_blocked(min, max, true);
    garden.count(60.0, |g| {
        let at = g.at();
        let within = at.x > min.x && at.x < max.x && at.z > min.z && at.z < max.z;
        assert!(!within, "walked through rubble at {at}");
        false
    });
}

#[test]
fn every_tool_that_a_neighbour_brings_is_used_against_the_other_house() {
    const LIKES: &[(&str, f32)] = &[
        ("catapult", 1.0),
        ("gnomes", 1.0),
        ("bowling_ball", 1.0),
        ("slingshot", 1.0),
        ("fireworks", 1.0),
        ("lawnmower", 1.0),
        ("hose", 1.0),
        ("cannon", 1.0),
        ("laser", 1.0),
        ("plane", 1.0),
        ("crane", 1.0),
        ("water_truck", 1.0),
        ("storm", 1.0),
        ("thundercloud", 1.0),
        ("hail", 1.0),
        ("cyclone", 1.0),
        ("tennis_machine", 1.0),
        ("washing_machine", 1.0),
    ];
    for (id, _) in LIKES {
        let item = Item::from_id(id).expect("a tool");
        let who = Character {
            likes_rocks: 0.0,
            likes: LIKES,
            ..Character::farmer()
        };
        let mut garden = Garden::with(who, 5);
        garden.coins = 1000;
        garden.tools = common::tools_with(1, Kit::new([item]));
        garden.run(60.0);
        let there = garden.orders.iter().any(|order| match *order {
            Order::Launch { at, velocity, .. } | Order::Strike { at, velocity, .. } => {
                at.z > 0.0 || velocity.z > 0.0
            }
            Order::Soak { at, .. } | Order::Mud { at, .. } | Order::Hit { at, .. } => at.z > 0.0,
            Order::Burn { to, .. } => to.z > 7.5,
            _ => false,
        });
        assert!(there, "{id}: {:?}", garden.orders);
    }
}

#[test]
fn stones_come_from_the_lawn_and_go_into_the_catapult() {
    let who = Character {
        likes_rocks: 0.0,
        likes: &[("catapult", 1.0)],
        ..Character::average()
    };
    let mut garden = Garden::with(who, 4);
    garden.run(9.0);
    let carried = garden.tools.carries(ME, Supply::Stones);
    assert!(carried >= 2, "they get ready with {carried} stones");
    assert_eq!(garden.tools.ammo(ME, Item::Catapult), Some([0, 4]));
    garden.run(180.0);
    let stone = |o: &&Order| matches!(o, Order::Launch { load, .. } if *load == Load::Stone);
    let thrown = garden.orders.iter().filter(stone).count();
    assert!(thrown >= 3, "only {thrown} stones in three minutes");
}

/// Everything waits in a row at the back of the garden, as in the shed of a real house.
fn stalls(owner: Owner) -> [Vec3; 6] {
    std::array::from_fn(|i| common::turned(owner, Vec3::new(-8.0 + 1.2 * i as f32, 0.0, 19.5)))
}

#[test]
fn machines_from_the_shed_are_carried_out_before_the_battle_begins() {
    const MACHINES: [Item; 4] = [
        Item::Catapult,
        Item::Laser,
        Item::TennisMachine,
        Item::Slingshot,
    ];
    for seed in 0..2 {
        let who = Character {
            likes: &[
                ("catapult", 1.0),
                ("laser", 0.9),
                ("tennis_machine", 0.8),
                ("slingshot", 0.7),
            ],
            ..Character::pensioner()
        };
        let mut garden = Garden::with(who, seed);
        garden.tools = common::tools_with(1, Kit::new(MACHINES));
        garden.tools.stow(Owner::BOTH.map(stalls));
        garden.rival.keep_peace();
        let mut seconds = 0.0;
        while garden.tools.stowed(ME).count() > 0 {
            assert!(
                seconds < 90.0,
                "{:?} still wait",
                garden.tools.stowed(ME).collect::<Vec<_>>()
            );
            garden.run(1.0);
            seconds += 1.0;
        }
        for item in MACHINES {
            let place = garden.tools.place(ME, item).expect("it is there");
            let usual = garden.tools.usual_place(ME, item).expect("it has one");
            assert!(
                place.distance(usual) < 1.0,
                "{item:?} at {place}, not {usual}"
            );
        }
        garden.run(20.0);
        let on = MACHINES.iter().any(|item| garden.tools.is_on(ME, *item));
        assert!(garden.orders.is_empty() && !on, "it is still quiet");
        garden.rival.end_peace(1.0);
        garden.run(40.0);
        assert!(!garden.orders.is_empty(), "now they fight");
    }
}
