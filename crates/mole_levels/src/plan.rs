//! Houses with real rooms: a [`Storey`] lists its rooms, doors and stairs, and this turns them into
//! boxes. Rooms meet in the middle of the wall between them. A wall is cut wherever a room has a
//! corner, so every room can lose its own supports.

use crate::{
    model::{Axis, Block, Foundation, PlanRoom, RoofShape, Side, Storey},
    parts::{FLOOR, FOOTING_LIP, OPENING, Opening, Part, PartKind, snap},
    rooms::Room,
};

/// Half the width of the piece of wall around a door.
const DOOR_PANEL: f32 = 0.9;
/// A strip of wall narrower than this joins the panel beside it.
const SLIVER: f32 = 0.5;
/// Thickness of the ceiling under the roof.
const CEILING: f32 = 0.1;
const NEAR: f32 = 0.01;

/// A straight piece of wall between two corners of rooms.
struct Stretch {
    /// Runs along x if true, else along z.
    row: bool,
    /// Where the wall stands: z of a row, x of a column.
    line: f32,
    from: f32,
    to: f32,
    /// The rooms on its low and its high side, as indices.
    beside: [Option<usize>; 2],
}

/// The rooms of a planned block as boxes, floor by floor. They touch and fill the whole block.
pub fn planned_rooms(block: &Block) -> Vec<Room> {
    let [x, z] = block.at;
    let storeys = block.plan.iter().enumerate();
    storeys
        .flat_map(|(i, storey)| {
            let y = i as f32 * block.storey_height;
            storey.rooms.iter().map(move |r| {
                let [x0, z0, x1, z1] = r.area;
                Room {
                    id: format!("{}.s{i}.{}", block.id, r.id),
                    min: [x + x0, y, z + z0],
                    max: [x + x1, y + block.storey_height, z + z1],
                }
            })
        })
        .collect()
}

pub(crate) fn build(block: &Block, thickness: f32, parts: &mut Vec<Part>) {
    let mut out = Planned {
        block,
        thickness,
        parts,
    };
    out.footings();
    for (i, storey) in block.plan.iter().enumerate() {
        let y = i as f32 * block.storey_height;
        let hole = i.checked_sub(1).and_then(|below| out.stairwell(below));
        out.floor(i, storey, y, hole);
        out.walls(i, storey, y);
        out.stairs(i, storey, y);
    }
    out.ceiling();
    out.roof(block.plan.len() as f32 * block.storey_height);
}

struct Planned<'a> {
    block: &'a Block,
    thickness: f32,
    parts: &'a mut Vec<Part>,
}

impl Planned<'_> {
    fn push(&mut self, id: &str, kind: PartKind, material: &str, min: [f32; 3], max: [f32; 3]) {
        let [x, z] = self.block.at;
        let place = |p: [f32; 3]| [snap(p[0] + x), snap(p[1]), snap(p[2] + z)];
        self.parts.push(Part {
            id: format!("{}.{id}", self.block.id),
            kind,
            material: material.into(),
            min: place(min),
            max: place(max),
            opening: None,
            gable: None,
            on_soil: kind == PartKind::Footing,
        });
    }

    fn footings(&mut self) {
        let Foundation::Strip { depth } = self.block.foundation else {
            return;
        };
        let wide = self.thickness / 2.0 + FOOTING_LIP;
        let all = stretches(&self.block.plan[0].rooms);
        for (i, s) in all.iter().enumerate() {
            let (mut min, mut max) = self.boxed(&all, s, wide, [-depth, 0.0]);
            // They end with the house, so that a chimney can stand right beside it.
            for (axis, size) in [(0, self.block.size[0]), (2, self.block.size[1])] {
                min[axis] = min[axis].max(-size / 2.0);
                max[axis] = max[axis].min(size / 2.0);
            }
            let id = format!("footing{i}");
            self.push(&id, PartKind::Footing, "concrete", min, max);
        }
    }

    /// The middle of the wall on a line. Outer walls stand inside the edge of the block.
    fn middle(&self, line: f32, along_x: bool) -> f32 {
        let half = self.block.size[usize::from(!along_x)] / 2.0;
        let inset = half - self.thickness / 2.0;
        line.clamp(-inset, inset)
    }

    /// The box of a stretch that is twice `half` thick. Where walls meet, the one that goes on past the
    /// place fills it, so that no end of a wall shows in the next room. At a crossing or a corner of
    /// the house that is the row.
    fn boxed(&self, all: &[Stretch], s: &Stretch, half: f32, y: [f32; 2]) -> ([f32; 3], [f32; 3]) {
        // How many walls of a direction touch the place where this one ends.
        let ends = |row: bool, along: f32| {
            let [line, at] = if row == s.row {
                [s.line, along]
            } else {
                [along, s.line]
            };
            all.iter()
                .filter(|o| o.row == row && same(o.line, line))
                .filter(|o| same(o.from, at) || same(o.to, at))
                .count()
        };
        let end = |at: f32, outward: f32| {
            let (mine, other) = (ends(s.row, at), ends(!s.row, at));
            let gives_way = match (mine, other) {
                (2, 2) => !s.row,
                (2, _) => false,
                (_, 2) => true,
                (_, 1) => !s.row,
                _ => false,
            };
            let middle = self.middle(at, s.row);
            if gives_way {
                middle - outward * half
            } else if mine == 2 {
                at
            } else {
                middle + outward * half
            }
        };
        let along = [end(s.from, -1.0), end(s.to, 1.0)];
        let line = self.middle(s.line, !s.row);
        let across = [line - half, line + half];
        let (x, z) = if s.row {
            (along, across)
        } else {
            (across, along)
        };
        ([x[0], y[0], z[0]], [x[1], y[1], z[1]])
    }

    fn walls(&mut self, number: usize, storey: &Storey, y: f32) {
        let material = self.block.walls.clone();
        let top = if number + 1 == self.block.plan.len() {
            CEILING
        } else {
            0.0
        };
        let y = [y + FLOOR, y + self.block.storey_height - top];
        let all = stretches(&storey.rooms);
        for s in &all {
            let (min, max) = self.boxed(&all, s, self.thickness / 2.0, y);
            let axis = if s.row { 0 } else { 2 };
            let (name, side) = named(storey, s);
            let material = outer_walls(storey, s).unwrap_or(&material);
            for (i, (from, to, opening)) in panels(storey, s, min[axis], max[axis])
                .into_iter()
                .enumerate()
            {
                let (mut lo, mut hi) = (min, max);
                (lo[axis], hi[axis]) = (from, to);
                let id = format!("s{number}.{name}.{side}{i}");
                self.push(&id, PartKind::Wall, material, lo, hi);
                self.parts.last_mut().expect("just pushed").opening = opening;
            }
        }
    }

    fn floor(&mut self, number: usize, storey: &Storey, y: f32, hole: Option<[f32; 4]>) {
        let material = self.block.floors.clone();
        for room in &storey.rooms {
            for (i, [x0, z0, x1, z1]) in around(room.area, hole).into_iter().enumerate() {
                let id = format!("s{number}.{}.floor{i}", room.id);
                let (min, max) = ([x0, y, z0], [x1, y + FLOOR, z1]);
                self.push(&id, PartKind::Floor, &material, min, max);
            }
        }
    }

    /// Closes the rooms of the top storey, so that nobody looks over the walls into the next one.
    fn ceiling(&mut self) {
        let number = self.block.plan.len() - 1;
        let material = self.block.floors.clone();
        let top = self.block.plan.len() as f32 * self.block.storey_height;
        for room in &self.block.plan[number].rooms {
            let [x0, z0, x1, z1] = room.area;
            let (min, max) = ([x0, top - CEILING, z0], [x1, top, z1]);
            let id = format!("s{number}.{}.ceiling", room.id);
            self.push(&id, PartKind::Floor, &material, min, max);
        }
    }

    /// Opening above the stairs of a storey: x min, z min, x max, z max. It is as long as the stairs,
    /// so that a person has room for their head on every step.
    fn stairwell(&self, below: usize) -> Option<[f32; 4]> {
        let stairs = self.block.plan[below].stairs.as_ref()?;
        let (low, high) = (stairs.foot.min(stairs.top), stairs.foot.max(stairs.top));
        Some([stairs.x[0], low, stairs.x[1], high])
    }

    /// Each step is two rises high, so that it holds on to the one below. The last rise is the
    /// floor above.
    fn stairs(&mut self, number: usize, storey: &Storey, y: f32) {
        let Some(stairs) = &storey.stairs else {
            return;
        };
        let rise = self.block.storey_height / stairs.steps as f32;
        let treads = stairs.steps - 1;
        let deep = (stairs.top - stairs.foot) / treads as f32;
        // Steps beside a wall reach it, whatever the wall is made of.
        let reach = |edge: f32| {
            let outer = same(edge.abs(), self.block.size[0] / 2.0);
            self.thickness / if outer { 1.0 } else { 2.0 }
        };
        let middle = stairs.foot.midpoint(stairs.top);
        let room = storey.rooms.iter().map(|r| r.area).find(|a| {
            (a[0]..a[2]).contains(&stairs.x[0].midpoint(stairs.x[1]))
                && (a[1]..a[3]).contains(&middle)
        });
        let [mut x0, mut x1] = stairs.x;
        if let Some([low, _, high, _]) = room {
            let gap = 0.15;
            let (low, high) = (low + reach(low), high - reach(high));
            if x0 < low + gap {
                x0 = low;
            }
            if x1 > high - gap {
                x1 = high;
            }
        }
        for i in 0..treads {
            let z = [0, 1].map(|k| stairs.foot + (i + k) as f32 * deep);
            let top = y + FLOOR + (i + 1) as f32 * rise;
            let bottom = (top - 2.0 * rise).max(y + FLOOR);
            self.push(
                &format!("s{number}.step{i}"),
                PartKind::Floor,
                "wood",
                [x0, bottom, z[0].min(z[1])],
                [x1, top, z[0].max(z[1])],
            );
        }
    }

    fn roof(&mut self, y: f32) {
        let roof = &self.block.roof;
        let top = y + roof.height;
        let material = roof.material.clone();
        let gable = (roof.shape == RoofShape::Gable).then_some(self.block.span);
        // Sections lie side by side along the ridge and end where rooms do.
        let along = if self.block.span == Axis::Z { 0 } else { 1 };
        let rooms = &self.block.plan.last().expect("a storey").rooms;
        let edges = sorted(
            rooms
                .iter()
                .flat_map(|r| [r.area[along], r.area[along + 2]]),
        );
        let half = self.block.size.map(|s| s / 2.0);
        for (i, pair) in edges.windows(2).enumerate() {
            let (mut min, mut max) = ([-half[0], y, -half[1]], [half[0], top, half[1]]);
            (min[2 * along], max[2 * along]) = (pair[0], pair[1]);
            self.push(&format!("roof{i}"), PartKind::Roof, &material, min, max);
            self.parts.last_mut().expect("just pushed").gable = gable;
        }
    }
}

fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < NEAR
}

fn sorted(values: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut all: Vec<f32> = values.collect();
    all.sort_by(f32::total_cmp);
    all.dedup_by(|a, b| same(*a, *b));
    all
}

/// All walls of a storey, cut at the corners of rooms.
fn stretches(rooms: &[PlanRoom]) -> Vec<Stretch> {
    let mut all = Vec::new();
    for row in [true, false] {
        // The axis along the wall, and the one across it.
        let (along, across) = if row { (0, 1) } else { (1, 0) };
        let lines = sorted(
            rooms
                .iter()
                .flat_map(|r| [r.area[across], r.area[across + 2]]),
        );
        for line in lines {
            let on = |r: &&PlanRoom| same(r.area[across], line) || same(r.area[across + 2], line);
            let touching = rooms.iter().filter(on);
            let corners = sorted(touching.flat_map(|r| [r.area[along], r.area[along + 2]]));
            for ends in corners.windows(2) {
                let middle = ends[0].midpoint(ends[1]);
                let room_at = |edge: usize| {
                    rooms.iter().position(|r| {
                        same(r.area[edge], line)
                            && r.area[along] < middle
                            && middle < r.area[along + 2]
                    })
                };
                let beside = [room_at(across + 2), room_at(across)];
                if beside != [None, None] {
                    all.push(Stretch {
                        row,
                        line,
                        from: ends[0],
                        to: ends[1],
                        beside,
                    });
                }
            }
        }
    }
    all
}

/// The side of the room on the low and on the high side of a wall.
fn sides(s: &Stretch) -> [Side; 2] {
    if s.row {
        [Side::South, Side::North]
    } else {
        [Side::East, Side::West]
    }
}

/// A wall is named after one of its rooms and the side of that room.
fn named<'a>(storey: &'a Storey, s: &Stretch) -> (&'a str, &'static str) {
    let i = usize::from(s.beside[0].is_none());
    let room = s.beside[i].expect("a wall has a room");
    let side = match sides(s)[i] {
        Side::North => "north",
        Side::South => "south",
        Side::West => "west",
        Side::East => "east",
    };
    (&storey.rooms[room].id, side)
}

/// The material that a room has for its own outer walls.
fn outer_walls<'a>(storey: &'a Storey, s: &Stretch) -> Option<&'a String> {
    let room = match s.beside {
        [Some(room), None] | [None, Some(room)] => room,
        _ => return None,
    };
    storey.rooms[room].walls.as_ref()
}

/// Doors in a wall, as places along it.
fn doors_in(storey: &Storey, s: &Stretch) -> Vec<f32> {
    let mut all: Vec<f32> = storey
        .doors
        .iter()
        .filter(|d| {
            (0..2).any(|i| {
                s.beside[i].is_some_and(|r| storey.rooms[r].id == d.room) && sides(s)[i] == d.side
            })
        })
        .map(|d| d.at)
        .filter(|at| s.from < *at && *at < s.to)
        .collect();
    all.sort_by(f32::total_cmp);
    all
}

/// Splits a wall from `lo` to `hi` into panels with at most one door or window each.
fn panels(storey: &Storey, s: &Stretch, lo: f32, hi: f32) -> Vec<(f32, f32, Option<Opening>)> {
    let outside = s.beside.contains(&None);
    let door = if outside {
        Opening::Door
    } else {
        Opening::Passage
    };
    let mut all = Vec::new();
    let mut from = lo;
    let doors = doors_in(storey, s);
    for (i, &at) in doors.iter().enumerate() {
        let end = doors.get(i + 1).map_or(hi, |next| at.midpoint(*next));
        let room = (at - from).min(end - at);
        let half = if room < DOOR_PANEL + SLIVER {
            room
        } else {
            DOOR_PANEL
        };
        let (mut a, mut b) = (at - half, at + half);
        if a - from < SLIVER / 2.0 {
            a = from;
        }
        if end - b < SLIVER / 2.0 {
            b = end;
        }
        if a > from {
            all.push((from, a, None));
        }
        all.push((a, b, Some(door)));
        from = b;
    }
    if hi - from > NEAR {
        all.push((from, hi, None));
    }
    let windows = s.beside.iter().zip(sides(s)).find_map(|(room, side)| {
        let room = &storey.rooms[(*room)?];
        Some(room.windows.iter().filter(|w| **w == side).count())
    });
    let count = if outside { windows.unwrap_or(0) } else { 0 };
    // Windows share the longest free part evenly.
    let free = (0..all.len())
        .filter(|i| all[*i].2.is_none())
        .max_by(|a, b| (all[*a].1 - all[*a].0).total_cmp(&(all[*b].1 - all[*b].0)));
    if let (true, Some(free)) = (count > 0, free) {
        let (a, b, _) = all[free];
        let edge = |i: usize| a + (b - a) * i as f32 / count as f32;
        let new = (0..count).map(|i| (edge(i), edge(i + 1), Some(Opening::Window)));
        all.splice(free..=free, new);
    }
    all
}

/// A rectangle without its hole, as up to four rectangles.
fn around(area: [f32; 4], hole: Option<[f32; 4]>) -> Vec<[f32; 4]> {
    let [x0, z0, x1, z1] = area;
    let Some([hx0, hz0, hx1, hz1]) = hole
        .map(|h| [h[0].max(x0), h[1].max(z0), h[2].min(x1), h[3].min(z1)])
        .filter(|h| h[0] < h[2] && h[1] < h[3])
    else {
        return vec![area];
    };
    [
        [x0, z0, x1, hz0],
        [x0, hz1, x1, z1],
        [x0, hz0, hx0, hz1],
        [hx1, hz0, x1, hz1],
    ]
    .into_iter()
    .filter(|r| r[2] - r[0] > NEAR && r[3] - r[1] > NEAR)
    .collect()
}

/// What is wrong with the room plan of a block, in plain words.
pub(crate) fn plan_problems(block: &Block) -> Vec<String> {
    let mut found = Vec::new();
    if block.plan.len() != block.storeys as usize {
        found.push(format!("{} needs a room plan for each storey", block.id));
        return found;
    }
    if !matches!(block.foundation, Foundation::Strip { .. }) {
        found.push(format!(
            "{} has rooms, so it needs a strip foundation",
            block.id
        ));
    }
    let half = block.size.map(|s| s / 2.0);
    for (i, storey) in block.plan.iter().enumerate() {
        let mut say = |text: String| found.push(format!("{} storey {i}: {text}", block.id));
        let area = |[x0, z0, x1, z1]: [f32; 4]| (x1 - x0).max(0.0) * (z1 - z0).max(0.0);
        let mut covered = 0.0;
        for (k, room) in storey.rooms.iter().enumerate() {
            let [x0, z0, x1, z1] = room.area;
            covered += area(room.area);
            if x0 < -half[0] - NEAR
                || z0 < -half[1] - NEAR
                || x1 > half[0] + NEAR
                || z1 > half[1] + NEAR
            {
                say(format!("{} leaves the house", room.id));
            }
            for other in &storey.rooms[k + 1..] {
                let [a0, b0, a1, b1] = other.area;
                if area([x0.max(a0), z0.max(b0), x1.min(a1), z1.min(b1)]) > NEAR {
                    say(format!("{} and {} overlap", room.id, other.id));
                }
                if room.id == other.id {
                    say(format!("two rooms are called {}", room.id));
                }
            }
        }
        if (covered - 4.0 * half[0] * half[1]).abs() > 0.1 {
            say("the rooms do not fill the house".into());
        }
        let all = stretches(&storey.rooms);
        for door in &storey.doors {
            let room = storey.rooms.iter().any(|r| r.id == door.room);
            let place = all.iter().find(|s| {
                doors_in(storey, s).contains(&door.at)
                    && (0..2).any(|i| {
                        s.beside[i].is_some_and(|r| storey.rooms[r].id == door.room)
                            && sides(s)[i] == door.side
                    })
            });
            match place {
                _ if !room => say(format!("a door of a missing room {}", door.room)),
                None => say(format!(
                    "the door at {} is in no wall of {}",
                    door.at, door.room
                )),
                Some(s) if (door.at - s.from).min(s.to - door.at) < OPENING / 2.0 + 0.1 => {
                    say(format!(
                        "the door at {} of {} is in a corner",
                        door.at, door.room
                    ));
                }
                Some(s) if i > 0 && s.beside.contains(&None) => {
                    say(format!(
                        "the door at {} of {} leads into the air",
                        door.at, door.room
                    ));
                }
                Some(_) => {}
            }
        }
        if storey.stairs.as_ref().is_some_and(|s| s.steps < 2) {
            say("stairs need at least two steps".into());
        }
    }
    for i in 1..block.plan.len() {
        if block.plan[i - 1].stairs.is_none() {
            found.push(format!("{}: no stairs lead to storey {i}", block.id));
        }
    }
    found
}
