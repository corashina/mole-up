//! Keeps the game winnable: dodging the warnings must pay off, ignoring them must not.
//!
//! Scripted moles dig along the foundations of an 8 m house that all four guards defend. They
//! make the same noise and move at the same speed. Some turn away from whatever the guards
//! announce, the others just carry on.

use mole_guards::{
    GuardKind, GuardPlan, GuardSpawn, Happening, Mole, Noise, NoiseKind, OpenGround, Squad, Vec3,
};

const FRAME: f32 = 1.0 / 30.0;
/// Net speeds from slowly hollowing out a spot to tunnelling flat out, with the first claws and
/// with the best.
const SPEEDS: [f32; 4] = [0.7, 1.4, 2.3, 3.4];
/// Fleeing is flat out, whatever the mole was doing.
const FLEEING: f32 = 2.3;
/// Seconds a player needs to react to a warning.
const REACTION: f32 = 0.35;
const MINUTES: u32 = 3;
/// Fewer games than this say more about luck than about the guards.
const GAMES: u64 = 60;

fn defended_house(seed: u64) -> Squad {
    let corners = [(6.0, 6.0), (-6.0, 6.0), (-6.0, -6.0), (6.0, -6.0)];
    let corners = corners.map(|(x, z)| Vec3::new(x, 0.0, z));
    let kinds = [
        GuardKind::Homeowner,
        GuardKind::Dog,
        GuardKind::Gardener,
        GuardKind::PestController,
    ];
    let guards = kinds.into_iter().zip(corners);
    Squad::new(GuardPlan {
        garden: (Vec3::new(-12.0, 0.0, -12.0), Vec3::new(12.0, 0.0, 12.0)),
        walls: vec![(Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, 0.0, 4.0))],
        guards: guards
            .map(|(kind, at)| GuardSpawn::new(kind, at).patrolling(corners))
            .collect(),
        hearing: 1.0,
        seed,
    })
}

/// The furthest of a few spots around the mole from `danger`, still near the house.
fn escape(mole: Vec3, danger: Vec3) -> Vec3 {
    let spots = (0..12).map(|i| {
        let angle = i as f32 * std::f32::consts::TAU / 12.0;
        Vec3::new(mole.x + angle.cos() * 5.0, -2.0, mole.z + angle.sin() * 5.0)
    });
    spots
        .filter(|p| p.x.abs() < 8.0 && p.z.abs() < 8.0)
        .max_by(|a, b| {
            a.ground_distance(danger)
                .total_cmp(&b.ground_distance(danger))
        })
        .unwrap_or(mole)
}

fn hits_left(seed: u64, speed: f32, dodges: bool) -> u32 {
    let mut squad = defended_house(seed);
    let mut at = Vec3::new(9.0, -1.5, 9.0);
    let mut goal = Vec3::ZERO;
    let mut turn = seed as f32;
    let mut fleeing = 0.0;
    // What was announced, and how long until the player has understood it.
    let mut announced: Option<(Vec3, f32)> = None;
    for _ in 0..MINUTES * 60 * 30 {
        fleeing -= FRAME;
        if let Some((_, wait)) = &mut announced {
            *wait -= FRAME;
        }
        if dodges && fleeing <= 0.0 {
            let cloud = squad
                .clouds()
                .iter()
                .find(|c| c.at.ground_distance(at) < c.radius + 0.7);
            let trap = squad.traps().iter().find(|t| t.at.distance(at) < 1.1);
            let warning = announced.filter(|(_, wait)| *wait <= 0.0);
            let danger = warning
                .map(|(target, _)| target)
                .filter(|target| target.ground_distance(at) < 3.0)
                .or(cloud.map(|c| c.at))
                .or(trap.map(|t| t.at));
            if let Some(danger) = danger {
                announced = None;
                goal = escape(at, danger);
                fleeing = 2.0;
            }
        }
        if at.distance(goal) < 0.1 {
            // Works its way along the foundations, sometimes shallow and sometimes deep.
            turn += 0.5;
            goal = Vec3::new(
                turn.sin() * 3.6,
                -1.5 + 0.9 * (turn * 1.7).sin(),
                turn.cos() * 3.6,
            );
        }
        let speed = if fleeing > 0.0 {
            speed.max(FLEEING)
        } else {
            speed
        };
        at = at + (goal - at).normalized() * (speed * FRAME).min(at.distance(goal));
        squad.report_noise(Noise::new(NoiseKind::Dig, at));
        for event in squad.update(
            FRAME,
            Mole {
                at,
                surfaced: false,
            },
            &OpenGround,
        ) {
            if let Happening::WindingUp { target, .. } = event.what {
                announced = Some((target, REACTION));
            }
        }
    }
    squad.hits_left()
}

#[test]
fn dodging_pays_off_and_ignoring_the_guards_does_not() {
    let survivors = |speed, dodges| {
        (0..GAMES)
            .filter(|&seed| hits_left(seed, speed, dodges) > 0)
            .count() as u64
    };
    // Side by side, because these are many games.
    let results = std::thread::scope(|scope| {
        let runs = SPEEDS
            .map(|speed| scope.spawn(move || (survivors(speed, true), survivors(speed, false))));
        runs.map(|run| run.join().unwrap())
    });
    for (speed, (careful, careless)) in SPEEDS.into_iter().zip(results) {
        println!("{speed} m/s: {careful} careful and {careless} careless moles survived");
        assert!(
            careful * 100 >= GAMES * 85,
            "only {careful} of {GAMES} careful moles survived at {speed} m/s"
        );
        assert!(
            careless * 100 <= GAMES * 35,
            "{careless} of {GAMES} careless moles survived at {speed} m/s"
        );
    }
}
