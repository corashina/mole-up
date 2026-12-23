//! What the neighbour does about animals that the player sends.

mod common;

use common::{Plot, tools, yard};
use mole_core::Owner;
use mole_rival::{Character, Event, Foe, Rival, Scene};
use mole_tools::{
    AnimalDoing, AnimalKind, Intent, Load, Order, Person, STEP, Tool, Tools, Vec3, aim::landing,
};

const ME: Owner = Owner::Neighbour;
const TARGETS: [Vec3; 2] = [Vec3::new(-2.0, 1.5, 8.0), Vec3::new(2.0, 1.5, 8.0)];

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
        let mut garden = Self {
            rival: Rival::new(ME, Character::pensioner(), yard(ME), seed),
            tools: tools(1),
            player: Person {
                eye: Vec3::new(0.0, 1.6, 4.0),
                ..Person::default()
            },
            rocks: Vec::new(),
            startled: 0,
        };
        garden.run(12.0);
        garden.startled = 0;
        garden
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

    fn send(&mut self, kind: AnimalKind, at: Vec3) {
        let way = at - self.player.eye;
        for fire in [false, true, false] {
            self.player.intent = Intent {
                yaw: way.x.atan2(-way.z),
                pitch: way.y.atan2(way.x.hypot(way.z)),
                tool: Tool::Animals(kind),
                fire,
                ..Intent::default()
            };
            self.step();
        }
        assert!(self.tools.animals(Owner::You).is_some(), "{kind:?}");
    }

    /// Whether something scares the animals before they are done.
    fn scares_them(&mut self) -> bool {
        while let Some(animals) = self.tools.animals(Owner::You) {
            if animals.doing == AnimalDoing::Startled {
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
            garden.send(AnimalKind::Moles, Vec3::new(4.0, 1.0, -8.0));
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
        garden.send(AnimalKind::Bees, at);
        let (mut steps, mut busy) = (0, 0);
        while garden.tools.animals(Owner::You).is_some() {
            garden.step();
            let eye = garden.rival.view().at + Vec3::Y * 1.6;
            steps += 1;
            busy += u32::from(garden.tools.stung(ME, eye));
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
