//! One habit of the neighbour at a time.

mod common;

use common::{Plot, tools, yard};
use mole_core::Owner;
use mole_rival::{Character, Doing, Event, Foe, Rival, Scene};
use mole_tools::{Intent, Job, JobKind, Load, Order, Person, STEP, Tool, Tools, Vec3, World};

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
        let machine = *self.tools.catapult(Owner::You);
        let aim = mole_tools::aim::aim(mole_tools::Weapon::Catapult, machine.muzzle(), target)
            .expect("in reach");
        self.player.eye = machine.middle() + Vec3::Z;
        for act in [true, false] {
            self.player.intent.act = act;
            self.step(&Plot);
        }
        self.player.intent = Intent {
            yaw: aim.yaw,
            fire: true,
            ..Intent::default()
        };
        self.run(aim.hold);
        self.player.intent.fire = false;
        self.step(&Plot);
        assert_eq!(self.tools.threats(ME).count(), 1);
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
        assert_eq!(garden.count(9.9, |g| g.intent.fire), 0);
        assert!(garden.count(10.0, |g| g.intent.fire) > 0);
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
        likes_catapult: 0.0,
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
        let mut garden = Garden::new(seed);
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
fn the_pensioner_never_leaves_the_catapult_after_a_shot() {
    let run = |who: Character| {
        let mut ran = 0;
        for seed in 0..20 {
            let mut garden = Garden::with(who.clone(), seed);
            while !garden.tools.on_catapult(ME) {
                garden.step(&Plot);
            }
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
            assert!(g.intent.tool != Tool::Phone || !g.tools.on_catapult(ME));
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
