//! The key that takes the mole to the nearest open hole, to watch the house fall.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use mole_sim::{Intent, STEP, Sim, Vector};

/// The search looks at points this far apart. Tunnels are at least 1.8 m wide.
const GRID: f32 = 0.5;
/// Height of the points on the lawn.
const LAWN: f32 = 0.4;
/// More points than the longest tunnels have.
const MOST_POINTS: usize = 20_000;
/// A point counts as reached from here.
const REACHED: f32 = 0.45;
/// Without any progress for this long, look for another way or dig.
const STUCK: f32 = 0.7;
/// Seconds to look at the house after the climb.
const ADMIRE: f32 = 0.9;
/// How fast the view turns to where the mole goes, and the most it turns, in radians each second.
const TURN: f32 = 5.0;
const FASTEST_TURN: f32 = 4.5;
/// Looking up more would be uncomfortable.
const STEEPEST: f32 = 0.6;

/// Runs along open tunnels, climbs out and turns to the house.
#[derive(Debug)]
pub struct Escape {
    /// Points still to pass, the next one last. Empty when there is no way but to dig.
    way: Vec<Vector>,
    /// What the player held when it began. Anything new takes the controls back.
    held: Held,
    /// Whether the mole turns the view. It stops as soon as the player does.
    turns_view: bool,
    /// Half the size of the house along x and z.
    house: [f32; 2],
    closest: f32,
    stuck: f32,
    admired: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Held([bool; 6]);

impl Held {
    fn of(intent: &Intent) -> Self {
        Self([
            intent.forward > 0.0,
            intent.forward < 0.0,
            intent.right > 0.0,
            intent.right < 0.0,
            intent.dig,
            intent.up,
        ])
    }
}

/// What the escape wants in one step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lead {
    /// Replaces what the player wants.
    pub intent: Intent,
    /// How far to turn the view, in radians right and up.
    pub turn: [f32; 2],
}

impl Escape {
    /// Starts running. `house` is half its size along x and z. None if the mole is out already.
    #[must_use]
    pub fn new(sim: &Sim, player: &Intent, house: [f32; 2]) -> Option<Self> {
        if sim.mole().position.y > 0.0 {
            return None;
        }
        Some(Self {
            way: way_out(sim),
            held: Held::of(player),
            turns_view: true,
            house,
            closest: f32::INFINITY,
            stuck: 0.0,
            admired: 0.0,
        })
    }

    /// The next step. None when it is over, or when the player takes the controls back.
    pub fn step(&mut self, sim: &Sim, player: &Intent, player_turned: bool) -> Option<Lead> {
        let now = Held::of(player);
        if now.0.iter().zip(self.held.0).any(|(now, old)| *now && !old) {
            return None;
        }
        self.held = now;
        self.turns_view &= !player_turned;

        let mole = sim.mole();
        let at = mole.position;
        // The first lawn is good enough, even a little beside the end of the way.
        if self.admired > 0.0 || (at.y > 0.1 && mole.grounded && is_lawn(sim, at)) {
            return self.admire(sim, player);
        }
        while self.way.len() > 1 && self.way.last().is_some_and(|p| p.distance(at) < REACHED) {
            self.way.pop();
            self.closest = f32::INFINITY;
        }

        let intent = match self.way.last().copied() {
            Some(next) => {
                let gap = next.distance(at);
                if gap < self.closest - 0.05 {
                    (self.closest, self.stuck) = (gap, 0.0);
                } else {
                    self.stuck += STEP;
                }
                if self.stuck > STUCK {
                    (self.closest, self.stuck) = (f32::INFINITY, 0.0);
                    // Rubble may lie in the way, which the new search goes round.
                    let again = way_out(sim);
                    self.way = if again == self.way { Vec::new() } else { again };
                }
                towards(next - at, false)
            }
            None => self.dig_out(at),
        };
        let (yaw, pitch) = (intent.yaw, intent.pitch.clamp(-STEEPEST, STEEPEST));
        Some(Lead {
            intent,
            turn: self.turn(player, yaw, pitch),
        })
    }

    /// No tunnel leads out, so dig: away from under the house, then up.
    fn dig_out(&self, at: Vector) -> Intent {
        let [x, z] = [at.x, at.z];
        let gaps = [self.house[0] - x.abs(), self.house[1] - z.abs()];
        let way = if gaps[0] < gaps[1] {
            Vector::new(x.signum(), 0.0, 0.0)
        } else {
            Vector::new(0.0, 0.0, z.signum())
        };
        let under = gaps[0] > -0.5 && gaps[1] > -0.5;
        let up = if under { 0.0 } else { 1.0 };
        towards(way + Vector::Y * up, true)
    }

    fn admire(&mut self, sim: &Sim, player: &Intent) -> Option<Lead> {
        self.admired += STEP;
        if self.admired > ADMIRE {
            return None;
        }
        let to_house = Vector::Y - sim.mole().eye();
        let look = towards(to_house, false);
        Some(Lead {
            intent: Intent {
                yaw: player.yaw,
                pitch: player.pitch,
                ..Intent::default()
            },
            turn: self.turn(player, look.yaw, 0.12),
        })
    }

    /// Turns part of the way, without haste.
    fn turn(&self, player: &Intent, yaw: f32, pitch: f32) -> [f32; 2] {
        if !self.turns_view {
            return [0.0; 2];
        }
        let short = (yaw - player.yaw).sin().atan2((yaw - player.yaw).cos());
        [short, pitch - player.pitch]
            .map(|gap| (gap * TURN).clamp(-FASTEST_TURN, FASTEST_TURN) * STEP)
    }
}

/// Runs in a direction.
fn towards(way: Vector, dig: bool) -> Intent {
    Intent {
        forward: 1.0,
        yaw: way.x.atan2(-way.z),
        pitch: way.y.atan2(way.x.hypot(way.z)),
        dig,
        // Over the rim, not only up to it.
        up: !dig && way.y > 0.1,
        run: true,
        ..Intent::default()
    }
}

type Point = [i32; 3];

/// Points from the lawn beside the nearest open hole back to the mole. Empty without a way.
fn way_out(sim: &Sim) -> Vec<Vector> {
    let place = |p: Point| {
        Vector::new(
            p[0] as f32 * GRID,
            LAWN + p[1] as f32 * GRID,
            p[2] as f32 * GRID,
        )
    };
    let at = sim.mole().position;
    let near = [
        (at.x / GRID).round() as i32,
        ((at.y - LAWN) / GRID).round() as i32,
        (at.z / GRID).round() as i32,
    ];
    let (low, high) = sim.soil().bounds();
    let inside = |p: Vector| p.x > low.x && p.x < high.x && p.z > low.z && p.z < high.z;

    let mut from: HashMap<Point, (u32, Option<Point>)> = HashMap::new();
    let mut open = BinaryHeap::new();
    for step in steps().chain([[0; 3]]) {
        let point = [0, 1, 2].map(|i| near[i] + step[i]);
        if point[1] <= 0 && fits(sim, place(point)) && sim.line_of_sight(at, place(point)) {
            let cost = cost(sim, at, place(point));
            from.insert(point, (cost, None));
            open.push((Reverse(cost), point));
        }
    }
    while let Some((Reverse(so_far), point)) = open.pop() {
        if from[&point].0 < so_far {
            continue;
        }
        let here = place(point);
        if point[1] == 0 && is_open_lawn(sim, here) {
            let mut way = vec![here];
            let mut last = point;
            while let Some(before) = from[&last].1 {
                way.push(place(before));
                last = before;
            }
            return way;
        }
        if from.len() > MOST_POINTS {
            break;
        }
        for step in steps() {
            let next = [0, 1, 2].map(|i| point[i] + step[i]);
            let there = place(next);
            if next[1] > 0 || !inside(there) || !fits(sim, there) {
                continue;
            }
            let cost = so_far + cost(sim, here, there);
            if from.get(&next).is_some_and(|(old, _)| *old <= cost)
                || !sim.line_of_sight(here, there)
            {
                continue;
            }
            from.insert(next, (cost, Some(point)));
            open.push((Reverse(cost), next));
        }
    }
    Vec::new()
}

/// All neighbours of a point.
fn steps() -> impl Iterator<Item = Point> {
    (-1..=1)
        .flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| [x, y, z])))
        .filter(|step| *step != [0; 3])
}

/// Whether there is air for the mole. Its walls push it to the middle if they are a bit closer.
fn fits(sim: &Sim, p: Vector) -> bool {
    sim.soil().sample(p) < -0.4
}

/// Millimetres, and more close to walls.
fn cost(sim: &Sim, a: Vector, b: Vector) -> u32 {
    let wall = 1.0 + sim.soil().sample(b).clamp(-1.0, 0.0);
    (a.distance(b) * (1.0 + 2.0 * wall) * 1000.0) as u32
}

/// Whether the lawn is whole here and a step to every side, so that the mole can't slide back in.
fn is_lawn(sim: &Sim, p: Vector) -> bool {
    const STEP_ASIDE: f32 = 0.45;
    let around = [Vector::ZERO, Vector::X, -Vector::X, Vector::Z, -Vector::Z];
    around.into_iter().all(|way| {
        let p = p + way * STEP_ASIDE;
        sim.soil().sample(Vector::new(p.x, -0.15, p.z)) > 0.0
    })
}

/// Lawn beside a hole, with nothing above it.
fn is_open_lawn(sim: &Sim, p: Vector) -> bool {
    is_lawn(sim, p) && sim.line_of_sight(p, p + Vector::Y * 6.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mole_without_a_way_out_digs_one() {
        let campaign = mole_levels::campaign().expect("levels load");
        let mut sim = Sim::new(&campaign.houses[0], &campaign.rules);
        for (yaw, pitch, steps) in [(0.8, -0.9, 80), (0.8, 0.0, 130)] {
            for _ in 0..steps {
                sim.step(&Intent {
                    forward: 1.0,
                    dig: true,
                    yaw,
                    pitch,
                    ..Intent::default()
                });
            }
        }
        let start = sim.mole().position;
        assert!(
            start.y < -1.0 && start.x.abs() < 2.6 && start.z.abs() < 6.0,
            "{start}"
        );
        let player = Intent::default();
        let mut run = Escape::new(&sim, &player, [2.6, 2.1]).expect("the mole is below");
        run.way.clear();
        let mut out = false;
        for _ in 0..600 {
            let Some(lead) = run.step(&sim, &player, true) else {
                out = true;
                break;
            };
            sim.step(&lead.intent);
        }
        let at = sim.mole().position;
        assert!(out && at.y > 0.2, "{at}");
        assert!(at.x.abs() > 2.6 || at.z.abs() > 2.1, "{at}");
    }
}
