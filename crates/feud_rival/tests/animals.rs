//! What the neighbour does about animals that the player sends.

mod common;

use common::{Plot, tools_with_kits, yard};
use feud_core::Owner;
use feud_rival::{Character, Event, Foe, Rival, Scene};
use feud_tools::{
    AnimalAction, Intent, Item, Kit, Load, Moment, Order, Person, STEP, Tool, Tools, Vec3,
    aim::landing,
};

const ME: Owner = Owner::Neighbour;
const TARGETS: [Vec3; 2] = [Vec3::new(-2.0, 1.5, 8.0), Vec3::new(2.0, 1.5, 8.0)];

/// The pensioner, but fond of animals.
fn keeper() -> Character {
    Character {
        likes: &[
            ("catapult", 0.75),
            ("plane", 0.7),
            ("moles", 0.8),
            ("dog", 0.8),
            ("goats", 0.8),
            ("bees", 0.8),
        ],
        ..Character::pensioner()
    }
}

struct Garden {
    rival: Rival,
    tools: Tools,
    player: Person,
    /// Rocks in the air, as seconds left and where they land.
    rocks: Vec<(f32, Vec3)>,
    startled: usize,
}

impl Garden {
    /// After the time without attacks. The player stands at the fence.
    fn new(seed: u64) -> Self {
        let mut garden = Self::with([Kit::new([Item::Moles, Item::Bees]), Kit::default()], seed);
        garden.run(12.0);
        garden.startled = 0;
        garden
    }

    /// At the start of a fight.
    fn with(kits: [Kit; 2], seed: u64) -> Self {
        Self {
            rival: Rival::new(ME, keeper(), yard(ME), seed),
            tools: tools_with_kits(1, kits),
            player: Person {
                eye: Vec3::new(0.0, 1.6, 4.0),
                ..Person::default()
            },
            rocks: Vec::new(),
            startled: 0,
        }
    }

    fn step(&mut self) {
        let scene = Scene {
            foe: Foe {
                at: self.player.eye.with_y(0.0),
                safe: false,
            },
            damage: 0.0,
            foe_damage: 0.0,
            coins: 0,
            targets: &TARGETS,
            tools: &self.tools,
        };
        let person = self.rival.step(&scene, &Plot);
        let startled = self.rival.events().contains(&Event::Startled);
        self.startled += usize::from(startled);
        self.tools.step(&[self.player, person], &[], &Plot);
        for order in self.tools.orders() {
            if let Order::Launch {
                load: Load::Rock,
                at,
                velocity,
                ..
            } = *order
            {
                let end = landing(&Plot, at, velocity);
                self.rocks.push((end.seconds, end.at));
            }
        }
        for (left, at) in &mut self.rocks {
            *left -= STEP;
            if *left <= 0.0 {
                self.tools.hit(Load::Rock, *at);
            }
        }
        self.rocks.retain(|rock| rock.0 > 0.0);
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP) as u32 {
            self.step();
        }
    }

    fn send(&mut self, item: Item, at: Vec3) {
        let way = at - self.player.eye;
        for fire in [false, true, false] {
            self.player.intent = Intent {
                yaw: way.x.atan2(-way.z),
                pitch: way.y.atan2(way.x.hypot(way.z)),
                tool: Tool::Item(item),
                fire,
                ..Intent::default()
            };
            self.step();
        }
        assert!(!self.tools.animals().is_empty(), "{item:?}");
    }

    /// Whether something scares the animals before they are done.
    fn scares_them(&mut self) -> bool {
        while let Some(animal) = self.tools.animals().first() {
            if animal.action == AnimalAction::Startled {
                return true;
            }
            self.step();
        }
        false
    }
}

#[test]
fn the_neighbour_stops_some_moles_and_not_all() {
    let scared = (0..60)
        .filter(|&seed| {
            let mut garden = Garden::new(seed);
            garden.send(Item::Moles, Vec3::new(4.0, 1.0, -8.0));
            garden.scares_them()
        })
        .count();
    println!("stopped the moles {scared} times of 60");
    assert!((12..=42).contains(&scared), "{scared} of 60");
}

#[test]
fn the_neighbour_runs_from_bees() {
    let (mut free, mut startled) = (0.0, 0);
    for seed in 0..60 {
        let mut garden = Garden::new(seed);
        let at = garden.rival.view().at;
        garden.send(Item::Bees, at);
        let (mut steps, mut busy) = (0, 0);
        while !garden.tools.animals().is_empty() {
            garden.step();
            steps += 1;
            busy += u32::from(garden.tools.tied(ME));
        }
        free += 1.0 - busy as f32 / steps as f32;
        startled += usize::from(garden.startled > 0);
        assert!(garden.startled <= 4, "startled {} times", garden.startled);
    }
    println!(
        "free {:.2} of the time, startled {startled} of 60",
        free / 60.0
    );
    assert!((25..=50).contains(&startled), "ran {startled} times of 60");
}

/// Seconds until the neighbour has sent these animals, or `None` if they never do.
fn sends(who: Character, item: Item, seed: u64) -> Option<f32> {
    let mut garden = Garden::with([Kit::default(), Kit::new([item])], seed);
    garden.rival = Rival::new(ME, who, yard(ME), seed);
    let mut seconds = 0.0;
    while seconds < 60.0 {
        garden.step();
        seconds += STEP;
        let set_out = |e: &feud_tools::Event| {
            matches!(e, feud_tools::Event::Used { owner: ME, item: which, moment: Moment::Fires, .. }
                if *which == item)
        };
        if garden.tools.events().iter().any(set_out) {
            return Some(seconds);
        }
    }
    None
}

#[test]
fn the_neighbour_sends_the_animals_they_have() {
    for item in [Item::Moles, Item::Dog, Item::Goats, Item::Bees] {
        let times: Vec<f32> = (0..20)
            .filter_map(|seed| sends(keeper(), item, seed))
            .collect();
        assert!(times.len() >= 18, "{item:?} went out {} times", times.len());
        let first = times.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(first > 10.0, "{item:?} after {first} s, before the attacks");
    }
}

#[test]
fn the_people_who_own_animals_send_them() {
    let owners = [
        ("bungalow", Item::Dog),
        ("farmhouse", Item::Moles),
        ("farmhouse", Item::Goats),
        ("grand_mansion", Item::Moles),
        ("grand_mansion", Item::Bees),
    ];
    for (house, item) in owners {
        let sent = (0..20).filter(|&seed| sends(Character::of(house), item, seed).is_some());
        let sent = sent.count();
        assert!(sent >= 18, "{house} sent {item:?} {sent} times of 20");
    }
    assert_eq!(sends(Character::homeowner(), Item::Dog, 1), None);
}
