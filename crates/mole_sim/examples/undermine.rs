//! Digs out a share of the footings of a house and reports how it falls and how long the steps
//! take. Usage: undermine [house number, or 0 for all] [share of the house to undermine]

use std::time::Instant;

use mole_sim::{Claws, Event, Intent, STEP, Sim, Vector};

fn main() {
    let mut args = std::env::args()
        .skip(1)
        .map(|a| a.parse::<f32>().expect("a number"));
    let only = args.next().unwrap_or(0.0) as usize;
    let share = args.next().unwrap_or(0.6);
    let campaign = mole_levels::campaign().expect("levels load");
    for (n, house) in campaign.houses.iter().enumerate() {
        if only != 0 && only != n + 1 {
            continue;
        }
        let start = Instant::now();
        let mut sim = Sim::new(house, &campaign.rules);
        let load = start.elapsed().as_secs_f32() * 1e3;
        let mut feet: Vec<Vector> = sim.footings().collect();
        feet.sort_by(|a, b| b.x.total_cmp(&a.x));
        let (east, west) = (feet[0].x, feet[feet.len() - 1].x);
        let claws = Claws {
            speed: 60.0,
            hardness: 9,
            radius: 1.0,
        };
        let (mut times, mut fell, mut most) = (Vec::new(), Vec::new(), 0);
        for step in 0..60 * 18 {
            let reach = west + (step as f32 * STEP * 6.0).min((east - west) * share);
            while feet.last().is_some_and(|f| f.x <= reach) {
                let at = feet.pop().expect("just checked") - Vector::Y * 0.7;
                if sim.soil().sample(at) > 0.0 {
                    (0..3).for_each(|_| sim.dig_at(at, &claws));
                }
            }
            let begin = Instant::now();
            sim.step(&Intent::default());
            times.push(begin.elapsed().as_secs_f32() * 1e3);
            most = most.max(sim.moving_bodies());
            fell.extend(sim.events().iter().filter_map(|e| match e {
                Event::Fell { share, .. } if *share > 0.02 => Some(format!(
                    "{:.0}% at {:.1} s",
                    share * 100.0,
                    step as f32 * STEP
                )),
                _ => None,
            }));
        }
        times.sort_by(f32::total_cmp);
        let at = |q: usize| times[(times.len() - 1) * q / 100];
        println!(
            "{:14} {share:4} {:5} pieces, loaded in {load:3.0} ms, {:3.0}% down, strain {:.2}, at most {most:4} moving, step mean {:5.2} p95 {:5.2} max {:5.1} ms, fell: {}",
            house.id,
            sim.pieces().len(),
            sim.damage_share() * 100.0,
            sim.strain().worst,
            times.iter().sum::<f32>() / times.len() as f32,
            at(95),
            at(100),
            fell.join(", "),
        );
    }
}
