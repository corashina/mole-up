//! House 2, the first with a guard: a small cabin on twenty posts, and only the homeowner.
//!
//! He has to matter without being cruel. A mole that ignores his broom gets hurt, one that slips
//! under the cabin when he lifts it does not.

use mole_guards::{
    GuardKind, GuardPlan, GuardSpawn, Happening, Mole, Noise, NoiseKind, Squad, Vec3, World,
};

const FRAME: f32 = 1.0 / 30.0;
const DIG_SPEED: f32 = 2.3;
/// Seconds a player needs to react to a warning.
const REACTION: f32 = 0.35;
/// Seconds a player digs at one post: quick, usual and thorough. One time alone would not do,
/// because it can fall in step with his swings.
const WORK: [f32; 3] = [2.0, 4.0, 6.0];
/// How deep the mole is while it undermines a post, as measured with the real digging.
const DEPTH: f32 = -1.25;
const GAMES: u64 = 20;
/// Half the cabin's width and depth. Its floor is half a metre above the lawn.
const HALF: (f32, f32) = (3.6, 2.7);

/// Where the posts stand.
const COLUMNS: [f32; 5] = [-3.3, -1.8, 0.0, 1.8, 3.3];
const ROWS: [f32; 4] = [-2.4, -1.2, 1.2, 2.4];

struct Cabin;

impl World for Cabin {
    fn line_of_sight(&self, from: Vec3, to: Vec3) -> bool {
        (0..=40).all(|i| {
            let p = from.lerp(to, i as f32 / 40.0);
            p.y < 0.5 || p.x.abs() > HALF.0 || p.z.abs() > HALF.1
        })
    }
}

fn hits_taken(seed: u64, seconds: f32, dodges: bool) -> u32 {
    let patrol = [(6.0, 5.0), (6.0, -5.0), (-6.0, -5.0), (-6.0, 5.0)];
    let homeowner = GuardSpawn::new(GuardKind::Homeowner, Vec3::new(0.0, 0.0, 4.5))
        .patrolling(patrol.map(|(x, z)| Vec3::new(x, 0.0, z)));
    let mut squad = Squad::new(GuardPlan {
        garden: (Vec3::new(-14.0, 0.0, -14.0), Vec3::new(14.0, 0.0, 14.0)),
        walls: vec![(
            Vec3::new(-HALF.0, 0.0, -HALF.1),
            Vec3::new(HALF.0, 0.0, HALF.1),
        )],
        guards: vec![homeowner],
        hearing: 1.2,
        seed,
    });
    let mut posts = Vec::new();
    for z in ROWS {
        posts.extend(COLUMNS.map(|x| Vec3::new(x, DEPTH, z)));
    }

    let mut at = Vec3::new(-10.0, DEPTH, -10.0);
    let mut warning: Option<(Vec3, f32)> = None;
    let mut fleeing = 0.0;
    let mut shelter = at;
    for post in posts {
        let mut work = seconds;
        while work > 0.0 && squad.hits_left() > 0 {
            fleeing -= FRAME;
            if let Some((target, wait)) = &mut warning {
                *wait -= FRAME;
                if dodges && *wait <= 0.0 {
                    if target.ground_distance(at) < 2.5 {
                        // To the other side of the middle, and a little deeper.
                        shelter = Vec3::new(-0.5 * at.x, -2.2, -at.z.signum());
                        fleeing = 2.0;
                    }
                    warning = None;
                }
            }
            if at.ground_distance(post) < 0.8 {
                work -= FRAME;
            }
            // Scratches from side to side while it works on a post.
            let wiggle = Vec3::new(0.4 * (work * 2.5).cos(), 0.0, 0.4 * (work * 2.5).sin());
            let goal = if fleeing > 0.0 {
                shelter
            } else {
                post + wiggle
            };
            let way = goal - at;
            at = at + way.normalized() * way.length().min(DIG_SPEED * FRAME);
            squad.report_noise(Noise::new(NoiseKind::Dig, at));
            for event in squad.update(
                FRAME,
                Mole {
                    at,
                    surfaced: false,
                },
                &Cabin,
            ) {
                if let Happening::WindingUp { target, .. } = event.what {
                    warning = Some((target, REACTION));
                }
            }
        }
    }
    3 - squad.hits_left()
}

#[test]
fn the_homeowner_is_worth_dodging() {
    let total = |dodges| {
        let games = WORK
            .into_iter()
            .flat_map(|w| (0..GAMES).map(move |g| (g, w)));
        games
            .map(|(seed, work)| hits_taken(seed, work, dodges))
            .sum::<u32>()
    };
    let (careful, careless) = (total(true), total(false));
    let games = GAMES * WORK.len() as u64;
    println!("hits in {games} games: {careful} when dodging, {careless} when not");
    assert!(careful <= 6, "dodging still cost {careful} hits");
    assert!(careless >= 45, "ignoring him cost only {careless} hits");
}
