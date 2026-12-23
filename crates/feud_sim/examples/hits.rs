//! Shows what one hit of each strength destroys, and how a house breaks room by room when somebody
//! aims at one corner.
//! Usage: hits [id of a house]

use feud_sim::{Event, Intent, Owner, Sim, Vector};

const THEM: Owner = Owner::Neighbour;

fn wait(sim: &mut Sim, steps: usize) -> Vec<String> {
    let mut fell = Vec::new();
    for _ in 0..steps {
        sim.step(&Intent::default());
        for event in sim.events() {
            if let Event::RoomFell { room, .. } = event {
                fell.push(sim.rooms()[*room].id.clone());
            }
        }
    }
    fell
}

fn main() {
    let id = std::env::args().nth(1).unwrap_or("brick_cottage".into());
    let campaign = feud_levels::campaign().expect("levels load");
    let house = campaign.houses.iter().find(|h| h.id == id);
    let house = house.expect("a house with this id");
    let fresh = || Sim::new([house; 2], &campaign.rules);

    // Places on all four sides and the roof, each with the way a thing flies there.
    let sim = fresh();
    let feet: Vec<Vector> = sim.footings(THEM).collect();
    let low = feet.iter().fold(Vector::INFINITY, |a, b| a.min(*b));
    let high = feet.iter().fold(Vector::NEG_INFINITY, |a, b| a.max(*b));
    let middle = (low + high) / 2.0;
    let mut places = Vec::new();
    for k in 0..20 {
        let turn = k as f32 / 20.0 * std::f32::consts::TAU;
        let out = Vector::new(turn.sin(), 0.0, turn.cos());
        for y in [1.4, 3.8, 6.2] {
            if let Some(aim) = sim.look_at(middle + out * 11.0 + Vector::Y * y, -out, 20.0) {
                places.push((aim.at, -out));
            }
        }
    }
    println!("{id}: {} pieces in two houses", sim.pieces().len());
    for energy in [400.0, 2800.0, 40_000.0, 82_000.0] {
        let chunk = places.len().div_ceil(4);
        let mut shares: Vec<f32> = std::thread::scope(|scope| {
            let one = |(at, way): &(Vector, Vector)| {
                let mut sim = fresh();
                sim.hit(*at, *way, energy);
                wait(&mut sim, 300);
                sim.damage_share(THEM) * 100.0
            };
            let runs: Vec<_> = places
                .chunks(chunk)
                .map(|p| scope.spawn(move || p.iter().map(one).collect::<Vec<_>>()))
                .collect();
            runs.into_iter()
                .flat_map(|r| r.join().expect("no panic"))
                .collect()
        });
        shares.sort_by(f32::total_cmp);
        let mean = shares.iter().sum::<f32>() / shares.len() as f32;
        println!(
            "one hit of {energy} J: mean {mean:.2}%, middle {:.2}%, largest {:.2}%",
            shares[shares.len() / 2],
            shares[shares.len() - 1]
        );
    }
    // The same corner of the ground floor from two sides, 1 s apart.
    for (energy, most) in [(400.0, 60), (2800.0, 40)] {
        let mut sim = fresh();
        print!("{energy} J at the front, from the left corner on:");
        for n in 0..most {
            let across = low.x + 0.4 + (n % 9) as f32 * 0.45 + (n / 27) as f32 * 3.0;
            let eye = Vector::new(across, 0.7 + (n / 9 % 3) as f32 * 0.8, high.z + 5.0);
            if let Some(aim) = sim.look_at(eye, -Vector::Z, 20.0) {
                sim.hit(aim.at, -Vector::Z, energy);
            }
            let fell = wait(&mut sim, 60);
            if !fell.is_empty() || n % 10 == 9 {
                let share = sim.damage_share(THEM) * 100.0;
                print!(" #{} {share:.0}% {}", n + 1, fell.join(" "));
            }
        }
        println!();
    }
}
