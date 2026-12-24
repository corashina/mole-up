//! Shows how much rubble stands in the way of somebody who throws stones from the other garden: how
//! many stones a house takes, and what they would meet first after each tenth of the damage.
//! Usage: clutter [id of a house] [fights]

use wars_sim::{Intent, Missile, MissileKind, Owner, STEP, Sim, Vector};

const THEM: Owner = Owner::Neighbour;
/// Speed of a stone from the catapult, in metres per second, and seconds between two of them.
const SPEED: f32 = 18.0;
const PAUSE: f32 = 4.0;
/// More stones than this never break the house down.
const MOST: usize = 150;

/// What the looks at a house met: rubble, and the part of it that still stands.
#[derive(Clone, Copy, Default)]
struct Seen {
    rubble: f32,
    stands: f32,
}

/// Whether the piece at a point still stands. `None` where there is none.
fn stands_at(sim: &Sim, at: Vector) -> Option<bool> {
    let gap = |i: usize| {
        let pose = sim.piece_pose(i);
        let inside = pose.inverse_transform_point(at).abs();
        let half = sim.pieces()[i].half * sim.piece_size(i);
        (inside - half).max(Vector::ZERO).length()
    };
    let pieces = (0..sim.pieces().len()).filter(|&i| sim.pieces()[i].owner == THEM);
    let near = pieces.map(|i| (i, gap(i))).filter(|(_, gap)| *gap < 0.1);
    near.min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| sim.piece_stands(i))
}

/// Looks from the garden at everything that still stands.
fn look(sim: &Sim, eye: Vector) -> Seen {
    let mut seen = Seen::default();
    for (i, piece) in sim.pieces().iter().enumerate() {
        if piece.owner != THEM || !sim.piece_stands(i) || piece.centre().y < 0.3 {
            continue;
        }
        let way = (piece.centre() - eye).normalize();
        let aim = sim.look_at(eye, way, 40.0);
        match aim.and_then(|aim| stands_at(sim, aim.at)) {
            Some(true) => seen.stands += 1.0,
            Some(false) => seen.rubble += 1.0,
            None => {}
        }
    }
    seen
}

/// A number from 0 to 1 that looks random and is the same in each run.
fn chance(n: usize) -> f32 {
    let x = (n as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((x ^ (x >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9) >> 40) as f32 / (1 << 24) as f32
}

/// Stones until each tenth of the damage, and the share of looks that rubble blocked there.
fn fight(sim: &mut Sim, seed: usize) -> Vec<(usize, f32)> {
    let mut steps = Vec::new();
    for n in 0..MOST {
        let eye = Vector::new((chance(seed * 1000 + n) - 0.5) * 8.0, 1.6, 4.0);
        let share = sim.damage_share(THEM);
        while share >= 0.1 * (steps.len() + 1) as f32 {
            let seen = look(sim, eye);
            let all = (seen.rubble + seen.stands).max(1.0);
            steps.push((n, seen.rubble / all));
        }
        if share >= 0.7 {
            break;
        }
        // Somebody who wants to break the house aims at what still stands.
        let pieces = sim.pieces().iter().enumerate();
        let targets: Vec<Vector> = pieces
            .filter(|(i, p)| p.owner == THEM && p.centre().y > 0.3 && sim.piece_stands(*i))
            .map(|(_, p)| p.centre())
            .collect();
        let goal = targets[(chance(seed * 7000 + n + 500_000) * targets.len() as f32) as usize];
        let time = goal.distance(eye) / SPEED;
        let drop = Vector::Y * (9.81 * time / 2.0);
        sim.launch(Missile {
            kind: MissileKind::Stone,
            owner: Owner::You,
            at: eye,
            velocity: (goal - eye) / time + drop,
        });
        for _ in 0..(PAUSE / STEP) as usize {
            sim.step(&Intent::default());
        }
    }
    steps
}

fn main() {
    let id = std::env::args().nth(1).unwrap_or("garden_shed".into());
    let fights = std::env::args()
        .nth(2)
        .map_or(4, |n| n.parse().expect("a number"));
    let campaign = wars_levels::campaign().expect("levels load");
    let house = campaign.houses.iter().find(|h| h.id == id);
    let house = house.expect("a house with this id");
    let all: Vec<Vec<(usize, f32)>> = std::thread::scope(|scope| {
        let rules = &campaign.rules;
        let runs = (0..fights)
            .map(|seed| scope.spawn(move || fight(&mut Sim::new([house; 2], rules), seed)));
        let runs: Vec<_> = runs.collect();
        runs.into_iter()
            .map(|r| r.join().expect("no panic"))
            .collect()
    });
    println!("{id}, {fights} houses");
    for tenth in 0..7 {
        let there: Vec<_> = all.iter().filter_map(|f| f.get(tenth)).collect();
        let n = there.len().max(1) as f32;
        println!(
            "{}0% down after {:5.1} stones, rubble blocks {:3.0}% of the looks at the rest ({} houses)",
            tenth + 1,
            there.iter().map(|s| s.0 as f32).sum::<f32>() / n,
            there.iter().map(|s| s.1).sum::<f32>() / n * 100.0,
            there.len(),
        );
    }
}
