//! Every tool against every house: what one use of it does, wherever a player may aim.

use crate::common;

use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

use common::{Fight, THEM, YOU};
use wars_sim::RoomStatus;
use wars_tools::{Control, Item, STEP, Tool, Vec3, Way, Weapon, aim::aim};

const HOUSES: usize = 10;
/// Where a player may aim: walls downstairs and upstairs, the roof and the foot of a corner.
const PLACES: [(&str, Vec3); 7] = [
    ("left low", Vec3::new(-3.5, 1.2, -7.9)),
    ("mid low", Vec3::new(0.0, 1.2, -7.9)),
    ("right low", Vec3::new(3.5, 1.2, -7.9)),
    ("left up", Vec3::new(-3.0, 4.2, -7.9)),
    ("right up", Vec3::new(3.0, 4.2, -7.9)),
    ("roof", Vec3::new(0.5, 7.0, -10.5)),
    ("corner", Vec3::new(4.8, 0.1, -7.8)),
];

/// What one use of a tool did.
struct Outcome {
    /// Share of the neighbour's house, from 0 to 1.
    damage: f32,
    rooms: usize,
    /// Things that landed on a house.
    landed: usize,
    /// The caller could not use it there.
    refused: bool,
}

/// Uses a tool once, aimed as well as it can be, and waits until it is over. A machine that fires
/// by itself does so for a minute, always at the same place.
fn use_once(house: usize, item: Item, target: Vec3) -> Outcome {
    let mut fight = Fight::at(house, &[item]);
    // Out of the way of everything that flies.
    fight.people[1].eye = Vec3::new(-9.0, 1.6, -4.0);
    if item.control() != Control::Aimed {
        fight.tools.fix_target(THEM, Some(target));
        for _ in 0..60 {
            fight.tools.make_ready(YOU, item);
            fight.run(1.0);
        }
        return outcome(&fight);
    }
    if item.way() == Way::Machine {
        fight.hold(YOU, item);
    } else {
        fight.people[0].intent.tool = Tool::Item(item);
    }
    fight.look(YOU, target);
    fight.run(0.3);
    if item == Item::Vacuum {
        suck_furniture(&mut fight, target.x.clamp(-3.5, 3.5));
    }
    let hold = aim_at(&mut fight, item, target);
    fight.run(STEP);
    fight.fire(YOU, hold);
    fight.run(match item {
        Item::Moles => 45.0,
        Item::Goats | Item::Crane => 40.0,
        _ if item.storm().is_some() => 40.0,
        Item::WaterTruck | Item::Plane => 25.0,
        _ => 15.0,
    });
    outcome(&fight)
}

fn outcome(fight: &Fight) -> Outcome {
    let rooms = fight.sim.rooms();
    let fallen = rooms
        .iter()
        .filter(|room| room.status == RoomStatus::Fallen);
    Outcome {
        damage: fight.sim.damage_share(THEM),
        rooms: fallen.count(),
        landed: fight.hits.iter().filter(|(_, on_house)| *on_house).count(),
        refused: !fight.refused.is_empty(),
    }
}

/// Fills the vacuum cleaner in your own living room.
fn suck_furniture(fight: &mut Fight, x: f32) {
    fight.people[0].eye = Vec3::new(x, 1.6, 5.5);
    fight.look(YOU, Vec3::new(x, 0.8, 9.0));
    fight.fire(YOU, STEP);
    fight.run(1.2);
}

/// Turns the player to where the shot has to go. Returns how long to hold the button.
fn aim_at(fight: &mut Fight, item: Item, target: Vec3) -> f32 {
    let weapon = [
        Weapon::Gnomes,
        Weapon::BowlingBall,
        Weapon::FryingPan,
        Weapon::Slingshot,
        Weapon::Hose,
        Weapon::Phone,
    ]
    .into_iter()
    .find(|weapon| weapon.item() == Some(item));
    let from = match item {
        Item::Slingshot => {
            let body = fight.tools.body(YOU, item).expect("it stands there");
            weapon.expect("it can be aimed").muzzle(body.at)
        }
        _ => fight.people[0].eye,
    };
    // Things without a flight of their own are only pointed at the place.
    let how = if item == Item::Vacuum {
        aim(Weapon::Rocks, from, target)
    } else {
        weapon.and_then(|weapon| aim(weapon, from, target))
    };
    let Some(aim) = how else {
        fight.look(YOU, target);
        return if item == Item::Vacuum { 1.0 } else { STEP };
    };
    fight.people[0].intent.yaw = aim.yaw;
    fight.people[0].intent.pitch = aim.pitch;
    if item == Item::Vacuum {
        1.0
    } else {
        aim.hold.max(STEP)
    }
}

/// Runs jobs on all processors.
fn each<T: Sync>(jobs: &[T], work: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    work(job);
                }
            });
        }
    });
}

/// Prints the damage of one use in percent, the rooms that fell and the hits, for the balance:
/// `ITEM=moles,crane cargo test -p wars_tools --test rules arsenal::table -- --ignored --nocapture`
#[test]
#[ignore = "takes four minutes and only prints"]
fn table() {
    let only = std::env::var("ITEM").ok();
    let wanted = |item: &Item| match &only {
        Some(only) => only.split(',').any(|id| id == item.id()),
        None => true,
    };
    let jobs: Vec<_> = Item::ALL
        .iter()
        .copied()
        .filter(|item| item.way() != Way::Shield && wanted(item))
        .filter(|item| !matches!(item, Item::Pizza | Item::LeafBlower))
        .flat_map(|item| (0..HOUSES).map(move |house| (item, house)))
        .collect();
    println!(
        "{:16} house | {}",
        "",
        PLACES.map(|p| format!("{:16}", p.0)).join("| ")
    );
    each(&jobs, |&(item, house)| {
        let cells = PLACES.map(|(_, target)| {
            let did = use_once(house, item, target);
            let rooms = match did.rooms {
                0 => String::new(),
                rooms => format!(" {rooms}r"),
            };
            let refused = if did.refused { " no" } else { "" };
            let cell = format!("{:.1}%{rooms} {}h{refused}", did.damage * 100.0, did.landed);
            format!("{cell:16}")
        });
        println!("{:16} {house:5} | {}", item.id(), cells.join("| "));
    });
}

/// Prints how much of a house every machine that fires by itself breaks in a minute, at places of
/// its own choice. The more it costs, the more it should break:
/// `cargo test --release -p wars_tools --test rules arsenal::minute -- --ignored --nocapture`
#[test]
#[ignore = "takes a minute and only prints"]
fn minute() {
    const MINUTES: u32 = 2;
    let only = std::env::var("ITEM").ok();
    let wanted = |item: &Item| match &only {
        Some(only) => only.split(',').any(|id| id == item.id()),
        None => item.control() != Control::Aimed && *item != Item::TennisMachine,
    };
    let machines: Vec<_> = Item::ALL.iter().copied().filter(wanted).collect();
    let jobs: Vec<_> = machines
        .iter()
        .flat_map(|item| (0..HOUSES).map(move |house| (*item, house)))
        .collect();
    let shares = Mutex::new(vec![[0.0; HOUSES]; machines.len()]);
    each(&jobs, |&(item, house)| {
        let mut fight = Fight::at(house, &[item]);
        fight.people[1].eye = Vec3::new(-9.0, 1.6, -4.0);
        for _ in 0..MINUTES * 12 {
            fight.tools.make_ready(YOU, item);
            fight.run(5.0);
        }
        let row = machines.iter().position(|one| *one == item).expect("known");
        let share = outcome(&fight).damage * 100.0 / MINUTES as f32;
        shares.lock().expect("nobody panics")[row][house] = share;
    });
    let shares = shares.into_inner().expect("nobody panics");
    for (item, row) in machines.iter().zip(shares) {
        let mean = row.iter().sum::<f32>() / HOUSES as f32;
        let cells = row.map(|share| format!("{share:5.1}"));
        let mut sorted = row;
        sorted.sort_by(f32::total_cmp);
        let usual = sorted[HOUSES / 2];
        let name = item.id();
        println!(
            "{name:16} mean {mean:5.1}%, usually {usual:5.1}% a minute |{}",
            cells.join("")
        );
    }
}

/// Whatever a player pays for must change something. The other tools help, and say so in the shop.
#[test]
fn nothing_that_breaks_houses_is_ever_wasted() {
    let least = [
        (Item::Moles, 0.05),
        (Item::WaterTruck, 0.05),
        (Item::Storm, 0.03),
        (Item::Cyclone, 0.01),
        (Item::Thundercloud, 0.01),
        (Item::Hail, 0.01),
        (Item::Crane, 0.005),
        (Item::Plane, 0.005),
        (Item::FryingPan, 0.001),
    ];
    let jobs: Vec<_> = least
        .into_iter()
        .flat_map(|(item, least)| (0..HOUSES).map(move |house| (item, least, house)))
        .collect();
    each(&jobs, |&(item, least, house)| {
        let (name, target) = PLACES[0];
        let did = use_once(house, item, target);
        // A pan can fly in at an open window.
        assert!(
            did.damage >= least || item == Item::FryingPan && did.landed == 0,
            "{item:?} at house {house}, {name}: {}",
            did.damage
        );
    });
}
