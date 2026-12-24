//! Plays whole fights the way an ordinary player would, and checks how they end.

use wars_app::{Fight, Intent};
use wars_levels::campaign;
use wars_sim::{Owner, STEP, Sim, Vector};
use wars_tools::{CALL_PRICE, Kit, Tool, Weapon, aim::aim};

/// Nobody aims better than this, in radians.
const SHAKY: f32 = 0.05;

/// How a fight went: who won and after how many seconds, and the damage to both houses.
#[derive(Debug)]
struct Ended {
    won: bool,
    seconds: f32,
    yours: f32,
    theirs: f32,
}

/// Throws at the neighbour's house from the garden, and calls a plane when there are coins for it.
/// `pause` is the time between two throws.
fn play(house: usize, seed: u64, pause: f32) -> Ended {
    let campaign = campaign().expect("the levels load");
    let houses = campaign.pair(house);
    let sim = Sim::new(houses, &campaign.rules);
    let mut fight = Fight::new(sim, houses, &campaign.rules, [Kit::default(); 2], seed);
    let steps = |seconds: f32| (seconds / STEP) as usize;
    let mut throws = 0_usize;
    let mut next = steps(3.0);
    let mut hold = None;
    let mut intent = Intent::default();
    let mut step = 0;
    while step < steps(1500.0) && fight.winner().is_none() {
        step += 1;
        let down = fight.sim().down(Owner::You) > 0.0;
        if down {
            (hold, next) = (None, step + 30);
            intent.fire = false;
        } else if let Some(until) = hold {
            intent.fire = step < until;
            if step >= until {
                (hold, next) = (None, step + steps(pause));
            }
        } else if step >= next {
            throws += 1;
            let pieces = fight.sim().pieces();
            let standing: Vec<Vector> = (0..pieces.len())
                .filter(|&i| pieces[i].owner == Owner::Neighbour && fight.sim().piece_stands(i))
                .map(|i| pieces[i].centre())
                .filter(|at| at.y > 0.5)
                .collect();
            // Aims at one spot a few times and then at another, as people do.
            let spot = (throws / 4 * 97 + seed as usize * 31) % standing.len();
            let rich = fight.coins(Owner::You) >= CALL_PRICE;
            let (weapon, tool) = if rich {
                (Weapon::Phone, Tool::PLANE)
            } else {
                (Weapon::Rocks, Tool::Rocks)
            };
            let eye = fight.sim().person().eye();
            let miss = |k: usize| ((throws * k) as f32).sin() * SHAKY;
            if let Some(aim) = aim(weapon, eye, standing[spot]) {
                intent.yaw = aim.yaw + miss(7);
                intent.pitch = aim.pitch + miss(13);
                intent.tool = tool;
                intent.fire = true;
                hold = Some(step + steps(aim.hold).max(2));
            } else {
                next = step + 5;
            }
        }
        fight.step(&intent);
    }
    Ended {
        won: fight.winner().is_some_and(|(who, _)| who == Owner::You),
        seconds: step as f32 * STEP,
        yours: fight.damage(Owner::You),
        theirs: fight.damage(Owner::Neighbour),
    }
}

#[test]
fn a_player_who_keeps_attacking_wins_the_first_fight() {
    let ended = play(0, 1, 1.6);
    assert!(ended.won, "{ended:?}");
    assert!(ended.theirs > ended.yours, "{ended:?}");
    assert!(
        ended.seconds > 60.0,
        "the house falls too easily: {ended:?}"
    );
}

#[test]
fn a_player_who_does_nothing_loses() {
    let campaign = campaign().expect("the levels load");
    let houses = campaign.pair(0);
    let mut fight = Fight::new(
        Sim::new(houses, &campaign.rules),
        houses,
        &campaign.rules,
        [Kit::default(); 2],
        1,
    );
    let mut step = 0;
    while fight.winner().is_none() && step < 60 * 1200 {
        fight.step(&Intent::default());
        step += 1;
    }
    let minutes = step as f32 * STEP / 60.0;
    assert_eq!(
        fight.winner().map(|won| won.0),
        Some(Owner::Neighbour),
        "{minutes} minutes"
    );
    println!("lost after {minutes} minutes");
    assert!(minutes > 2.0, "it gives the player time: {minutes} minutes");
}

#[test]
#[ignore = "prints the balance"]
fn balance() {
    std::thread::scope(|scope| {
        for (seed, pause) in [(1, 0.8), (2, 0.8), (3, 1.6), (4, 1.6)] {
            scope.spawn(move || println!("pause {pause}: {:?}", play(0, seed, pause)));
        }
    });
}
