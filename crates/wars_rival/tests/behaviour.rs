//! One habit of the neighbour at a time.

mod common;

use common::{Plot, tools, yard};
use wars_core::Owner;
use wars_rival::{Character, Doing, Event, Foe, Rival, Scene};
use wars_tools::{
    Intent, Item, Job, JobKind, Kit, Load, Order, Person, STEP, Supply, Tool, Tools, Vec3, World,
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

    fn happened(&self, what: Event) -> bool {
        self.rival.events().contains(&what)
    }

    /// The player's catapult sends a stone to this place, which the neighbour is warned about.
    fn bombard(&mut self, target: Vec3) {
        self.tools.fix_target(ME, Some(target));
        self.tools.make_ready(Owner::You, Item::Catapult);
        while self.tools.threats(ME).next().is_none() {
            self.step(&Plot);
        }
        // This one is enough.
        self.tools.fix_target(ME, Some(Vec3::Z * -99.0));
    }

    /// Runs until the neighbour works at a machine.
    fn loads(&mut self) {
        while self.doing() != Doing::Loading {
            self.step(&Plot);
        }
    }
}

/// Somebody without tools stands and looks before the first attack, and gathers nothing.
fn idle(who: &Character) -> Character {
    Character {
        likes: &[],
        ..who.clone()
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

/// A plot with a tree that hides everything far to the right.
struct Tree;

impl World for Tree {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        Plot.ray(from, to).or((to.x > 10.0).then_some(to))
    }
}

/// How many rocks go in the direction of the player in a minute.
fn rocks_at_player(foe: Foe, world: &impl World) -> usize {
    let only_rocks = Character {
        likes: &[],
        spite: 0.0,
        ..Character::pensioner()
    };
    let mut garden = Garden::with(only_rocks, 1);
    garden.foe = foe;
    for _ in 0..(60.0 / STEP) as u32 {
        garden.step(world);
    }
    let right = |o: &&Order| match o {
        Order::Launch { velocity, .. } => velocity.x > velocity.z,
        _ => false,
    };
    garden.orders.iter().filter(right).count()
}

#[test]
fn the_neighbour_only_aims_at_a_player_they_can_see() {
    // Far to the side, away from every spot of the house.
    let open = Foe {
        at: Vec3::new(11.0, 0.0, 2.0),
        safe: false,
    };
    assert!(rocks_at_player(open, &Plot) > 1);
    assert_eq!(rocks_at_player(open, &Tree), 0);
    assert_eq!(rocks_at_player(Foe { safe: true, ..open }, &Plot), 0);
}

#[test]
fn the_neighbour_runs_from_what_they_notice() {
    let mut escaped = 0;
    for seed in 0..100 {
        let mut garden = Garden::with(idle(&Character::pensioner()), seed);
        garden.run(4.0);
        let at = garden.at();
        garden.bombard(at);
        let left = garden.tools.threats(ME).next().expect("warned").left;
        let startled = garden.count(left, |g| g.happened(Event::Startled));
        assert!(startled <= 1, "startled {startled} times by one stone");
        escaped += usize::from(garden.at().distance(at) > Load::Stone.reach());
    }
    // They notice about six of ten, so the player can hit them, but not always.
    assert!((45..=75).contains(&escaped), "escaped {escaped} of 100");
}

#[test]
fn the_pensioner_never_leaves_the_catapult_after_loading_it() {
    let run = |who: Character| {
        let mut ran = 0;
        for seed in 0..20 {
            let mut garden = Garden::with(who.clone(), seed);
            garden.loads();
            let at = garden.at();
            garden.bombard(at);
            ran += garden.count(2.0, |g| g.happened(Event::Startled));
        }
        ran
    };
    let pensioner = Character {
        alertness: 1.0,
        ..Character::pensioner()
    };
    let nervous = Character {
        admires_machine: 0.0,
        ..pensioner.clone()
    };
    let (stays, runs) = (run(pensioner), run(nervous));
    assert!(stays < runs, "ran {stays} times, others {runs} times");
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
fn without_planks_the_neighbour_gets_new_ones() {
    let mut garden = Garden::new(5);
    let mut closed = 0;
    for _ in 0..(240.0 / STEP) as u32 {
        if garden.jobs.is_empty() {
            garden.jobs.push(hole());
            closed += 1;
        }
        garden.step(&Plot);
    }
    assert!(closed > 5, "closed only {closed} holes in four minutes");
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
fn a_hole_that_is_too_high_is_left_alone() {
    let mut garden = Garden::new(5);
    garden.jobs.push(Job {
        at: Vec3::new(-2.0, 5.5, -8.0),
        ..hole()
    });
    assert_eq!(garden.count(60.0, |g| g.doing() == Doing::Repairing), 0);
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
fn a_great_hit_makes_the_neighbour_dance() {
    let mut garden = Garden::new(3);
    garden.run(5.0);
    garden.foe_damage = 0.12;
    assert_eq!(garden.count(12.0, |g| g.happened(Event::Gloats)), 1);
}

#[test]
fn a_neighbour_with_coins_calls_the_plane_onto_the_other_house() {
    for seed in 0..20 {
        let mut garden = Garden::new(seed);
        garden.coins = 100;
        let paid = garden.count(40.0, |g| {
            let pays = |o: &Order| matches!(o, Order::Pay { .. });
            g.tools.orders().iter().any(pays)
        });
        assert_eq!(paid, 1, "in game {seed}");
        let drop = garden.orders.iter().find_map(|o| match o {
            Order::Launch {
                load: Load::Piano | Load::Bathtub,
                at,
                ..
            } => Some(*at),
            _ => None,
        });
        assert!(drop.is_none_or(|at| at.z > 7.5), "dropped at {drop:?}");
    }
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

/// Counts how often somebody dodges a stone in 40 tries.
fn dodges(who: &Character) -> usize {
    (0..40)
        .filter(|&seed| {
            let mut garden = Garden::with(idle(who), seed);
            garden.run(4.0);
            let at = garden.at();
            garden.bombard(at);
            let left = garden.tools.threats(ME).next().expect("warned").left;
            garden.run(left);
            garden.at().distance(at) > Load::Stone.reach()
        })
        .count()
}

#[test]
fn the_camper_steps_aside_too_late() {
    let (camper, other) = (
        dodges(&Character::camper()),
        dodges(&Character::dog_owner()),
    );
    assert!(camper < 8, "the camper escaped {camper} of 40 stones");
    assert!(other > 20, "the dog owner escaped only {other} of 40");
}

#[test]
fn the_dog_owner_runs_after_what_lands_on_the_lawn() {
    let toy = Vec3::new(9.0, 0.1, -3.0);
    let fetched = |who: Character| {
        let mut garden = Garden::with(who, 2);
        garden.run(15.0);
        while garden.at().distance(toy) < 6.0 {
            garden.run(0.5);
        }
        garden.rival.landed(toy);
        let near = garden.count(8.0, |g| g.at().distance(toy) < 1.5);
        // The next one so soon after is no fun.
        garden.rival.landed(Vec3::new(-9.0, 0.1, -3.0));
        assert_eq!(garden.count(2.0, |g| g.doing() == Doing::Fetching), 0);
        near > 0
    };
    assert!(fetched(Character::dog_owner()));
    assert!(!fetched(Character::farmer()));
}

#[test]
fn the_surfer_naps_after_some_attacks_and_hears_nothing() {
    let mut garden = Garden::with(Character::surfer(), 4);
    let mut naps = 0;
    let mut attacks = 0;
    let mut before = garden.doing();
    let mut fired = false;
    garden.count(180.0, |g| {
        attacks += usize::from(g.intent.fire && !fired);
        fired = g.intent.fire;
        naps += usize::from(g.doing() == Doing::Resting && before != Doing::Resting);
        before = g.doing();
        false
    });
    assert!(attacks > 10, "only {attacks} attacks in three minutes");
    let expected = attacks / 7;
    assert!(
        naps + 1 >= expected && naps <= expected + 1,
        "{naps} naps after {attacks} attacks"
    );

    // The start of a nap, because one that is about to end proves nothing.
    while garden.doing() == Doing::Resting {
        garden.step(&Plot);
    }
    while garden.doing() != Doing::Resting {
        garden.step(&Plot);
    }
    let at = garden.at();
    garden.bombard(at);
    assert_eq!(garden.count(2.0, |g| g.happened(Event::Startled)), 0);
}

#[test]
fn the_gardener_leaves_most_repairs_half_done() {
    let closed = |who: &Character| {
        (0..40)
            .filter(|&seed| {
                let mut garden = Garden::with(who.clone(), seed);
                garden.jobs.push(hole());
                // The catapult comes first.
                garden.run(45.0);
                garden.jobs.is_empty()
            })
            .count()
    };
    let (forgets, finishes) = (
        closed(&Character::gardener()),
        closed(&Character::pensioner()),
    );
    assert!(
        forgets * 3 < finishes * 2,
        "closed {forgets}, others {finishes}"
    );
}

#[test]
fn the_farmer_hides_after_one_hit() {
    let hides = |who: Character| {
        (0..20)
            .filter(|&seed| {
                let mut garden = Garden::with(who.clone(), seed);
                garden.run(2.0);
                garden.rival.knock_over();
                garden.count(12.0, |g| g.doing() == Doing::Hiding) > 0
            })
            .count()
    };
    assert!(hides(Character::farmer()) >= 15);
    assert_eq!(hides(Character::pensioner()), 0);
}

#[test]
fn the_tv_fan_stays_with_one_spot_for_long() {
    // Distances between one shot and the next tell when the target changes.
    let turns = |who: Character| {
        let who = Character {
            spite: 0.0,
            spread: 0.0,
            likes: &[],
            player_pause: 1000.0,
            likes_rocks: 1.0,
            ..who
        };
        let mut garden = Garden::with(who, 6);
        garden.run(240.0);
        let throws: Vec<Vec3> = garden
            .orders
            .iter()
            .filter_map(|order| match order {
                Order::Launch { at, velocity, .. } => {
                    let way = velocity.with_y(0.0).normalize();
                    // Where it crosses the front wall of the other house.
                    Some(*at + way * ((8.0 - at.z) / way.z))
                }
                _ => None,
            })
            .collect();
        let changed = throws.windows(2);
        let changed = changed.filter(|two| (two[0].x - two[1].x).abs() > 1.0);
        changed.count() as f32 / throws.len() as f32
    };
    let (fan, farmer) = (turns(Character::tv_fan()), turns(Character::farmer()));
    assert!(fan < 0.12, "changed after {fan} of the shots");
    assert!(farmer > fan * 1.5, "others {farmer}, the fan {fan}");
}

#[test]
fn the_millionaire_never_throws_a_rock() {
    let mut garden = Garden::with(Character::millionaire(), 3);
    garden.coins = 1000;
    garden.run(120.0);
    let rock = |o: &Order| {
        matches!(
            o,
            Order::Launch {
                load: Load::Rock,
                ..
            }
        )
    };
    assert!(!garden.orders.iter().any(rock));
    assert!(garden.orders.iter().any(|o| matches!(o, Order::Pay { .. })));
}

#[test]
fn somebody_who_hears_the_pizza_goes_to_the_door() {
    let mut opened = 0;
    for seed in 0..20 {
        let mut garden = Garden::with(Character::gardener(), seed);
        garden.tools = Tools::with_kits(
            Owner::BOTH.map(wars_tools::Yard::new),
            [Kit::new([Item::Pizza]), Kit::default()],
            1,
        );
        garden.coins = 80;
        garden.player.coins = 40;
        garden.player.intent.tool = Tool::Item(Item::Pizza);
        garden.run(12.0);
        garden.player.intent.fire = true;
        garden.step(&Plot);
        garden.player.intent.fire = false;
        garden.run(24.0);
        let billed = |o: &Order| matches!(o, Order::Give { .. });
        opened += usize::from(!garden.orders.iter().any(billed));
    }
    assert!(opened >= 12, "opened only {opened} of 20 times");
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
fn a_mattress_goes_in_front_of_the_wall_that_was_hit() {
    let mut garden = Garden::with(Character::pensioner(), 2);
    garden.tools = common::tools_with(1, Kit::new([Item::Mattress]));
    garden.jobs = vec![Job {
        // Too high for planks, so nobody spends the time on them.
        at: Vec3::new(3.0, 5.0, -8.0),
        ..hole()
    }];
    garden.run(40.0);
    let at = garden.tools.body(ME, Item::Mattress).expect("it stands").at;
    assert!(garden.tools.holds(ME).is_none(), "still in the hands");
    assert!((at.x - 3.0).abs() < 1.0, "it stands at {at}");
    assert!((-8.0..-4.0).contains(&at.z), "it stands at {at}");
}

#[test]
fn the_magnet_pulls_a_machine_over_the_fence() {
    let who = Character {
        likes: &[("magnet", 1.0)],
        ..Character::millionaire()
    };
    let mut garden = Garden::with(who, 3);
    garden.tools = common::tools_with(1, Kit::new([Item::Magnet, Item::Cannon]));
    let gone = garden.count(60.0, |g| {
        let mut machines = g.tools.kit(Owner::You).items();
        machines.any(|item| g.tools.body(Owner::You, item).is_some_and(|m| m.at.z < 0.0))
    });
    assert!(gone > 0);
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
    garden.run(120.0);
    let stone = |o: &&Order| matches!(o, Order::Launch { load, .. } if *load == Load::Stone);
    let thrown = garden.orders.iter().filter(stone).count();
    assert!(thrown >= 3, "only {thrown} stones in two minutes");
}

#[test]
fn a_machine_that_works_by_itself_is_switched_on_once() {
    let who = Character {
        likes: &[("tennis_machine", 1.0)],
        ..Character::dog_owner()
    };
    let mut garden = Garden::with(who, 4);
    garden.tools = common::tools_with(1, Kit::new([Item::TennisMachine]));
    let on = |e: &wars_tools::Event| matches!(e, wars_tools::Event::SwitchedOn { owner: ME, .. });
    let times = garden.count(60.0, |g| g.tools.events().iter().any(on));
    assert_eq!(times, 1);
    assert!(garden.tools.is_on(ME, Item::TennisMachine));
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
    for seed in 0..4 {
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
        while garden.tools.waiting(ME).count() > 0 {
            assert!(
                seconds < 90.0,
                "{:?} still wait",
                garden.tools.waiting(ME).collect::<Vec<_>>()
            );
            garden.run(1.0);
            seconds += 1.0;
        }
        println!("{seconds} s for {} machines", MACHINES.len());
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

#[test]
fn a_machine_that_was_dropped_is_picked_up_again() {
    let mut garden = Garden::new(3);
    garden.tools.stow(Owner::BOTH.map(stalls));
    garden.rival.keep_peace();
    while garden.tools.moves(ME).is_none() {
        garden.run(0.1);
    }
    garden.run(1.0);
    assert!(garden.rival.knock_over());
    garden.run(0.5);
    assert_eq!(garden.tools.moves(ME), None);
    garden.run(25.0);
    assert!(!garden.tools.waits(ME, Item::Catapult));
}
