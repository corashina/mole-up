//! Decides which rooms still stand. A room that has lost its own support, and that its neighbours
//! can't carry, creaks for a while. Then it breaks off and falls, and the others stay up.
//!
//! Moles and the water truck undermine the room on the ground floor that is closest to them. That
//! room gives way however wide it is, takes the one above it along, and no other. Only a post
//! saves it.

use rapier3d::prelude::*;
use wars_core::{GRAVITY, Owner};
use wars_levels::{PartKind, Room};

use super::{Collapse, PULL, SINK, SQUEEZE};
use crate::{Event, STEP, random::random, soil::Soil};

/// A room creaks at least this long before it falls, in seconds.
const CREAK: f32 = 4.0;
/// Rooms that give way together fall one after the other: each storey this much later than the
/// one below it, and each room up to this much later by chance, in seconds.
const STOREY_LATER: f32 = 0.35;
const CHANCE_LATER: f32 = 0.45;
/// A room that still hangs on standing ones waits this long after another room of the house has
/// fallen, in seconds. So a house comes down in steps that a person can see, and stop.
const NEXT_ROOM: f32 = 3.0;
/// Parts of a room below this share of its weight are no room of their own.
const MAIN_PART: f32 = 0.25;
/// A room with less than this share of its weight still up counts as fallen.
const RUIN: f32 = 0.35;
/// The middle of a room must lie this far inside its supports, in metres. In narrow rooms it is this
/// share of their width.
const MARGIN: f32 = 0.4;
const NARROW: f32 = 0.12;
/// A footing with less than this share of its soil holds nothing up.
const LEAST_FOOTING: f32 = 0.2;
/// While a room stands or creaks without anything breaking, it is looked at once in this many
/// steps.
const TURNS: u32 = 6;
/// Damage that the joints of a room have at the end of its creaking.
const CREAKING: f32 = 0.9;
/// For so long after a room is undermined or falls by that, in seconds, the rooms around it don't
/// tip over, and their joints give a little instead of breaking. By then its rubble lies still. A
/// hit or an explosion ends it, so those do as much as ever.
const BRACED: f32 = 12.0;
/// An undermined room takes the walls to its neighbours along if it is, together with the room
/// above it, less than this share of the house. So every house loses about as much.
const SMALL: f32 = 0.2;
/// How far a post reaches, and the area of footing that it stands for in square metres.
const POST_REACH: f32 = 1.2;
const POST: f32 = 0.5;
/// Damage that is left in the joints of a room with a post under it.
const MENDED: f32 = 0.3;

/// Whether a room is up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoomStatus {
    Standing,
    /// It has lost its support and falls in `left` seconds, unless something holds it up.
    Cracking {
        left: f32,
    },
    /// It stays lost, even if a part of it still stands.
    Fallen,
}

/// One room of a house: its walls, its floor and the roof above it.
#[derive(Clone, Debug)]
pub struct RoomState {
    pub owner: Owner,
    /// The same as in `wars_levels::House::rooms`.
    pub id: String,
    /// The box it fills in the finished house, in metres.
    pub min: Vector,
    pub max: Vector,
    pub status: RoomStatus,
    /// Its weight in the finished house, in kilograms.
    pub(super) mass: f32,
    /// Storeys below it.
    storey: usize,
    /// Seconds for which it has been creaking.
    creaked: f32,
    /// It is not balanced on its own: not even in the finished house, or not since the ground went
    /// from below the room beside it. So it stands as long as its joints to the rooms around it
    /// carry its weight.
    leans: bool,
    /// Extra seconds before it falls.
    later: f32,
    /// Seconds that it hangs on for because other rooms fell first.
    waits: f32,
    /// The room on the ground floor that its middle lies above.
    above: Option<usize>,
    /// Moles or a lot of water took its hold on the ground. Only a post still holds it up, however
    /// much of its footings is left and however well its neighbours could carry it.
    undermined: bool,
    /// The post that holds it up.
    pub post: Option<Vector>,
}

/// Pieces of one room that still hang together.
struct Section {
    room: usize,
    pieces: Vec<usize>,
    mass: f32,
    /// Its centre of mass.
    centre: Vector,
    /// Large enough to stand or fall as a room.
    main: bool,
    held: bool,
    /// Not held, but its joints to held sections still carry its weight for a while.
    hangs: bool,
}

/// Something that holds a section up at one place.
struct Support {
    at: Vector,
    /// Newtons.
    force: f32,
    /// The section it belongs to, or none for the ground.
    from: Option<usize>,
}

impl Collapse {
    /// The state of every room before anything happens.
    pub(super) fn standing_rooms(&self) -> Vec<RoomState> {
        let rooms = &self.structure.rooms;
        let below = |i: usize| {
            let mut floors: Vec<f32> = rooms
                .iter()
                .filter(|(owner, _)| *owner == rooms[i].0)
                .map(|(_, r)| r.min[1])
                .filter(|y| *y < rooms[i].1.min[1] - 0.5)
                .collect();
            floors.sort_by(f32::total_cmp);
            floors.dedup_by(|a, b| (*a - *b).abs() < 0.5);
            floors.len()
        };
        // The smaller one, when its middle lies above the wall between two rooms.
        let above = |i: usize| {
            if below(i) == 0 {
                return None;
            }
            let (owner, room) = &rooms[i];
            let within = |r: &Room, axis: usize| {
                let middle = (room.min[axis] + room.max[axis]) / 2.0;
                (r.min[axis]..=r.max[axis]).contains(&middle)
            };
            let area = |j: &usize| {
                let r = &rooms[*j].1;
                (r.max[0] - r.min[0]) * (r.max[2] - r.min[2])
            };
            let under = |j: &usize| {
                let (whose, r) = &rooms[*j];
                whose == owner && below(*j) == 0 && within(r, 0) && within(r, 2)
            };
            let lower = (0..rooms.len()).filter(under);
            lower.min_by(|a, b| area(a).total_cmp(&area(b)))
        };
        let mut states: Vec<RoomState> = rooms
            .iter()
            .enumerate()
            .map(|(i, (owner, r))| RoomState {
                owner: *owner,
                id: r.id.clone(),
                min: Vector::from(r.min),
                max: Vector::from(r.max),
                status: RoomStatus::Standing,
                mass: 0.0,
                storey: below(i),
                creaked: 0.0,
                leans: false,
                later: random(i as i32, 0, 7) * CHANCE_LATER,
                waits: 0.0,
                above: above(i),
                undermined: false,
                post: None,
            })
            .collect();
        for p in &self.structure.pieces {
            states[p.room].mass += p.mass;
        }
        states
    }

    /// Finds the rooms of the finished house that need their neighbours to stay up.
    pub(super) fn find_leaning_rooms(&mut self) {
        // Each pass can show more of them, because a leaning room now holds others up.
        loop {
            let mut sections = self.sections();
            self.find_held(&mut sections);
            let mut found = false;
            for s in sections.iter().filter(|s| s.main && !s.held) {
                let room = &mut self.rooms[s.room];
                found |= !room.leans;
                room.leans = true;
            }
            if !found {
                return;
            }
        }
    }

    /// Finds the rooms that nothing holds up, lets them creak, and drops those whose time is up.
    /// `changed` says that something broke since the last step.
    pub(super) fn review_rooms(&mut self, soil: &Soil, changed: bool, events: &mut Vec<Event>) {
        self.room_turn = (self.room_turn + 1) % TURNS;
        let creaking = |r: &RoomState| matches!(r.status, RoomStatus::Cracking { .. });
        if !changed && (self.room_turn != 0 || !self.rooms.iter().any(creaking)) {
            self.creak();
            return;
        }
        self.check_posts(soil);
        let mut sections = self.sections();
        self.find_held(&mut sections);
        self.brace_neighbours(&mut sections);

        let mut falling = vec![false; self.rooms.len()];
        for s in sections.iter().filter(|s| s.main && !s.held) {
            falling[s.room] = true;
        }
        for (r, room) in self.rooms.iter_mut().enumerate() {
            match (room.status, falling[r]) {
                (RoomStatus::Standing, true) => {
                    room.creaked = 0.0;
                    room.waits = 0.0;
                    let left = CREAK + room.later;
                    room.status = RoomStatus::Cracking { left };
                    events.push(Event::Cracking {
                        room: r,
                        at: (room.min + room.max) / 2.0,
                        seconds: left,
                    });
                }
                (RoomStatus::Cracking { .. }, false) => room.status = RoomStatus::Standing,
                _ => {}
            }
        }
        self.creak();
        self.wear_joints(&sections);
        self.drop_sections(&sections, events);
        self.find_ruins();
    }

    /// Moves the time of creaking rooms on.
    fn creak(&mut self) {
        for left in &mut self.braced {
            *left = (*left - STEP).max(0.0);
        }
        let lowest = Owner::BOTH.map(|owner| {
            let creaks = |r: &&RoomState| {
                r.owner == owner && matches!(r.status, RoomStatus::Cracking { .. })
            };
            self.rooms.iter().filter(creaks).map(|r| r.storey).min()
        });
        for room in &mut self.rooms {
            if let RoomStatus::Cracking { left } = &mut room.status {
                room.creaked += STEP;
                let above = room.storey - lowest[room.owner.index()].unwrap_or(room.storey);
                let time = CREAK + room.later + room.waits + STOREY_LATER * above as f32;
                *left = (time - room.creaked).max(0.0);
            }
        }
    }

    /// How far the room that falls next has given way, from 0 to 1, and where it is.
    pub(super) fn worst_room(&self) -> (f32, Vector) {
        let creaking = self.rooms.iter().filter_map(|r| match r.status {
            RoomStatus::Cracking { left } => Some((
                r.creaked / (r.creaked + left).max(STEP),
                (r.min + r.max) / 2.0,
            )),
            _ => None,
        });
        creaking
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((0.0, Vector::ZERO))
    }

    /// The standing house as sections, each inside one room.
    fn sections(&self) -> Vec<Section> {
        let mut sections: Vec<Section> = Vec::new();
        let room = |i: usize| self.room_of[i];
        let groups = self.groups_joined(|i| self.standing(i), |a, b| room(a) == room(b));
        for pieces in groups {
            let mass_of = |i: usize| self.structure.pieces[i].mass;
            let mass: f32 = pieces.iter().map(|&i| mass_of(i)).sum();
            let centre: Vector = pieces
                .iter()
                .map(|&i| self.structure.pieces[i].centre() * mass_of(i))
                .sum();
            let room = room(pieces[0]);
            sections.push(Section {
                room,
                main: mass > self.rooms[room].mass * MAIN_PART,
                mass,
                centre: centre / mass,
                pieces,
                held: false,
                hangs: false,
            });
        }
        sections
    }

    /// Starts at the ground, and adds each section that rests on sections that are held already.
    /// So two rooms can't hold each other up in the air.
    fn find_held(&self, sections: &mut [Section]) {
        let mut section_of = vec![usize::MAX; self.pieces.len()];
        for (s, section) in sections.iter().enumerate() {
            for &i in &section.pieces {
                section_of[i] = s;
            }
        }
        let supports: Vec<Vec<Support>> = (0..sections.len())
            .map(|s| self.supports(s, &sections[s], &section_of))
            .collect();
        loop {
            let ready: Vec<usize> = (0..sections.len())
                .filter(|&s| !sections[s].held && self.is_held(s, sections, &supports[s]))
                .collect();
            if ready.is_empty() {
                break;
            }
            for s in ready {
                sections[s].held = true;
            }
        }
        for s in 0..sections.len() {
            let force = held_force(sections, &supports[s]);
            sections[s].hangs = !sections[s].held && force >= sections[s].mass * GRAVITY;
        }
    }

    fn supports(&self, s: usize, section: &Section, section_of: &[usize]) -> Vec<Support> {
        let mut found = Vec::new();
        for &i in &section.pieces {
            let (state, piece) = (&self.pieces[i], &self.structure.pieces[i]);
            if state.footing > piece.foot_area * LEAST_FOOTING {
                let force =
                    state.footing * self.soil_bearing[self.house(i)] / piece.feet.len() as f32;
                found.extend(piece.feet.iter().map(|&at| Support {
                    at,
                    force,
                    from: None,
                }));
            }
            for link in self.links(i) {
                let from = section_of[link.other];
                if link.stiffness == 0.0 || from == s || from == usize::MAX {
                    continue;
                }
                let bond = &self.structure.bonds[link.bond];
                let above = if bond.a == i {
                    bond.stacked
                } else {
                    -bond.stacked
                };
                let grip = if above > 0.0 { SQUEEZE } else { PULL };
                let grip = 1.0 - above.abs() + grip * above.abs();
                found.push(Support {
                    at: bond.at,
                    force: self.bonds[link.bond].strength * grip,
                    from: Some(from),
                });
            }
        }
        found
    }

    /// Whether the ground and the sections that are held already carry this one too.
    fn is_held(&self, s: usize, sections: &[Section], supports: &[Support]) -> bool {
        let section = &sections[s];
        let good = |x: &&Support| x.from.is_none_or(|from| sections[from].held);
        if section.main && self.rooms[section.room].post.is_some() {
            return true;
        }
        if section.main && self.lost_its_hold(section.room, sections) {
            return false;
        }
        if held_force(sections, supports) < section.mass * GRAVITY {
            return false;
        }
        // A small part hangs on as long as its joints last. They wear out by themselves.
        let room = &self.rooms[section.room];
        if !section.main || room.leans {
            return true;
        }
        let sunk = |&i: &usize| self.pieces[i].sag - self.pieces[i].rest_sag;
        let sunk = section.pieces.iter().map(sunk).sum::<f32>() / section.pieces.len() as f32;
        let size = room.max - room.min;
        let margin = MARGIN.min(size.x.min(size.z) * NARROW);
        sunk < SINK
            && balanced(section.centre, margin, || {
                supports.iter().filter(good).map(|x| x.at)
            })
    }

    /// Keeps an undermined room from taking the rooms around it along. Those that lose no more than
    /// their balance by it lean on their joints from then on.
    fn brace_neighbours(&mut self, sections: &mut [Section]) {
        // Each pass can show more of them, because a leaning room now holds others up.
        while self.braced != [0.0; 2] {
            let mut found = false;
            for s in sections.iter().filter(|s| s.main && !s.held) {
                let room = &self.rooms[s.room];
                if self.braced[room.owner.index()] > 0.0
                    && room.status == RoomStatus::Standing
                    && !room.leans
                    && !self.lost_its_hold(s.room, sections)
                {
                    self.rooms[s.room].leans = true;
                    found = true;
                }
            }
            if !found {
                return;
            }
            self.find_held(sections);
        }
    }

    /// Which rooms stand beside a room that was undermined just now, or nothing if none was.
    pub(super) fn braced_rooms(&self) -> Vec<bool> {
        if self.braced == [0.0; 2] {
            return Vec::new();
        }
        let undermined = |r: usize| self.rooms[r].undermined;
        let stays = |room: &RoomState| {
            self.braced[room.owner.index()] > 0.0
                && !room.undermined
                && !room.above.is_some_and(undermined)
        };
        self.rooms.iter().map(stays).collect()
    }

    /// Whether a room is undermined, or lies above one that is and that no post holds.
    fn lost_its_hold(&self, room: usize, sections: &[Section]) -> bool {
        let held = |r: usize| sections.iter().any(|s| s.main && s.held && s.room == r);
        let room = &self.rooms[room];
        let gives_way = |r: usize| self.rooms[r].undermined && !held(r);
        room.undermined || room.above.is_some_and(gives_way)
    }

    /// Takes the hold on the ground from the room on the ground floor that is closest to a place
    /// on the lawn, seen from above. Rooms farther away than `reach` keep it.
    pub(crate) fn undermine(&mut self, at: Vector, reach: f32) {
        let far = |room: &RoomState| {
            at.with_y(0.0)
                .distance(at.clamp(room.min, room.max).with_y(0.0))
        };
        let closest = self
            .rooms
            .iter_mut()
            .filter(|room| room.storey == 0 && room.status != RoomStatus::Fallen)
            // A chimney is not worth a visit.
            .filter(|room| !room.id.ends_with(".stack") && far(room) <= reach)
            .min_by(|a, b| far(a).total_cmp(&far(b)));
        if let Some(room) = closest.filter(|room| !room.undermined) {
            room.undermined = true;
            self.braced[room.owner.index()] = BRACED;
            self.check_support = true;
        }
    }

    /// Whether a room and the one above it are a small part of their house.
    fn is_small(&self, room: usize) -> bool {
        let low = self.rooms[room].above.unwrap_or(room);
        let both = (0..self.rooms.len()).filter(|&r| r == low || self.rooms[r].above == Some(low));
        let mass: f32 = both.map(|r| self.rooms[r].mass).sum();
        mass < self.weight[self.rooms[room].owner.index()] * SMALL
    }

    /// Cracks the joints between a creaking room and those that stay.
    fn wear_joints(&mut self, sections: &[Section]) {
        for section in sections.iter().filter(|s| s.main && !s.held) {
            let room = &self.rooms[section.room];
            let RoomStatus::Cracking { left } = room.status else {
                continue;
            };
            let worn = CREAKING * room.creaked / (room.creaked + left);
            let clean = self.lost_its_hold(section.room, sections) && !self.is_small(section.room);
            self.repaint(section.pieces[0]);
            for &i in &section.pieces {
                for l in self.first_link[i]..self.first_link[i + 1] {
                    let link = self.links[l];
                    let other = self.room_of[link.other];
                    // A wall of a large undermined room stays with the room on its other side.
                    if clean && self.structure.pieces[i].shared.contains(&other) {
                        continue;
                    }
                    if other != section.room {
                        let damage = &mut self.bonds[link.bond].damage;
                        *damage = damage.max(worn);
                    }
                }
            }
        }
    }

    /// Turns the rooms whose time is up into falling bodies, and small parts that nothing holds.
    fn drop_sections(&mut self, sections: &[Section], events: &mut Vec<Event>) {
        let mut drops: Vec<bool> = sections
            .iter()
            .map(|s| {
                let waits = |r: &RoomState| match r.status {
                    RoomStatus::Cracking { left } => left > 0.0,
                    _ => false,
                };
                !s.held && !(s.main && waits(&self.rooms[s.room]))
            })
            .collect();
        self.take_turns(sections, &mut drops);
        // Small parts stay with a creaking room that they are joined to.
        let mut section_of = vec![usize::MAX; self.pieces.len()];
        for (s, section) in sections.iter().enumerate() {
            for &i in &section.pieces {
                section_of[i] = s;
            }
        }
        loop {
            let stays = |s: usize| {
                let links = sections[s].pieces.iter().flat_map(|&i| self.links(i));
                let mut near = links
                    .filter(|l| l.stiffness > 0.0)
                    .map(|l| section_of[l.other]);
                near.any(|o| o != s && o != usize::MAX && !drops[o])
            };
            let next = (0..sections.len()).find(|&s| drops[s] && !sections[s].main && stays(s));
            let Some(s) = next else { break };
            drops[s] = false;
        }
        if !drops.contains(&true) {
            return;
        }

        let mut braced = self.braced;
        let mut leaves = vec![false; self.pieces.len()];
        for (section, _) in sections.iter().zip(&drops).filter(|(_, d)| **d) {
            let lost = self.lost_its_hold(section.room, sections);
            if section.main && lost {
                braced[self.rooms[section.room].owner.index()] = BRACED;
            }
            let takes_walls = lost && self.is_small(section.room);
            for &i in &section.pieces {
                // Footings stay in the ground below the walls of the room next door.
                let taken = takes_walls && self.structure.pieces[i].kind != PartKind::Footing;
                leaves[i] = taken || !self.stays_with_neighbour(i, sections, &section_of);
            }
        }
        let mut broken = Vec::new();
        for (i, bond) in self.structure.bonds.iter().enumerate() {
            let apart = leaves[bond.a] != leaves[bond.b]
                || leaves[bond.a] && self.room_of[bond.a] != self.room_of[bond.b];
            let up = self.standing(bond.a) && self.standing(bond.b);
            if apart && up && !self.bonds[i].broken {
                broken.push(i);
            }
        }
        for &bond in &broken {
            self.break_bond(bond);
        }
        self.report_cracks(&broken, events);
        for (section, _) in sections.iter().zip(&drops).filter(|(_, d)| **d) {
            if section.main && self.rooms[section.room].status != RoomStatus::Fallen {
                self.rooms[section.room].status = RoomStatus::Fallen;
                events.push(Event::RoomFell {
                    room: section.room,
                    at: section.centre,
                });
            }
        }
        for group in self.groups_joined(|i| leaves[i], |_, _| true) {
            self.let_go(&group, events);
        }
        // Letting go of pieces ends this, as a hit does.
        self.braced = braced;
        self.check_support = true;
    }

    /// Lets only one of the rooms that still hang on others fall at a time in each house.
    fn take_turns(&mut self, sections: &[Section], drops: &mut [bool]) {
        let mut fell = [false; 2];
        for (section, drops) in sections.iter().zip(&mut *drops) {
            let house = self.rooms[section.room].owner.index();
            let falls = *drops && section.main;
            *drops &= !(falls && section.hangs && fell[house]);
            fell[house] |= *drops && falls;
        }
        for (section, _) in sections.iter().zip(drops).filter(|(_, drops)| !**drops) {
            let room = &mut self.rooms[section.room];
            if let RoomStatus::Cracking { left } = &mut room.status
                && section.main
                && section.hangs
                && fell[room.owner.index()]
            {
                room.waits += (NEXT_ROOM - *left).max(0.0);
                *left = left.max(NEXT_ROOM);
            }
        }
    }

    /// Whether a piece of a falling room is part of a wall that a held room keeps. The piece
    /// belongs to that room from then on.
    fn stays_with_neighbour(&mut self, i: usize, sections: &[Section], of: &[usize]) -> bool {
        let keeps = |r: usize| {
            self.links(i).iter().any(|l| {
                let s = of[l.other];
                l.stiffness > 0.0 && s != usize::MAX && sections[s].held && sections[s].room == r
            })
        };
        let shared = &self.structure.pieces[i].shared;
        let Some(&room) = shared.iter().find(|&&r| keeps(r)) else {
            return false;
        };
        self.room_of[i] = room;
        true
    }

    /// Marks rooms that hits have taken apart piece by piece.
    fn find_ruins(&mut self) {
        let mut up = vec![0.0; self.rooms.len()];
        for (i, piece) in self.structure.pieces.iter().enumerate() {
            if self.standing(i) {
                up[piece.room] += piece.mass;
            }
        }
        for (room, up) in self.rooms.iter_mut().zip(up) {
            if up < room.mass * RUIN {
                room.status = RoomStatus::Fallen;
            }
        }
    }

    /// The room that a point is in, in the finished house.
    pub fn room_at(&self, at: Vector) -> Option<usize> {
        self.rooms
            .iter()
            .position(|r| at.cmpge(r.min).all() && at.cmple(r.max).all())
    }

    /// Puts a post under a room. Returns whether it stands.
    pub fn prop(&mut self, soil: &Soil, room: usize, at: Vector) -> bool {
        if !self.can_prop(soil, room, at) {
            return false;
        }
        self.rooms[room].post = Some(at);
        self.stir(self.rooms[room].owner.index());
        for i in 0..self.pieces.len() {
            let near = self.structure.pieces[i].centre() - at;
            if self.room_of[i] != room || !self.standing(i) {
                continue;
            }
            if Vector::new(near.x, 0.0, near.z).length() < POST_REACH {
                self.pieces[i].post = POST;
            }
            for l in self.first_link[i]..self.first_link[i + 1] {
                let damage = &mut self.bonds[self.links[l].bond].damage;
                *damage = damage.min(MENDED);
            }
        }
        self.check_support = true;
        true
    }

    /// Whether a post would stand here.
    pub fn can_prop(&self, soil: &Soil, room: usize, at: Vector) -> bool {
        self.rooms[room].status != RoomStatus::Fallen && self.post_stands(soil, room, at)
    }

    /// Whether there is something below a post: soil, also mud, or a room that has not fallen.
    fn post_stands(&self, soil: &Soil, room: usize, at: Vector) -> bool {
        let below = Vector::new(at.x, self.rooms[room].min.y - 0.5, at.z);
        let on_soil = soil.hold(below) > 0.0;
        on_soil
            || self
                .room_at(below)
                .is_some_and(|r| self.rooms[r].status == RoomStatus::Standing)
    }

    /// Takes posts away that stand on nothing any more.
    fn check_posts(&mut self, soil: &Soil) {
        for r in 0..self.rooms.len() {
            let Some(at) = self.rooms[r].post else {
                continue;
            };
            if self.rooms[r].status == RoomStatus::Fallen || !self.post_stands(soil, r, at) {
                self.rooms[r].post = None;
                self.stir(self.rooms[r].owner.index());
                for i in 0..self.pieces.len() {
                    if self.room_of[i] == r {
                        self.pieces[i].post = 0.0;
                    }
                }
            }
        }
    }
}

/// Whether a point lies well inside the outline of some supports, seen from above.
fn balanced<I: Iterator<Item = Vector>>(
    centre: Vector,
    margin: f32,
    supports: impl Fn() -> I,
) -> bool {
    const DIRECTIONS: usize = 16;
    (0..DIRECTIONS).all(|k| {
        let (z, x) = libm::sincosf(k as f32 / DIRECTIONS as f32 * std::f32::consts::TAU);
        let along = |p: Vector| p.x * x + p.z * z;
        let farthest = supports().map(along).fold(f32::NEG_INFINITY, f32::max);
        farthest > along(centre) + margin
    })
}

/// Newtons that the ground and the held sections can carry.
fn held_force(sections: &[Section], supports: &[Support]) -> f32 {
    let good = |x: &&Support| x.from.is_none_or(|from| sections[from].held);
    supports.iter().filter(good).map(|x| x.force).sum()
}
