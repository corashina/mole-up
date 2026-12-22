//! House 2, the first with a guard: a small cabin on eight posts, and only the homeowner.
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
/// Seconds of digging it takes to undermine one post.
const WORK: f32 = 12.0;
const GAMES: u64 = 20;
/// Half the cabin's width and depth. Its floor is half a metre above the lawn.
const HALF: (f32, f32) = (3.6, 2.7);

struct Cabin;

impl World for Cabin {
    fn line_of_sight(&self, from: Vec3, to: Vec3) -> bool {
        (0..=40).all(|i| {
            let p = from.lerp(to, i as f32 / 40.0);
            p.y < 0.5 || p.x.abs() > HALF.0 || p.z.abs() > HALF.1
        })
    }
}

fn hits_taken(seed: u64, dodges: bool) -> u32 {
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
        hearing: 1.0,
        seed,
    });
    let around = [(-3.3, -2.4), (-1.1, -2.4), (1.1, -2.4), (3.3, -2.4)];
    let mut posts: Vec<Vec3> = around.map(|(x, z)| Vec3::new(x, -0.7, z)).to_vec();
    posts.extend(around.map(|(x, z)| Vec3::new(-x, -0.7, -z)));

    let mut at = Vec3::new(-10.0, -0.7, -10.0);
    let mut warning: Option<(Vec3, f32)> = None;
    let mut fleeing = 0.0;
    let mut shelter = at;
    for post in posts {
        let mut work = WORK;
        while work > 0.0 && squad.hits_left() > 0 {
            fleeing -= FRAME;
            if let Some((target, wait)) = &mut warning {
                *wait -= FRAME;
                if dodges && *wait <= 0.0 {
                    if target.ground_distance(at) < 2.5 {
                        // To the other side of the middle, and a little deeper.
                        shelter = Vec3::new(-0.5 * at.x, -1.6, -at.z.signum());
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
    let total = |dodges| (0..GAMES).map(|seed| hits_taken(seed, dodges)).sum::<u32>();
    let (careful, careless) = (total(true), total(false));
    println!("hits in {GAMES} games: {careful} when dodging, {careless} when not");
    assert!(careful <= 4, "dodging still cost {careful} hits");
    assert!(careless >= 15, "ignoring him cost only {careless} hits");
}
