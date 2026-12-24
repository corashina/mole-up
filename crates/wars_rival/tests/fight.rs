//! Whole fights between two computer players with the real tools, to see that nobody gets stuck
//! and that a fight has the length we want.
//!
//! The houses are only a list of spots that break one by one, so that many fights take seconds.
//! The shares below are chosen so that fights take as long as on real houses, where
//! `cargo run --release -p wars_rival --example duel` plays them.

mod common;

use common::{Plot, house, tools, turned, yard};
use wars_core::{GRAVITY, Owner};
use wars_rival::{Character, Doing, Foe, Rival, Scene};
use wars_tools::{Event, Job, JobKind, Load, Order, STEP, Tools, Vec3, World};

const WIN: f32 = 0.7;
const COINS_FOR_A_HOUSE: f32 = 700.0;
const SPOTS: usize = 30;
const CHEST: Vec3 = Vec3::new(0.0, 0.9, 0.0);
/// Something that flies past closer than this hits the person.
const BODY: f32 = 0.6;

/// Share of a house that one hit destroys, as `examples/duel.rs` measures it.
fn breaks(load: Load) -> f32 {
    match load {
        Load::Rock | Load::Potato => 0.006,
        Load::TennisBall => 0.0,
        Load::Stone | Load::Furniture(_) => 0.03,
        Load::Piano | Load::Bathtub => 0.09,
        _ => 0.013,
    }
}

struct Side {
    rival: Rival,
    /// Spots of the house, and what is left of each.
    spots: Vec<(Vec3, f32)>,
    broken: f32,
    coins: f32,
    log: Log,
}

#[derive(Clone, Debug, Default)]
struct Log {
    rocks: u32,
    stones: u32,
    planes: u32,
    hits: u32,
    repairs: u32,
    fixed_catapults: u32,
    knocks: u32,
    idle: f32,
    /// Longest time that they just stood there after the quiet start.
    longest_idle: f32,
}

impl Side {
    fn new(owner: Owner, who: Character, seed: u64) -> Self {
        let mut spots = Vec::new();
        for x in [-4.0, -2.0, 0.0, 2.0, 4.0] {
            for (y, z) in [
                (1.0, 8.0),
                (2.8, 8.0),
                (4.8, 8.0),
                (6.0, 10.0),
                (6.0, 12.0),
                (6.0, 14.0),
            ] {
                spots.push((turned(owner, Vec3::new(x, y, z)), 1.0 / SPOTS as f32));
            }
        }
        Self {
            rival: Rival::new(owner, who, yard(owner), seed),
            spots,
            broken: 0.0,
            coins: 0.0,
            log: Log::default(),
        }
    }

    /// Breaks the house around `at`, and returns how much of it.
    fn damage(&mut self, at: Vec3, mut share: f32) -> f32 {
        let before = self.broken;
        self.spots
            .sort_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)));
        for (_, left) in &mut self.spots {
            let part = share.min(*left);
            *left -= part;
            share -= part;
            self.broken += part;
        }
        self.spots.retain(|s| s.1 > 1e-6);
        self.broken - before
    }
}

struct Outcome {
    seconds: f32,
    winner: Option<Owner>,
    /// As by [`Owner::index`].
    logs: [Log; 2],
}

struct Flying {
    load: Load,
    owner: Owner,
    at: Vec3,
    velocity: Vec3,
}

fn fight(neighbour: Character, player: Character, seed: u64, limit: f32) -> Outcome {
    let mut sides = [
        Side::new(Owner::You, player, seed + 7919),
        Side::new(Owner::Neighbour, neighbour, seed),
    ];
    let mut tools = tools(seed as u32);
    let mut jobs: Vec<Job> = Vec::new();
    let mut flying: Vec<Flying> = Vec::new();
    let mut next_hole = 0;
    let steps = (limit / STEP) as u32;
    for step in 0..steps {
        let people = Owner::BOTH.map(|owner| {
            let foe = &sides[owner.other().index()];
            let targets: Vec<_> = foe.spots.iter().map(|s| s.0).collect();
            let me = &sides[owner.index()];
            let scene = Scene {
                foe: Foe {
                    at: foe.rival.view().at,
                    safe: foe.rival.is_safe(),
                },
                damage: me.broken,
                foe_damage: foe.broken,
                coins: me.coins as u32,
                targets: &targets,
                tools: &tools,
            };
            let me = &mut sides[owner.index()];
            let person = me.rival.step(&scene, &Plot);
            let view = me.rival.view();
            let (min, max) = house(owner);
            let (above, below) = (view.at.cmpgt(min.with_y(-1.0)), view.at.cmplt(max));
            assert!(view.at.is_finite());
            assert!(!(above & below).all(), "stands in a wall at {}", view.at);
            if view.doing == Doing::Standing && step as f32 * STEP > 10.0 {
                me.log.idle += STEP;
                me.log.longest_idle = me.log.longest_idle.max(me.log.idle);
            } else {
                me.log.idle = 0.0;
            }
            person
        });
        tools.step(&people, &jobs, &Plot);
        carry_out(&tools, &mut sides, &mut jobs, &mut flying);

        flying.retain_mut(|f| {
            let from = f.at;
            f.velocity.y -= GRAVITY * STEP;
            f.at += f.velocity * STEP;
            let body = &sides[f.owner.other().index()].rival;
            let in_the_way = f.at.distance(body.view().at + CHEST) < BODY && !body.is_safe();
            let Some(at) = Plot.ray(from, f.at).or(in_the_way.then_some(f.at)) else {
                return true;
            };
            land(f, at, &mut tools, &mut sides, &mut jobs, &mut next_hole);
            false
        });

        // If both pass it in the same step, the player wins.
        let lost = |owner: Owner| sides[owner.index()].broken >= WIN;
        if let Some(loser) = [Owner::Neighbour, Owner::You]
            .into_iter()
            .find(|&o| lost(o))
        {
            return Outcome {
                seconds: step as f32 * STEP,
                winner: Some(loser.other()),
                logs: sides.map(|s| s.log),
            };
        }
    }
    Outcome {
        seconds: limit,
        winner: None,
        logs: sides.map(|s| s.log),
    }
}

/// Does what the tools ask for, as the simulation will.
fn carry_out(tools: &Tools, sides: &mut [Side; 2], jobs: &mut Vec<Job>, flying: &mut Vec<Flying>) {
    for order in tools.orders() {
        match *order {
            Order::Launch {
                load,
                owner,
                at,
                velocity,
            } => {
                let log = &mut sides[owner.index()].log;
                match load {
                    Load::Rock | Load::Potato | Load::TennisBall => log.rocks += 1,
                    Load::Stone | Load::Furniture(_) => log.stones += 1,
                    Load::Piano | Load::Bathtub => log.planes += 1,
                    _ => {}
                }
                flying.push(Flying {
                    load,
                    owner,
                    at,
                    velocity,
                });
            }
            Order::Patch { owner, job } => {
                jobs.retain(|j| j.id != job);
                sides[owner.index()].log.repairs += 1;
            }
            Order::Prop { .. }
            | Order::Burn { .. }
            | Order::Mud { .. }
            | Order::Hit { .. }
            | Order::KnockOver { .. }
            | Order::Give { .. }
            | Order::Strike { .. }
            | Order::Soak { .. }
            | Order::Blow { .. }
            | Order::Carry { .. }
            | Order::Drop { .. } => {}
            Order::Pay { owner, coins } => sides[owner.index()].coins -= coins as f32,
            _ => {}
        }
    }
    for event in tools.events() {
        if let Event::MachineFixed { owner, .. } = event {
            sides[owner.index()].log.fixed_catapults += 1;
        }
    }
}

fn land(
    what: &Flying,
    at: Vec3,
    tools: &mut Tools,
    sides: &mut [Side; 2],
    jobs: &mut Vec<Job>,
    next_hole: &mut u32,
) {
    tools.hit(what.load, at);
    for side in sides.iter_mut() {
        let chest = side.rival.view().at + CHEST;
        if chest.distance(at) < what.load.reach() && side.rival.knock_over() {
            side.log.knocks += 1;
        }
    }
    let hit = Owner::of_side(at.z);
    let (min, max) = house(hit);
    let at_house = (at.cmpge(min - 0.1) & at.cmple(max + 0.1)).all() && at.y > 0.05;
    if !at_house || hit == what.owner {
        return;
    }
    let share = sides[hit.index()].damage(at, breaks(what.load));
    let thrower = &mut sides[what.owner.index()];
    thrower.coins += share * COINS_FOR_A_HOUSE;
    thrower.log.hits += 1;
    if what.load != Load::Rock {
        *next_hole += 1;
        jobs.push(Job {
            id: *next_hole,
            owner: hit,
            kind: JobKind::Hole,
            at,
            out: if at.y < 5.9 {
                Vec3::Z * -hit.sign()
            } else {
                Vec3::Y
            },
        });
    }
}

/// Fights many times. Returns the share that the player wins and the usual length in seconds.
fn many(name: &str, player: &Character, games: u64) -> (f32, f32) {
    let fights: Vec<_> = (0..games)
        .map(|seed| fight(Character::pensioner(), player.clone(), seed, 1200.0))
        .collect();
    let won = fights
        .iter()
        .filter(|f| f.winner == Some(Owner::You))
        .count();
    let won = won as f32 / games as f32;
    let mut lengths: Vec<_> = fights.iter().map(|f| f.seconds).collect();
    lengths.sort_by(f32::total_cmp);
    let at = |tenth: usize| lengths[lengths.len() * tenth / 10];
    println!(
        "{name}: wins {won:.2}, takes {:.0} / {:.0} / {:.0} s",
        at(1),
        at(5),
        at(9)
    );
    for (who, i) in [("player", 0), ("neighbour", 1)] {
        let mean = |count: fn(&Log) -> u32| {
            fights.iter().map(|f| count(&f.logs[i])).sum::<u32>() as f32 / games as f32
        };
        println!(
            "  {who:9} rocks {:.0}, stones {:.1}, planes {:.1}, hits {:.0}, planks {:.1}, catapult fixed {:.1}, knocked over {:.1}",
            mean(|l| l.rocks),
            mean(|l| l.stones),
            mean(|l| l.planes),
            mean(|l| l.hits),
            mean(|l| l.repairs),
            mean(|l| l.fixed_catapults),
            mean(|l| l.knocks),
        );
    }
    (won, at(5))
}

#[test]
fn the_same_seed_gives_the_same_fight() {
    let play = || fight(Character::pensioner(), Character::average(), 42, 600.0);
    let (a, b) = (play(), play());
    assert_eq!(a.seconds, b.seconds);
    assert_eq!(a.winner, b.winner);
    assert_eq!(format!("{:?}", a.logs), format!("{:?}", b.logs));
}

#[test]
fn a_player_who_does_nothing_loses_but_not_at_once() {
    let asleep = Character {
        likes_rocks: 0.0,
        likes: &[],
        repair_pause: None,
        ..Character::beginner()
    };
    let (won, seconds) = many("asleep", &asleep, 50);
    assert!(won < 0.05, "won {won} of the fights asleep");
    assert!(seconds > 120.0, "lost after only {seconds} s");
}

#[test]
fn a_player_who_understands_the_game_wins_and_a_beginner_has_a_chance() {
    let (average, _) = many("average", &Character::average(), 200);
    let (beginner, _) = many("beginner", &Character::beginner(), 200);
    assert!(average > 0.75, "won only {average}");
    assert!((0.2..0.7).contains(&beginner), "a beginner won {beginner}");
}

#[test]
fn no_neighbour_stands_around_for_long_and_every_fight_ends() {
    let campaign = wars_levels::campaign().expect("the levels load");
    for house in &campaign.houses {
        for seed in 0..10 {
            let who = Character::of(&house.id);
            // A nap is part of the plan.
            let nap = who.breaks.map_or(0.0, |(_, seconds)| seconds);
            let rest = who.rest.0;
            let end = fight(who, Character::average(), seed, 1200.0);
            assert!(end.winner.is_some(), "{} {seed} never ended", house.id);
            let idle = end.logs[Owner::Neighbour.index()].longest_idle;
            // The longest wait is the one beside the shadow of a plane, which is seen for 5 seconds. A
            // stone can come right after it, because catapults fire whenever they are loaded.
            // After that they take as long for the next idea as they always do.
            let most = 6.5 + rest + nap;
            assert!(idle < most, "{}: stood for {idle} s in {seed}", house.id);
        }
    }
}
