//! Plays whole fights the way an ordinary player would, and checks how they end.

use wars_app::{Fight, Intent};
use wars_levels::campaign;
use wars_rival::Character;
use wars_sim::{Owner, STEP, Sim, Vector};
use wars_tools::{Item, Kit, Tool, Weapon, aim::aim};

/// Ten tools that break no wall by themselves, and how much their owner likes each.
const DEFENDS: &[(&str, f32)] = &[
    ("trampoline", 0.9),
    ("butterfly_net", 0.9),
    ("rug", 0.9),
    ("leaf_blower", 0.9),
    ("cardboard_house", 0.9),
    ("mattress", 0.9),
    ("mirror", 0.9),
    ("barbecue", 0.8),
    ("party_speaker", 0.8),
    ("paint_balloon", 0.8),
];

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

/// Throws rocks at the first house from the garden, because a new player has nothing else.
/// `pause` is the time between two throws.
fn play(seed: u64, pause: f32) -> Ended {
    play_against(
        Character::homeowner(),
        Kit::new([Item::Gnomes]),
        seed,
        pause,
    )
}

fn play_against(who: Character, brings: Kit, seed: u64, pause: f32) -> Ended {
    let campaign = campaign().expect("the levels load");
    let houses = campaign.pair(0);
    let sim = Sim::new(houses, &campaign.rules);
    let kits = [Kit::new([]), brings];
    let mut fight = Fight::against(who, sim, houses, &campaign.rules, kits, seed);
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
            let eye = fight.sim().person().eye();
            let miss = |k: usize| ((throws * k) as f32).sin() * SHAKY;
            if let Some(aim) = aim(Weapon::Rocks, eye, standing[spot]) {
                intent.yaw = aim.yaw + miss(7);
                intent.pitch = aim.pitch + miss(13);
                intent.tool = Tool::Rocks;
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
    let ended = play(1, 1.6);
    assert!(ended.won, "{ended:?}");
    assert!(ended.theirs > ended.yours, "{ended:?}");
    assert!(
        ended.seconds > 60.0,
        "the house falls too easily: {ended:?}"
    );
}

/// Somebody who only defends, with ten tools and perfect timing, still loses to rocks.
#[test]
fn nobody_holds_out_for_ever() {
    let who = Character {
        likes_rocks: 0.0,
        likes: DEFENDS,
        timing: (1.0, 0.0),
        ..Character::pest_controller()
    };
    let brings = Kit::new(DEFENDS.iter().filter_map(|one| Item::from_id(one.0)));
    assert_eq!(brings.items().count(), 10);
    let ended = play_against(who, brings, 1, 1.6);
    assert!(ended.won, "{ended:?}");
}

#[test]
#[ignore = "prints the balance"]
fn balance() {
    std::thread::scope(|scope| {
        for (seed, pause) in [(1, 0.8), (2, 0.8), (3, 1.6), (4, 1.6)] {
            scope.spawn(move || println!("pause {pause}: {:?}", play(seed, pause)));
        }
    });
}
