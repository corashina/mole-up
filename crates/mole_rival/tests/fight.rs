//! Whole fights between two computer players on a simple plot, to see that nobody gets stuck, that
//! warnings can be dodged and that a fight has the length we want.
//!
//! The houses are only a list of spots that break one by one. The real ones fall in
//! `mole_sim`, so the shares below are estimates until the game itself measures them.

use mole_rival::tools::{CATAPULT_ANGLE, GRAVITY, Weapon, speed};
use mole_rival::{
    Character, Doing, Foe, Intent, Job, JobKind, Rival, STEP, Scene, Threat, Tool, Vec3, Yard,
};

/// Share of a house that one hit destroys.
const ROCK: f32 = 0.008;
const STONE: f32 = 0.035;
const PIANO: f32 = 0.10;
const WIN: f32 = 0.7;

const RELOAD: f32 = 8.0;
const CATAPULT_WARNING: f32 = 1.0;
const PLANE_FLIGHT: f32 = 10.0;
const PLANE_SHADOW: f32 = 5.0;
const PLANE_PRICE: f32 = 100.0;
const COINS_FOR_A_HOUSE: f32 = 700.0;

/// Both sides use the neighbour's half of the plot. What crosses the fence is turned around.
const HOUSE: (Vec3, Vec3) = (Vec3::new(-5.0, 0.0, -16.0), Vec3::new(5.0, 6.0, -8.0));
const CATAPULT: Vec3 = Vec3::new(3.0, 0.0, -4.0);
const PILE: Vec3 = Vec3::new(-7.0, 0.0, -7.0);

fn across(p: Vec3) -> Vec3 {
    Vec3::new(-p.x, p.y, -p.z)
}

fn inside(p: Vec3, (min, max): (Vec3, Vec3)) -> bool {
    p.x > min.x && p.x < max.x && p.y > min.y && p.y < max.y && p.z > min.z && p.z < max.z
}

fn free_view(a: Vec3, b: Vec3) -> bool {
    (0..=60).all(|i| {
        let p = a.lerp(b, i as f32 / 60.0);
        !inside(p, HOUSE) && !inside(across(p), HOUSE)
    })
}

struct Flying {
    weapon: Weapon,
    id: u32,
    at: Vec3,
    velocity: Vec3,
    lands_at: Vec3,
}

/// One person with their house, in their own half.
struct Side {
    rival: Rival,
    /// Spots of the house, and what is left of each.
    spots: Vec<(Vec3, f32)>,
    broken: f32,
    holes: Vec<Job>,
    mending: f32,
    planks: u32,
    coins: f32,
    held: f32,
    fired: bool,
    acted: bool,
    grips: bool,
    /// Seconds until the catapult can fire again.
    loading: f32,
    winding: Option<(f32, Intent, f32)>,
    /// Hits the catapult can still take.
    machine: u32,
    plane: Option<(f32, Vec3, u32)>,
    log: Log,
}

#[derive(Clone, Debug, Default)]
struct Log {
    rocks: u32,
    stones: u32,
    planes: u32,
    repairs: u32,
    knocks: u32,
    hits: u32,
    seconds: f32,
    idle: f32,
    /// Longest time that they just stood there after the quiet start.
    longest_idle: f32,
}

impl Side {
    fn new(who: Character, seed: u64) -> Self {
        let mut spots = Vec::new();
        for x in [-4.0, -2.0, 0.0, 2.0, 4.0] {
            for (y, z) in [
                (1.0, -8.0),
                (2.8, -8.0),
                (4.8, -8.0),
                (6.0, -10.0),
                (6.0, -12.0),
                (6.0, -14.0),
            ] {
                spots.push((Vec3::new(x, y, z), 1.0 / 30.0));
            }
        }
        let yard = Yard {
            ground: (Vec3::new(-12.0, 0.0, -20.0), Vec3::new(12.0, 0.0, -0.5)),
            walls: vec![HOUSE],
            start: Vec3::new(0.0, 0.0, -4.0),
        };
        Self {
            rival: Rival::new(who, yard, seed),
            spots,
            broken: 0.0,
            holes: Vec::new(),
            mending: 0.0,
            planks: 3,
            coins: 0.0,
            held: 0.0,
            fired: false,
            acted: false,
            grips: false,
            loading: 0.0,
            winding: None,
            machine: 2,
            plane: None,
            log: Log::default(),
        }
    }

    /// Breaks the house around `at`, and returns how much of it.
    fn damage(&mut self, at: Vec3, mut share: f32, id: u32) -> f32 {
        let before = self.broken;
        self.spots
            .sort_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)));
        if share > ROCK {
            let spot = Vec3::new(self.spots[0].0.x, 1.0, HOUSE.1.z);
            self.holes.push(Job {
                id,
                kind: JobKind::Hole,
                at: spot,
                stand: spot.on_ground() + Vec3::new(0.0, 0.0, 0.8),
            });
        }
        for (_, left) in &mut self.spots {
            let part = share.min(*left);
            *left -= part;
            share -= part;
            self.broken += part;
        }
        self.spots.retain(|s| s.1 > 1e-6);
        self.broken - before
    }

    /// What this person does in one step, given what comes at them.
    fn act(&mut self, foe: &Foe, foe_damage: f32, targets: &[Vec3], threats: &[Threat]) -> Intent {
        let mut jobs = self.holes.clone();
        if self.machine == 0 {
            jobs.push(Job {
                id: 0,
                kind: JobKind::BrokenCatapult,
                at: CATAPULT,
                stand: CATAPULT + Vec3::new(0.0, 0.0, -1.0),
            });
        }
        let scene = Scene {
            foe: *foe,
            damage: self.broken,
            foe_damage,
            targets,
            threats,
            jobs: &jobs,
            catapult: (self.machine > 0).then_some(CATAPULT + Vec3::new(0.0, 0.0, -1.0)),
            catapult_ready: self.loading <= 0.0 && self.winding.is_none(),
            holds_catapult: self.grips,
            can_call: self.coins >= PLANE_PRICE && self.plane.is_none(),
            plane_coming: self.plane.is_some(),
            planks: self.planks,
            plank_pile: PILE,
            line_of_sight: &free_view,
        };
        let intent = self.rival.step(&scene);
        let view = self.rival.view();
        assert!(
            view.at.is_finite() && !inside(view.at + Vec3::new(0.0, 0.1, 0.0), HOUSE),
            "stands in a wall at {:?}",
            view.at
        );
        self.log.seconds += STEP;
        if view.doing == Doing::Standing && self.log.seconds > 10.0 {
            self.log.idle += STEP;
            self.log.longest_idle = self.log.longest_idle.max(self.log.idle);
        } else {
            self.log.idle = 0.0;
        }
        self.use_key(intent, view.at, &jobs);
        intent
    }

    fn use_key(&mut self, intent: Intent, at: Vec3, jobs: &[Job]) {
        let near = |p: Vec3| p.ground_distance(at) < 1.6;
        let job = jobs.iter().find(|j| near(j.stand));
        if intent.act && !self.acted {
            if self.machine > 0 && (self.grips || near(CATAPULT)) {
                self.grips = !self.grips;
            } else if near(PILE) {
                self.planks = 3;
            }
        }
        self.acted = intent.act;
        if self.machine == 0 {
            self.grips = false;
        }
        match job {
            Some(job) if intent.act => {
                self.mending += STEP;
                if self.mending < 2.0 {
                    return;
                }
                if job.kind == JobKind::BrokenCatapult {
                    self.machine = 2;
                } else {
                    self.planks -= 1;
                    self.holes.retain(|h| h.id != job.id);
                    self.log.repairs += 1;
                }
                self.mending = 0.0;
            }
            _ => self.mending = 0.0,
        }
    }

    /// Shoots by the rules that `mole_tools` will have.
    fn fire(&mut self, intent: Intent, next_id: &mut u32) -> Option<Flying> {
        let eyes = self.rival.view().at + Vec3::new(0.0, 1.6, 0.0);
        self.loading -= STEP;
        let let_go = self.fired && !intent.fire;
        let mut shot = None;
        if intent.fire && intent.tool == Tool::Phone {
            if !self.fired && self.coins >= PLANE_PRICE && self.plane.is_none() {
                self.coins -= PLANE_PRICE;
                // The mark is where they look, at the height of the roof.
                let (sin, cos) = intent.yaw.sin_cos();
                let far = (6.0 - eyes.y) / intent.pitch.tan().max(0.05);
                *next_id += 1;
                let mark = eyes.on_ground() + Vec3::new(sin, 0.0, -cos) * far.min(40.0);
                self.plane = Some((PLANE_FLIGHT, mark, *next_id));
                self.log.planes += 1;
            }
        } else if let_go && self.grips {
            if self.loading <= 0.0 && self.winding.is_none() {
                self.winding = Some((CATAPULT_WARNING, intent, self.held));
                self.log.stones += 1;
            }
        } else if let_go && intent.tool == Tool::Rocks {
            shot = Some((Weapon::Rocks, eyes, intent.yaw, intent.pitch, self.held));
            self.log.rocks += 1;
        }
        self.held = if intent.fire { self.held + STEP } else { 0.0 };
        self.fired = intent.fire;
        if let Some((left, aim, held)) = &mut self.winding {
            *left -= STEP;
            if *left <= 0.0 {
                let from = CATAPULT + Vec3::new(0.0, 1.6, -1.0);
                shot = Some((Weapon::Catapult, from, aim.yaw, CATAPULT_ANGLE, *held));
                self.winding = None;
                self.loading = RELOAD;
            }
        }
        let (weapon, at, yaw, pitch, held) = shot?;
        let v = speed(weapon, held);
        let velocity = Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        ) * v;
        let seconds =
            (velocity.y + (velocity.y * velocity.y + 2.0 * GRAVITY * at.y).sqrt()) / GRAVITY;
        *next_id += 1;
        Some(Flying {
            weapon,
            id: *next_id,
            at,
            velocity,
            lands_at: (at + velocity * seconds).on_ground(),
        })
    }
}

struct Outcome {
    seconds: f32,
    /// 0 is the neighbour, 1 is the player.
    winner: Option<usize>,
    logs: [Log; 2],
}

fn fight(neighbour: Character, player: Character, seed: u64, limit: f32) -> Outcome {
    let mut sides = [Side::new(neighbour, seed), Side::new(player, seed + 7919)];
    let mut flying: [Vec<Flying>; 2] = [Vec::new(), Vec::new()];
    let mut next_id = 1;
    for step in 0..(limit / STEP) as u32 {
        for me in 0..2 {
            let other = &sides[1 - me];
            let foe = Foe {
                at: across(other.rival.view().at),
                safe: other.rival.is_safe(),
            };
            let foe_damage = other.broken;
            let targets: Vec<_> = other.spots.iter().map(|s| across(s.0)).collect();
            let mut threats: Vec<_> = flying[1 - me]
                .iter()
                .map(|f| Threat {
                    id: f.id,
                    at: across(f.lands_at),
                    radius: 0.8,
                })
                .collect();
            if let Some((left, at, id)) = other.plane
                && left < PLANE_SHADOW
            {
                threats.push(Threat {
                    id,
                    at: across(at),
                    radius: 2.5,
                });
            }
            let intent = sides[me].act(&foe, foe_damage, &targets, &threats);
            if let Some(shot) = sides[me].fire(intent, &mut next_id) {
                flying[me].push(shot);
            }
        }
        for (me, shots) in flying.iter_mut().enumerate() {
            let [a, b] = &mut sides;
            let (mine, theirs) = if me == 0 { (a, b) } else { (b, a) };
            if let Some((left, at, id)) = &mut mine.plane {
                *left -= STEP;
                if *left <= 0.0 {
                    let (at, id) = (across(*at), *id);
                    mine.plane = None;
                    mine.coins += land(theirs, Weapon::Phone, at, id, &mut mine.log);
                }
            }
            shots.retain_mut(|f| {
                f.velocity.y -= GRAVITY * STEP;
                f.at = f.at + f.velocity * STEP;
                let there = across(f.at);
                if there.y > 0.0 && !inside(there, HOUSE) {
                    return true;
                }
                mine.coins += land(theirs, f.weapon, there, f.id, &mut mine.log);
                false
            });
        }
        // Both in the same fall means that the player wins.
        if let Some(loser) = (0..2).find(|&i| sides[i].broken >= WIN) {
            let [a, b] = sides;
            return Outcome {
                seconds: step as f32 * STEP,
                winner: Some(1 - loser),
                logs: [a.log, b.log],
            };
        }
    }
    let [a, b] = sides;
    Outcome {
        seconds: limit,
        winner: None,
        logs: [a.log, b.log],
    }
}

/// Something lands in this half. Returns the coins that it earns.
fn land(side: &mut Side, weapon: Weapon, at: Vec3, id: u32, log: &mut Log) -> f32 {
    let (share, radius) = match weapon {
        Weapon::Rocks => (ROCK, 0.8),
        Weapon::Catapult => (STONE, 1.0),
        Weapon::Phone => (PIANO, 2.5),
    };
    let on_roof =
        weapon == Weapon::Phone && inside(at.on_ground() + Vec3::new(0.0, 1.0, 0.0), HOUSE);
    if at.y > 0.05 || on_roof {
        log.hits += 1;
        return side.damage(at, share, id) * COINS_FOR_A_HOUSE;
    }
    if weapon != Weapon::Phone && at.ground_distance(CATAPULT) < radius + 0.5 {
        side.machine = side
            .machine
            .saturating_sub(if weapon == Weapon::Rocks { 1 } else { 2 });
    }
    if at.ground_distance(side.rival.view().at) < radius && side.rival.knock_over() {
        side.log.knocks += 1;
    }
    0.0
}

/// A person who has understood the game.
fn average() -> Character {
    Character {
        walk: 3.0,
        run: 4.2,
        rest: (1.2, 0.9),
        spread: 1.8,
        learning: 0.6,
        alertness: 0.8,
        reaction: 0.4,
        admires_machine: 0.0,
        ..Character::pensioner()
    }
}

/// A person in their first fight: slow, aims badly, rarely looks up.
fn beginner() -> Character {
    Character {
        walk: 2.5,
        rest: (2.8, 2.4),
        spread: 2.8,
        learning: 0.75,
        alertness: 0.4,
        reaction: 0.8,
        ..average()
    }
}

/// Fights many times and returns the share the player wins and the usual length in seconds.
fn many(player: &Character, games: u64) -> (f32, f32) {
    let mut won = 0;
    let mut lengths = Vec::new();
    let mut sum = [Log::default(), Log::default()];
    for seed in 0..games {
        let end = fight(Character::pensioner(), player.clone(), seed, 1200.0);
        won += u32::from(end.winner == Some(1));
        lengths.push(end.seconds);
        for (sum, log) in sum.iter_mut().zip(end.logs) {
            sum.rocks += log.rocks;
            sum.stones += log.stones;
            sum.planes += log.planes;
            sum.repairs += log.repairs;
            sum.knocks += log.knocks;
            sum.hits += log.hits;
            sum.longest_idle = sum.longest_idle.max(log.longest_idle);
        }
    }
    lengths.sort_by(f32::total_cmp);
    let share = won as f32 / games as f32;
    let (short, middle, long) = (
        lengths[lengths.len() / 10],
        lengths[lengths.len() / 2],
        lengths[lengths.len() * 9 / 10],
    );
    println!("player wins {share:.2}, seconds {short:.0} / {middle:.0} / {long:.0}");
    for (name, log) in ["neighbour", "player"].into_iter().zip(sum) {
        let per = |n: u32| n as f32 / games as f32;
        println!(
            "  {name:9} rocks {:.0} stones {:.1} planes {:.1} hits {:.0} repairs {:.1} knocked over {:.1} longest idle {:.1} s",
            per(log.rocks),
            per(log.stones),
            per(log.planes),
            per(log.hits),
            per(log.repairs),
            per(log.knocks),
            log.longest_idle
        );
    }
    (share, middle)
}

#[test]
fn the_same_seed_gives_the_same_fight() {
    let play = || fight(Character::pensioner(), average(), 42, 600.0);
    let (a, b) = (play(), play());
    assert_eq!(a.seconds, b.seconds);
    assert_eq!(a.winner, b.winner);
    assert_eq!(format!("{:?}", a.logs), format!("{:?}", b.logs));
}

#[test]
fn a_player_who_does_nothing_loses_but_not_at_once() {
    let asleep = Character {
        likes_rocks: 0.0,
        likes_catapult: 0.0,
        likes_phone: 0.0,
        repair_pause: None,
        ..beginner()
    };
    let (won, seconds) = many(&asleep, 50);
    assert!(won < 0.05, "won {won} of the fights asleep");
    assert!(seconds > 120.0, "lost after only {seconds} seconds");
}

#[test]
fn a_player_who_understands_the_game_wins_and_a_beginner_has_a_chance() {
    let (average, _) = many(&average(), 200);
    let (beginner, _) = many(&beginner(), 200);
    assert!(average > 0.75, "won only {average}");
    assert!((0.2..0.7).contains(&beginner), "a beginner won {beginner}");
}

#[test]
fn the_neighbour_never_stands_around_for_long() {
    for seed in 0..50 {
        let end = fight(Character::pensioner(), average(), seed, 600.0);
        assert!(end.winner.is_some(), "seed {seed} never ended");
        let idle = end.logs[0].longest_idle;
        assert!(idle < 4.0, "stood for {idle} s in fight {seed}");
    }
}
