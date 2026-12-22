//! Plays a level with the real physics: something digs away the footings one by one, and the
//! residents feel and see what happens.

use mole_levels::{Campaign, Part};
use mole_residents::{Happening, Residents, Rubble, Surroundings};
use mole_sim::{Claws, Event, Intent, STEP, Sim, Vector};

/// A person's half width, and the heights at which the test feels for things that hit them.
const BODY: f32 = 0.2;
const HEIGHTS: [f32; 4] = [0.3, 0.8, 1.2, 1.7];

#[derive(Debug, Default)]
pub struct Report {
    /// Who was hit, by what and when.
    pub hit: Option<String>,
    pub woke: Option<f32>,
    pub all_out: Option<f32>,
    pub first_fall: Option<f32>,
    pub dodges: usize,
    /// Longest way somebody went in one step, in metres.
    pub jump: f32,
    pub damage: f32,
}

fn middle(part: &Part, axis: usize) -> f32 {
    f32::midpoint(part.min[axis], part.max[axis])
}

/// Digs under the footings in the order of `from`, one each `pace` seconds, and waits ten more.
/// Residents who are not `awake` notice nothing.
pub fn play(
    campaign: &Campaign,
    number: usize,
    from: [f32; 2],
    pace: f32,
    seed: u64,
    awake: bool,
) -> Report {
    let house = &campaign.houses[number];
    let mut sim = Sim::new(house, &campaign.rules);
    let mut residents = Residents::new(house, &campaign.rules, seed);
    let parts = house.parts(&campaign.rules);
    let mut footings: Vec<&Part> = parts.iter().filter(|p| p.on_soil).collect();
    let along = |p: &Part| middle(p, 0) * from[0] + middle(p, 2) * from[1];
    footings.sort_by(|a, b| along(a).total_cmp(&along(b)));

    let mut report = Report::default();
    let mut rubble = Vec::new();
    let quiet = Surroundings::default();
    let mut dug = 0;
    let last = footings.len() as f32 * pace;
    let steps = ((last + 10.0) / STEP) as usize;
    for step in 0..steps {
        let time = step as f32 * STEP;
        if dug < footings.len() && time >= dug as f32 * pace && sim.damage_share() < 0.8 {
            undermine(&mut sim, footings[dug]);
            dug += 1;
        }
        sim.step(&Intent::default());
        if step % 3 == 0 && sim.moving_bodies() > 0 {
            find_rubble(&sim, &mut rubble);
        }
        let fell = sim.events().iter().map(|e| match e {
            Event::Fell { share, .. } => *share,
            _ => 0.0,
        });
        let fell = fell.fold(0.0, f32::max);
        if fell > 0.0 {
            report.first_fall.get_or_insert(time);
        }
        let before: Vec<_> = residents.people(1.0).collect();
        let soil = sim.soil();
        let around = Surroundings {
            strain: sim.strain().worst,
            cracked: sim
                .events()
                .iter()
                .any(|e| matches!(e, Event::Cracked { .. })),
            fell,
            mole: None,
            charges: &[],
            rubble: &rubble,
            lawn: &|[x, z]| soil.sample(Vector::new(x, -0.3, z)) > 0.0,
        };
        residents.step(if awake { &around } else { &quiet });
        for (a, b) in before.iter().zip(residents.people(1.0)) {
            let way = Vector::from_array(a.at).distance(Vector::from_array(b.at));
            report.jump = report.jump.max(way);
        }
        for event in residents.events() {
            match event.what {
                Happening::WokeUp => _ = report.woke.get_or_insert(time),
                Happening::AllOut => report.all_out = Some(time),
                Happening::Dodged => report.dodges += 1,
                _ => {}
            }
        }
        if report.hit.is_none() && report.first_fall.is_some() {
            report.hit = hit(&sim, &residents).map(|hit| format!("{hit} after {time:.1} s"));
        }
    }
    report.damage = sim.damage_share();
    report
}

fn undermine(sim: &mut Sim, footing: &Part) {
    const CLAWS: Claws = Claws {
        speed: 60.0,
        hardness: 9,
        radius: 1.0,
    };
    let long = if footing.max[0] - footing.min[0] > footing.max[2] - footing.min[2] {
        0
    } else {
        2
    };
    let length = footing.max[long] - footing.min[long];
    let bites = (length / 0.5).ceil() as usize;
    for bite in 0..=bites {
        let mut at = [0, 1, 2].map(|axis| middle(footing, axis));
        at[1] = footing.min[1] - 0.7;
        at[long] = footing.min[long] + length * bite as f32 / bites as f32;
        for _ in 0..3 {
            sim.dig_at(Vector::from_array(at), &CLAWS);
        }
    }
}

fn find_rubble(sim: &Sim, rubble: &mut Vec<Rubble>) {
    rubble.clear();
    for (i, piece) in sim.pieces().iter().enumerate() {
        let at = sim.piece_pose(i).translation;
        if at.distance(piece.slab.pose.translation) > 0.3 {
            let before = sim.piece_pose_between(i, 0.0).translation;
            rubble.push(Rubble {
                at: at.to_array(),
                velocity: ((at - before) / STEP).to_array(),
                radius: piece.half.length(),
            });
        }
    }
}

/// Feels around every person for parts of the house that have moved.
fn hit(sim: &Sim, residents: &Residents) -> Option<String> {
    for (who, person) in residents.people(1.0).enumerate() {
        let feet = Vector::from_array(person.at);
        for (i, piece) in sim.pieces().iter().enumerate() {
            let (home, now) = (piece.slab.pose, sim.piece_pose(i));
            if now.translation.distance(home.translation) < 0.3
                || now.translation.distance(feet) > piece.half.length() + 2.0
            {
                continue;
            }
            for height in HEIGHTS {
                let point = now.inverse_transform_point(feet + Vector::Y * height);
                if piece.slab.distance(home.transform_point(point)) < BODY {
                    let kind = piece.kind;
                    return Some(format!("{who} at {feet} was hit by a {kind:?}"));
                }
            }
        }
    }
    None
}
