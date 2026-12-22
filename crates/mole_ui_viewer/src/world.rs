//! The stand-in world: a flat plot, a house on a few posts and one guard.
//!
//! None of these rules are the game's. They only feed the interface something
//! believable to show.

use mole_gear::geometry::{Position, distance};
use mole_gear::kit::Surroundings;
use mole_gear::map::{Plot, WeakPoint};
use mole_gear::sonar::{EchoKind, SonarTarget};
use mole_gear::vibration::{Footstep, GuardKind};
use mole_gear::{DigRate, GearBalance, GearEvent, Kit, NoiseKind, equipment::Loadout};
use mole_ui::Hint;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Share of the house that has to come down.
pub const TARGET: f32 = 0.7;
/// Half the width and depth of the plot.
pub const HALF_PLOT: [f32; 2] = [13.0, 11.0];
/// Side of one square of soil.
pub const CELL_M: f32 = 0.25;
pub const COLUMNS: usize = (HALF_PLOT[0] * 2.0 / CELL_M) as usize;
pub const ROWS: usize = (HALF_PLOT[1] * 2.0 / CELL_M) as usize;

const DIG_SPEED_M_S: f32 = 1.15;
const CRAWL_SPEED_M_S: f32 = 2.9;
const DIG_RADIUS_M: f32 = 0.6;
/// A post gives way when this much of the soil around it is gone.
const POST_RADIUS_M: f32 = 1.1;
const POST_LIMIT: f32 = 0.6;
const DEPTHS_M: std::ops::RangeInclusive<f32> = -4.0..=-0.6;
/// How deep the guard can reach.
const REACH_M: f32 = 2.6;

pub struct House {
    pub id: &'static str,
    pub name: &'static str,
    pub remark: &'static str,
    pub size: u8,
    pub reward: u32,
    pub half: [f32; 2],
    posts: [usize; 2],
    guard: GuardKind,
}

pub static HOUSES: [House; 2] = [
    House {
        id: "preview_shed",
        name: "Garden shed",
        remark: "The owner is a heavy walker",
        size: 1,
        reward: 400,
        half: [2.6, 2.1],
        posts: [2, 2],
        guard: GuardKind::Homeowner,
    },
    House {
        id: "preview_cottage",
        name: "Crooked cottage",
        remark: "There is a dog",
        size: 3,
        reward: 900,
        half: [4.6, 3.4],
        posts: [4, 3],
        guard: GuardKind::Dog,
    },
];

pub struct Post {
    pub position: Position,
    /// 0 untouched, 1 fallen.
    pub strain: f32,
}

pub struct Guard {
    pub position: Position,
    /// How far along its round it is, 0 to 1.
    round: f32,
    next_step_s: f32,
}

/// What the player is holding down.
pub struct Input {
    pub forward: f32,
    pub right: f32,
    pub climb: bool,
    pub dig: bool,
}

pub struct World {
    pub house: &'static House,
    pub kit: Kit,
    pub outline: [[f32; 2]; 4],
    pub mole: Position,
    pub heading: f32,
    pub posts: Vec<Post>,
    pub guard: Guard,
    pub hits_left: u8,
    pub alertness: f32,
    pitch: f32,
    dug: Vec<bool>,
    /// Whether nothing of it has been drawn yet.
    pub is_new: bool,
    /// Holes made since the last drawing.
    pub fresh_holes: Vec<([f32; 2], f32)>,
    targets: Vec<SonarTarget>,
    next_noise_s: f32,
    too_hard: Option<Hint>,
}

impl World {
    pub fn new(house: &'static House, balance: &GearBalance, loadout: &Loadout) -> Self {
        let [w, d] = house.half;
        let plot = Plot {
            min: HALF_PLOT.map(|half| -half),
            max: HALF_PLOT,
        };
        let spread = |index: usize, count: usize, half: f32| {
            (index as f32 / (count - 1) as f32 * 2.0 - 1.0) * (half - 0.5)
        };
        let [across, along] = house.posts;
        let posts: Vec<Post> = (0..across * along)
            .map(|i| Post {
                position: [
                    spread(i % across, across, w),
                    -1.0,
                    spread(i / across, along, d),
                ],
                strain: 0.0,
            })
            .collect();
        let mut world = Self {
            house,
            kit: Kit::new(balance, loadout, plot),
            // Nothing here is quite straight.
            outline: [[-w, -d - 0.2], [w + 0.2, -d], [w, d + 0.1], [-w - 0.2, d]],
            mole: [-w - 3.5, -1.5, d + 3.0],
            heading: 0.9,
            targets: targets(&posts),
            posts,
            guard: Guard {
                position: [0.0; 3],
                round: 0.0,
                next_step_s: 0.0,
            },
            hits_left: 3,
            alertness: 0.0,
            pitch: 0.0,
            dug: vec![false; COLUMNS * ROWS],
            is_new: true,
            fresh_holes: Vec::new(),
            next_noise_s: 0.0,
            too_hard: None,
        };
        world.guard.position = world.on_round(0.0);
        world.dig(world.mole, 1.0);
        world
    }

    pub fn turn(&mut self, right: f32, up: f32) {
        self.heading = (self.heading + right) % TAU;
        self.pitch = (self.pitch + up).clamp(-1.2, 1.2);
    }

    pub fn collapsed(&self) -> f32 {
        let fallen = self.posts.iter().filter(|post| post.strain >= 1.0).count();
        fallen as f32 / self.posts.len() as f32
    }

    /// The most strained post still standing.
    pub fn strain(&self) -> f32 {
        let standing = self.posts.iter().filter(|post| post.strain < 1.0);
        standing.map(|post| post.strain).fold(0.0, f32::max)
    }

    pub fn hint(&self) -> Option<Hint> {
        self.too_hard
    }

    /// Stone lies in two bands, so better claws have something to do.
    pub fn hardness([x, z]: [f32; 2]) -> u8 {
        let wave = (x * 0.7).sin() * 0.8;
        if (z + 6.8 + wave).abs() < 1.0 {
            3
        } else if (x - 7.5 + wave).abs() < 1.2 {
            2
        } else {
            1
        }
    }

    pub fn step(&mut self, dt: f32, input: &Input) {
        self.move_mole(dt, input);
        self.move_guard(dt);
        for post in &mut self.posts {
            if post.strain < 1.0 {
                let missing = missing_soil(&self.dug, post.position);
                post.strain = post.strain.max(missing / POST_LIMIT).min(1.0);
            }
        }

        let weak_points: Vec<WeakPoint> = self
            .posts
            .iter()
            .enumerate()
            .filter(|(_, post)| post.strain < 1.0)
            .map(|(id, post)| WeakPoint {
                id: id as u32,
                position: post.position,
                strain: post.strain,
            })
            .collect();
        if let Some(last) = self.targets.last_mut() {
            last.position = self.guard.position;
        }
        self.kit.update(
            dt,
            Surroundings {
                mole: self.mole,
                sonar_targets: &self.targets,
                weak_points: &weak_points,
            },
        );
        let events: Vec<GearEvent> = self.kit.drain_events().collect();
        for event in events {
            match event {
                GearEvent::Noise(noise) => {
                    let near = 1.0 - distance(noise.position, self.guard.position) / noise.radius_m;
                    self.alertness = (self.alertness + 0.3 * near.max(0.0)).min(1.0);
                }
                GearEvent::Blast(blast) => {
                    self.dig(blast.position, blast.radius_m);
                    for post in &mut self.posts {
                        if distance(post.position, blast.position) < blast.radius_m + 0.5 {
                            post.strain = 1.0;
                        }
                    }
                }
            }
        }
    }

    fn move_mole(&mut self, dt: f32, input: &Input) {
        let (sin, cos) = self.heading.sin_cos();
        let ahead = |far: f32| [self.mole[0] + sin * far, self.mole[2] - cos * far];
        let rate = self.kit.dig_rate(Self::hardness(ahead(0.7)));
        self.too_hard = match rate {
            DigRate::TooHard { needed_level } if input.dig => {
                Some(Hint::SoilTooHard { needed_level })
            }
            _ => None,
        };
        let digging = match rate {
            DigRate::Speed(speed) if input.dig => Some(speed),
            _ => None,
        };
        if digging.is_some() {
            let [x, z] = ahead(0.35);
            self.dig([x, self.mole[1], z], DIG_RADIUS_M);
        }

        let speed = digging.map_or(CRAWL_SPEED_M_S, |speed| speed * DIG_SPEED_M_S);
        let step = [
            sin * input.forward + cos * input.right,
            -cos * input.forward + sin * input.right,
        ];
        let length = step[0].hypot(step[1]);
        if length > 0.0 {
            for (axis, part) in [(0, step[0]), (2, step[1])] {
                let mut next = self.mole;
                next[axis] += part / length * speed * dt;
                if self.is_dug([next[0], next[2]]) {
                    self.mole = next;
                }
            }
        }
        let climb = self.pitch.sin() * input.forward + f32::from(input.climb);
        self.mole[1] =
            (self.mole[1] + climb * speed * dt).clamp(*DEPTHS_M.start(), *DEPTHS_M.end());

        self.next_noise_s -= dt;
        if self.next_noise_s <= 0.0 {
            self.next_noise_s = 0.4;
            if digging.is_some() {
                self.kit.make_noise(NoiseKind::Dig, self.mole, 7.0);
            } else if length > 0.0 {
                self.kit.make_noise(NoiseKind::Footstep, self.mole, 3.0);
            }
        }
    }

    /// Walks its round, or runs to the mole once it has heard enough.
    fn move_guard(&mut self, dt: f32) {
        self.alertness = (self.alertness - 0.045 * dt).max(0.0);
        let hunting = self.alertness > 0.85;
        self.guard.round = (self.guard.round + dt / 26.0) % 1.0;
        let goal = if hunting {
            [self.mole[0], 0.0, self.mole[2]]
        } else {
            self.on_round(self.guard.round)
        };
        let speed = if hunting { 3.2 } else { 2.4 };
        let away = distance(self.guard.position, goal);
        if away > 0.05 {
            let part = (speed * dt / away).min(1.0);
            for axis in [0, 2] {
                self.guard.position[axis] += (goal[axis] - self.guard.position[axis]) * part;
            }
            self.guard.next_step_s -= dt;
            if self.guard.next_step_s <= 0.0 {
                self.guard.next_step_s = if hunting { 0.28 } else { 0.5 };
                let step = Footstep {
                    position: self.guard.position,
                    strength: if hunting { 1.0 } else { 0.7 },
                    guard: self.house.guard,
                };
                self.kit.feel_footstep(self.mole, step);
            }
        }
        if hunting && away < 0.6 && self.mole[1] > -REACH_M {
            self.hits_left = self.hits_left.saturating_sub(1);
            // It wanders off, pleased with itself.
            self.alertness = 0.2;
        }
    }

    fn on_round(&self, part: f32) -> Position {
        let (sin, cos) = (part * TAU + FRAC_PI_2).sin_cos();
        let [w, d] = self.house.half;
        [cos * (w + 2.0), 0.0, sin * (d + 2.0)]
    }

    fn is_dug(&self, [x, z]: [f32; 2]) -> bool {
        let square = |value: f32, half: f32| ((value + half) / CELL_M).floor();
        let (column, row) = (square(x, HALF_PLOT[0]), square(z, HALF_PLOT[1]));
        (0.0..COLUMNS as f32).contains(&column)
            && (0.0..ROWS as f32).contains(&row)
            && self.dug[row as usize * COLUMNS + column as usize]
    }

    fn dig(&mut self, center: Position, radius: f32) {
        let mut changed = false;
        for (index, dug) in self.dug.iter_mut().enumerate() {
            let [x, z] = middle(index);
            if !*dug && (x - center[0]).hypot(z - center[2]) < radius {
                *dug = true;
                changed = true;
            }
        }
        if changed {
            self.kit.dug(center, radius);
            self.fresh_holes.push(([center[0], center[2]], radius));
        }
    }
}

fn middle(index: usize) -> [f32; 2] {
    [
        ((index % COLUMNS) as f32 + 0.5) * CELL_M - HALF_PLOT[0],
        ((index / COLUMNS) as f32 + 0.5) * CELL_M - HALF_PLOT[1],
    ]
}

/// Share of the soil around a post that is gone.
fn missing_soil(dug: &[bool], post: Position) -> f32 {
    let (mut gone, mut all) = (0.0, 0.0);
    for (index, dug) in dug.iter().enumerate() {
        let [x, z] = middle(index);
        if (x - post[0]).hypot(z - post[2]) < POST_RADIUS_M {
            all += 1.0;
            gone += f32::from(*dug);
        }
    }
    gone / f32::max(all, 1.0)
}

/// A pipe, a cable, the posts and, last, the guard.
fn targets(posts: &[Post]) -> Vec<SonarTarget> {
    let line = |kind, z: f32, slope: f32| {
        (0..24_u8).map(move |i| {
            let x = f32::from(i) - 11.5;
            SonarTarget {
                id: i.into(),
                kind,
                position: [x, -1.2, z + slope * x],
            }
        })
    };
    let foundations = posts.iter().zip(0..).map(|(post, id)| SonarTarget {
        id,
        kind: EchoKind::Foundation,
        position: post.position,
    });
    let guard = SonarTarget {
        id: 0,
        kind: EchoKind::Guard,
        position: [0.0; 3],
    };
    line(EchoKind::Pipe, 5.6, 0.08)
        .chain(line(EchoKind::Cable, -5.0, -0.12))
        .chain(foundations)
        .chain([guard])
        .collect()
}
