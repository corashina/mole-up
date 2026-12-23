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
/// After this many other ways, dig.
const MOST_DETOURS: u8 = 3;
/// A mole in a hurry needs this much room to every side.
const ROOM: f32 = 0.2;
/// The way out keeps this far from the walls, and this deep below them.
const EAVES: f32 = 0.3;
const UNDER_FLOOR: f32 = -0.5;
/// Closer to the house than this, a way counts as longer, because the house may come down on it.
const BESIDE: f32 = 0.9;
/// Seconds to look at the house after the climb.
const ADMIRE: f32 = 1.0;
/// From closer than this the mole backs off first, for at most this long.
const VIEW: f32 = 4.5;
const BACK_OFF: f32 = 0.7;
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
    detours: u8,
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
            way: way_out(sim, house),
            held: Held::of(player),
            turns_view: true,
            house,
            detours: 0,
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
        }

        if let Some(next) = self.way.last()
            && !sim.line_of_sight(at, *next)
        {
            // Rubble has come down in the way.
            self.detours += 1;
            self.way = if self.detours > MOST_DETOURS {
                Vec::new()
            } else {
                way_out(sim, self.house)
            };
        }

        let intent = match self.way.last() {
            Some(next) => {
                // Look a little ahead, so that the view does not follow every small bend.
                let ahead = self.way[self.way.len().saturating_sub(3)];
                Intent {
                    through: Some(*next),
                    ..towards(ahead - at, false)
                }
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
        let up = match (under, at.y > -0.9) {
            // Below the footings and the floor, which claws can't dig.
            (true, true) => -0.8,
            (true, false) => 0.0,
            (false, _) => 1.0,
        };
        // Only up to the lawn, or it would dig a trench through the garden.
        towards(way + Vector::Y * up, at.y < 0.1)
    }

    fn admire(&mut self, sim: &Sim, player: &Intent) -> Option<Lead> {
        self.admired += STEP;
        if self.admired > ADMIRE {
            return None;
        }
        let at = sim.mole().position;
        let look = towards(Vector::Y - sim.mole().eye(), false);
        // Back off from the wall, for a better view. Never into another hole.
        let away = Vector::new(at.x, 0.0, at.z).normalize_or_zero();
        let gap = (at.x.abs() - self.house[0]).max(at.z.abs() - self.house[1]);
        let backs_off = gap < VIEW && self.admired < BACK_OFF && is_lawn(sim, at + away);
        let stand = Intent {
            yaw: player.yaw,
            pitch: player.pitch,
            ..Intent::default()
        };
        Some(Lead {
            intent: if backs_off {
                towards(away, false)
            } else {
                stand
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
        ..Intent::default()
    }
}

type Point = [i32; 3];

/// Points from the lawn beside the nearest open hole back to the mole. Empty without a way.
fn way_out(sim: &Sim, house: [f32; 2]) -> Vec<Vector> {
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
    // Under the house stay below the floor and what falls through it.
    let allowed = |p: Vector| {
        let under = is_under(p, house);
        p.x > low.x
            && p.x < high.x
            && p.z > low.z
            && p.z < high.z
            && p.y < if under { UNDER_FLOOR } else { LAWN + 0.1 }
    };

    // Looking at a point costs much more than remembering it, and each one has 26 neighbours.
    let mut known: HashMap<Point, Option<f32>> = HashMap::new();
    let mut toll = |point: Point| {
        *known
            .entry(point)
            .or_insert_with(|| toll(sim, place(point)))
    };
    let mut from: HashMap<Point, (u32, Option<Point>)> = HashMap::new();
    let mut open = BinaryHeap::new();
    // From anywhere near, because the mole itself may be close to a wall or the floor.
    for step in steps().chain([[0; 3]]) {
        let point = [0, 1, 2].map(|i| near[i] + step[i]);
        if point[1] > 0 {
            continue;
        }
        if let Some(toll) = toll(point)
            && sim.line_of_sight(at, place(point))
        {
            let cost = cost(at, place(point), toll);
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
            if !allowed(there) {
                continue;
            }
            let Some(toll) = toll(next) else {
                continue;
            };
            let cost = so_far + cost(here, there, toll);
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

/// Whether the house is above, or its eaves.
fn is_under(p: Vector, house: [f32; 2]) -> bool {
    p.x.abs() < house[0] + EAVES && p.z.abs() < house[1] + EAVES
}

/// How much longer a metre counts here: more close to walls and to the house. None without room.
fn toll(sim: &Sim, p: Vector) -> Option<f32> {
    let density = sim.soil().sample(p);
    if density >= -0.4 || house_within(sim, p, ROOM) {
        return None;
    }
    let wall = 1.0 + density.max(-1.0);
    let danger = if house_within(sim, p, BESIDE) {
        1.5
    } else {
        0.0
    };
    Some(1.0 + 2.0 * wall + danger)
}

/// Whether a part of the house is this close to a side, above or below.
fn house_within(sim: &Sim, p: Vector, reach: f32) -> bool {
    let sides = [Vector::X, Vector::Y, Vector::Z];
    sides.iter().flat_map(|side| [*side, -*side]).any(|side| {
        let edge = p + side * reach;
        !sim.line_of_sight(p, edge) && sim.soil().clear_between(p, edge)
    })
}

/// Millimetres with the toll at the far end.
fn cost(a: Vector, b: Vector, toll: f32) -> u32 {
    (a.distance(b) * toll * 1000.0) as u32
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
