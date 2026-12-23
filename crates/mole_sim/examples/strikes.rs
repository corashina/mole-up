//! Shows what the tools of a fight break: one use at many places, and use after use at one place, as
//! a person who has found a good spot does.
//! Usage: strikes [id of a house]

use mole_sim::{Event, Intent, Missile, MissileKind, Owner, STEP, Sim, Vector};

const THEM: Owner = Owner::Neighbour;

/// What flies, how fast it lands in metres per second, how steeply it comes down in radians, and
/// how many land in one use.
const TOOLS: [(&str, MissileKind, f32, f32, usize); 8] = [
    ("rock", MissileKind::Rock, 15.0, 0.1, 1),
    ("potato", MissileKind::Potato, 28.0, 0.0, 3),
    ("flower pot", MissileKind::FlowerPot, 17.0, 0.3, 1),
    ("bowling ball", MissileKind::BowlingBall, 10.0, 0.3, 1),
    ("stone", MissileKind::Stone, 15.0, 0.7, 1),
    ("mower", MissileKind::Mower, 6.0, 0.0, 1),
    ("bathtub", MissileKind::Bathtub, 21.0, 1.57, 1),
    ("piano", MissileKind::Piano, 21.0, 1.57, 1),
];

struct Tally {
    /// Share of the house after the hit itself and once everything has fallen.
    first: f32,
    after: f32,
    rooms: u32,
}

/// One use at a point on the front, across from -1 to 1 and at a height.
fn one_use(sim: &mut Sim, tool: usize, across: f32, height: f32) -> Tally {
    let (_, kind, speed, steep, count) = TOOLS[tool];
    let (low, high) = extent(sim);
    let x = (low.x + high.x) / 2.0 + across * (high.x - low.x) / 2.0;
    let before = sim.damage_share(THEM);
    let mut rooms = 0;
    for _ in 0..count {
        let way = Vector::new(0.0, -steep.sin(), -steep.cos());
        // The plane drops its load a little behind the front wall.
        let target = if steep > 1.0 {
            Vector::new(x, 12.0, high.z - 2.0 - height)
        } else {
            let eye = Vector::new(x, height, high.z + 6.0);
            let seen = sim.look_at(eye, -Vector::Z, 30.0);
            seen.map_or(Vector::new(x, 0.3, high.z), |seen| seen.at)
        };
        sim.launch(Missile {
            kind,
            owner: Owner::You,
            at: target - way * 1.5,
            velocity: way * speed,
        });
        rooms += wait(sim, 0.7);
    }
    let first = sim.damage_share(THEM) - before;
    rooms += wait(sim, 8.0);
    Tally {
        first: first * 100.0,
        after: (sim.damage_share(THEM) - before) * 100.0,
        rooms,
    }
}

fn wait(sim: &mut Sim, seconds: f32) -> u32 {
    let mut fell = 0;
    for _ in 0..(seconds / STEP) as usize {
        sim.step(&Intent::default());
        let rooms = sim.events().iter();
        fell += rooms
            .filter(|e| matches!(e, Event::RoomFell { .. }))
            .count() as u32;
    }
    fell
}

fn extent(sim: &Sim) -> (Vector, Vector) {
    let theirs = sim.pieces().iter().filter(|p| p.owner == THEM);
    theirs.fold((Vector::INFINITY, Vector::NEG_INFINITY), |(a, b), p| {
        (a.min(p.centre()), b.max(p.centre()))
    })
}

fn main() {
    let id = std::env::args().nth(1).unwrap_or("garden_shed".into());
    let campaign = mole_levels::campaign().expect("levels load");
    let house = campaign.houses.iter().find(|h| h.id == id);
    let house = house.expect("a house with this id");
    let fresh = || Sim::new([house; 2], &campaign.rules);
    println!("{id}, in percent of the house");
    let line = |tool: usize| {
        let mut uses = Vec::new();
        for across in [-0.85, -0.5, -0.1, 0.4, 0.85] {
            for height in [1.2, 3.8] {
                uses.push(one_use(&mut fresh(), tool, across, height));
            }
        }
        let mean = |f: &dyn Fn(&Tally) -> f32| uses.iter().map(f).sum::<f32>() / 10.0;
        let worst = uses.iter().map(|u| u.after).fold(0.0, f32::max);
        let mut text = format!(
            "{:12} one use: {:4.1} at once, {:4.1} in the end, at most {worst:4.1}, {:.1} rooms.",
            TOOLS[tool].0,
            mean(&|u| u.first),
            mean(&|u| u.after),
            mean(&|u| u.rooms as f32),
        );
        // Use after use at a corner, and in the middle, of the ground floor.
        for (place, across) in [("corner", 0.8), ("middle", 0.1)] {
            let mut sim = fresh();
            text += &format!(" {place}:");
            let mut largest = 0.0_f32;
            for n in 1..=40 {
                // A person does not hit the same point twice.
                let near = across + 0.12 * ((n * 7 % 5) as f32 - 2.0) / 2.0;
                let one = one_use(&mut sim, tool, near, 1.0 + (n * 3 % 4) as f32 * 0.4);
                largest = largest.max(one.after);
                let share = sim.damage_share(THEM) * 100.0;
                if [1, 2, 3, 5, 10, 20, 40].contains(&n) || share >= 70.0 {
                    text += &format!(" {n}→{share:.0}");
                }
                if share >= 70.0 {
                    break;
                }
            }
            text += &format!(" (largest step {largest:.0})");
        }
        text
    };
    let lines: Vec<String> = std::thread::scope(|scope| {
        let line = &line;
        let runs: Vec<_> = (0..4)
            .map(|t| scope.spawn(move || (t..TOOLS.len()).step_by(4).map(line).collect::<Vec<_>>()))
            .collect();
        let done = runs.into_iter().map(|r| r.join().expect("no panic"));
        done.flatten().collect()
    });
    for line in lines {
        println!("{line}");
    }
}
