//! Prints a one-line summary of every level: `cargo run --example report`.

use mole_levels::{PartKind, Support, campaign, plan, problems};

fn main() -> Result<(), serde_json::Error> {
    let campaign = campaign()?;
    println!(
        "house           parts  mass t  surface m2  footings  to win  dig s  biggest stage  all down  best single"
    );
    for house in &campaign.houses {
        let support = Support::new(house, &campaign.rules);
        let claws = &campaign.shop.claws[house.claws_needed - 1];
        let plan = plan(house, &campaign.rules, claws.max_hardness, claws.dig_speed);
        let all: Vec<usize> = support.undermineable().collect();
        let above = support.parts.iter().filter(|p| p.kind != PartKind::Footing);
        let mass: f32 = above
            .clone()
            .map(|p| p.volume() * campaign.rules.materials[&p.material].density)
            .sum();
        let surface: f32 = above.map(|p| largest_face(p.min, p.max)).sum();
        let (count, seconds, stage) = plan.map_or((0, 0.0, 0.0), |p| {
            let jumps = p
                .stages
                .iter()
                .scan(0.0, |last, s| Some(s - std::mem::replace(last, *s)));
            (p.footings.len(), p.dig_seconds, jumps.fold(0.0, f32::max))
        });
        println!(
            "{:<15} {:>5} {:>7.0} {:>11.0} {:>9} {:>7} {:>6.0} {:>13.0}% {:>8.0}% {:>11.0}%",
            house.id,
            support.parts.len(),
            mass / 1000.0,
            surface,
            all.len(),
            count,
            seconds,
            stage * 100.0,
            support.share(&support.collapse(&all)) * 100.0,
            support.weak_points()[0].share * 100.0,
        );
    }
    for problem in problems(&campaign) {
        println!("PROBLEM {problem}");
    }
    Ok(())
}

fn largest_face(min: [f32; 3], max: [f32; 3]) -> f32 {
    let [x, y, z] = std::array::from_fn(|i| max[i] - min[i]);
    (x * y).max(y * z).max(x * z)
}
