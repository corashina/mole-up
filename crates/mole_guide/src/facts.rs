//! What has happened in this house so far, as far as the hints care.

use mole_guards::{Action, GuardEvent, Happening, Mood, Squad};
use mole_sim::{CELL, Event, STEP, Sim, UtilityKind, Vector};

use crate::Lesson;
use crate::rules::TOO_DEEP;

/// Steps between two looks at the footings. Digging one free takes much longer.
const LOOK_STEPS: u32 = 10;
/// Where to dig, below the bottom of a footing. A tunnel here takes away the soil under it.
const BELOW: f32 = 0.7;
/// A part of the house that moved further than this carries nothing any more.
const MOVED: f32 = 0.3;
/// How far to the side a part may be and still stand on a footing.
const CARRIES: f32 = 1.2;
/// A new footing must be this much nearer than the one the arrow points at, or it would jump.
const NEARER: f32 = 0.8;
/// So close to a footing the depth begins to matter, in metres.
const NEAR: f32 = 5.0;
/// A fall of this share of the house is worth looking at.
const LARGE_FALL: f32 = 0.08;
/// A pipe or cable this close to a mole in the ground is worth a word, in metres.
const PIPE_NEAR: f32 = 3.0;
/// Strain from which a large part of the house falls within seconds.
const LETS_GO: f32 = 0.6;

/// A place where the house rests on soil.
struct Foot {
    at: Vector,
    /// Parts of the house that stand on it.
    carries: Vec<usize>,
    /// It is still in use: there is soil below and house above.
    holds: bool,
}

/// Seconds since something happened, or a very long time.
#[derive(Clone, Copy, Debug)]
pub struct Since(f32);

impl Since {
    const NEVER: Self = Self(f32::INFINITY);
    const NOW: Self = Self(0.0);

    pub fn within(self, seconds: f32) -> bool {
        self.0 < seconds
    }
}

pub struct Facts {
    win_share: f32,
    feet: Vec<Foot>,
    /// The footing the arrow points at.
    next: Option<usize>,
    steps: u32,
    last_yaw: Option<f32>,

    /// Radians the view has turned, metres walked.
    pub turned: f32,
    pub walked: f32,
    pub mole: Vector,
    pub burrowed: bool,
    /// The mole has been right below a footing.
    pub arrived: bool,
    /// Footings dug free since the start.
    pub freed: usize,
    pub damage: f32,
    /// Enough has come down to win. The displays take over from there.
    pub won: bool,
    pub strain: f32,
    pub moving: bool,
    /// Seconds without any progress in bringing the house down, and how many of them the mole spent
    /// in the ground. On the lawn it can see the house, so it is not lost there.
    pub idle: f32,
    pub astray: f32,
    /// Seconds that the mole has been near the next footing but far too deep.
    pub deep: f32,

    /// The guards that are or were in the garden.
    pub met: Vec<Lesson>,
    pub mood: Mood,
    pub hits: u32,
    pub noticed: Since,
    pub threatened: Since,
    pub hit: Since,
    pub fell: Since,
    /// The last moment in which the mole had to get out.
    pub danger: Since,
    /// The nearest point of an unbroken water pipe and power cable, if it is close.
    pub pipe: Option<Vector>,
    pub cable: Option<Vector>,
    pub burst: Since,
    pub cut: Since,
    /// The soils, and when each was dug last.
    pub soils: Vec<(Option<Lesson>, Since)>,
}

impl Facts {
    pub fn new(sim: &Sim, win_share: f32) -> Self {
        let pieces = sim.pieces();
        let feet = pieces.iter().flat_map(|footing| {
            footing.feet.iter().map(|&at| Foot {
                at,
                carries: pieces
                    .iter()
                    .enumerate()
                    .filter(|(_, piece)| {
                        let to = piece.centre() - at;
                        to.y > 0.0 && to.x.hypot(to.z) < CARRIES && piece.feet.is_empty()
                    })
                    .map(|(i, _)| i)
                    .collect(),
                holds: true,
            })
        });
        Self {
            win_share,
            feet: feet.collect(),
            next: None,
            steps: 0,
            last_yaw: None,
            turned: 0.0,
            walked: 0.0,
            mole: sim.mole().position,
            burrowed: false,
            arrived: false,
            freed: 0,
            damage: 0.0,
            won: false,
            strain: 0.0,
            moving: false,
            idle: 0.0,
            astray: 0.0,
            deep: 0.0,
            met: Vec::new(),
            mood: Mood::Calm,
            hits: 0,
            noticed: Since::NEVER,
            threatened: Since::NEVER,
            hit: Since::NEVER,
            fell: Since::NEVER,
            danger: Since::NEVER,
            pipe: None,
            cable: None,
            burst: Since::NEVER,
            cut: Since::NEVER,
            soils: sim
                .soil()
                .kinds()
                .iter()
                .map(|kind| (Lesson::digging(&kind.name), Since::NEVER))
                .collect(),
        }
    }

    pub fn step(&mut self, sim: &Sim, squad: &Squad, events: &[GuardEvent], yaw: f32) {
        for since in [
            &mut self.noticed,
            &mut self.threatened,
            &mut self.hit,
            &mut self.fell,
            &mut self.danger,
            &mut self.burst,
            &mut self.cut,
        ]
        .into_iter()
        .chain(self.soils.iter_mut().map(|(_, since)| since))
        {
            since.0 += STEP;
        }
        self.follow_mole(sim, yaw);
        self.follow_house(sim);
        self.follow_guards(squad, events);
        if self.steps.is_multiple_of(LOOK_STEPS) {
            self.look_at_footings(sim);
            self.look_at_utilities(sim);
        }
        self.steps = self.steps.wrapping_add(1);
    }

    fn follow_mole(&mut self, sim: &Sim, yaw: f32) {
        let mole = sim.mole();
        // Turning past half a circle jumps by a whole one.
        let turned = (yaw - self.last_yaw.unwrap_or(yaw)).abs();
        self.turned += turned.min(std::f32::consts::TAU - turned);
        self.last_yaw = Some(yaw);
        self.walked += mole.velocity.x.hypot(mole.velocity.z) * STEP;
        self.mole = mole.position;
        self.burrowed = mole.burrowed;
        for event in sim.events() {
            match *event {
                Event::Dug { soil, .. } | Event::TooHard { soil, .. } => {
                    self.soils[soil].1 = Since::NOW;
                }
                Event::UtilityBroke { kind, .. } => match kind {
                    UtilityKind::WaterPipe => self.burst = Since::NOW,
                    UtilityKind::PowerCable => self.cut = Since::NOW,
                },
                _ => {}
            }
        }
    }

    fn follow_house(&mut self, sim: &Sim) {
        let damage = sim.damage_share();
        self.moving = sim.moving_bodies() > 0;
        if damage > self.damage || self.moving {
            self.progress();
        } else {
            self.idle += STEP;
            self.astray += if self.burrowed { STEP } else { 0.0 };
        }
        self.damage = damage;
        self.won = damage >= self.win_share;
        self.strain = sim.strain().worst;
        self.deep = if self.too_deep() > TOO_DEEP && self.mole.y < 0.0 {
            self.deep + STEP
        } else {
            0.0
        };
        let falls = |e: &Event| matches!(*e, Event::Fell { share, .. } if share >= LARGE_FALL);
        if sim.events().iter().any(falls) {
            self.fell = Since::NOW;
        }
        if self.must_get_out() {
            self.danger = Since::NOW;
        }
    }

    fn follow_guards(&mut self, squad: &Squad, events: &[GuardEvent]) {
        let mood = squad.mood();
        if mood > Mood::Calm && self.mood == Mood::Calm {
            self.noticed = Since::NOW;
        }
        self.mood = mood;
        if self.steps == 0 {
            self.met
                .extend(squad.guards().map(|guard| Lesson::meeting(guard.kind)));
        }
        for event in events {
            match event.what {
                Happening::Joined => self.met.push(Lesson::meeting(event.kind)),
                Happening::WindingUp {
                    action: Action::Whack,
                    ..
                } => self.threatened = Since::NOW,
                Happening::MoleHit { .. } => {
                    self.hits += 1;
                    self.hit = Since::NOW;
                }
                _ => {}
            }
        }
    }

    fn look_at_footings(&mut self, sim: &Sim) {
        let mut freed = 0;
        for foot in self.feet.iter_mut().filter(|foot| foot.holds) {
            let soil_below = sim.soil().sample(foot.at - Vector::Y * CELL) > 0.0;
            let house_above = foot.carries.iter().any(|&i| {
                let home = sim.pieces()[i].slab.pose.translation;
                (sim.piece_pose(i).translation - home).length() < MOVED
            });
            foot.holds = soil_below && house_above;
            if !soil_below {
                freed += 1;
            }
            let to = foot.at - self.mole;
            self.arrived |= self.mole.y < 0.0 && to.x.hypot(to.z) < 1.3;
        }
        if freed > 0 {
            self.freed += freed;
            self.progress();
        }
        let distance = |i: usize| (self.feet[i].at - Vector::Y * BELOW - self.mole).length();
        let nearest = (0..self.feet.len())
            .filter(|&i| self.feet[i].holds)
            .min_by(|&a, &b| distance(a).total_cmp(&distance(b)));
        let stays = self.next.filter(|&next| {
            self.feet[next].holds
                && nearest.is_some_and(|nearest| distance(nearest) + NEARER > distance(next))
        });
        self.next = stays.or(nearest);
    }

    fn look_at_utilities(&mut self, sim: &Sim) {
        let near = |kind| {
            let (_, at) = sim.nearest_utility(kind, self.mole)?;
            (self.mole.y < 0.0 && at.distance(self.mole) < PIPE_NEAR).then_some(at)
        };
        self.pipe = near(UtilityKind::WaterPipe);
        self.cable = near(UtilityKind::PowerCable);
    }

    /// Where to dig next.
    pub fn goal(&self) -> Option<Vector> {
        Some(self.feet[self.next?].at - Vector::Y * BELOW)
    }

    /// How far the next footing is above the mole, in metres. 0 far away from it, where the depth
    /// does not matter yet.
    pub fn too_deep(&self) -> f32 {
        let Some(goal) = self.goal() else { return 0.0 };
        let to = goal - self.mole;
        if to.x.hypot(to.z) < NEAR { to.y } else { 0.0 }
    }

    /// A large part comes down now or very soon, and the mole is below the lawn.
    pub fn must_get_out(&self) -> bool {
        self.mole.y < 0.0 && (self.strain >= LETS_GO || self.fell.within(3.0))
    }

    fn progress(&mut self) {
        self.idle = 0.0;
        self.astray = 0.0;
    }

    pub fn digs(&self, lesson: Lesson) -> bool {
        self.soils
            .iter()
            .any(|(soil, dug)| *soil == Some(lesson) && dug.within(1.0))
    }
}
