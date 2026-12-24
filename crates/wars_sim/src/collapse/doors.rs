//! Doors that people open and close. A leaf turns around its edge, as long as it hangs in its frame.
//! A leaf that broke off falls like everything else.

use rapier3d::prelude::*;
use wars_core::Owner;

use super::Collapse;
use crate::{
    Event, STEP,
    person::{HEIGHT, RADIUS},
};

/// How far an open door has turned, in radians.
const OPEN: f32 = 1.5;
/// Radians per second.
const SPEED: f32 = 4.5;
/// The leaf stops this close to a body, in metres.
const APART: f32 = 0.05;

/// One door with everything that its leaf is made of.
pub(super) struct Door {
    owner: Owner,
    pieces: Vec<usize>,
    /// The upright line that it turns around, and the way from there across the closed leaf.
    hinge: Vector,
    across: Vector,
    height: f32,
    /// How far it has turned to the left: now, one step ago, and where it goes.
    turn: f32,
    before: f32,
    goal: f32,
}

impl Door {
    /// What the turn of the leaf does to its place in the finished house.
    fn swing(&self, turn: f32) -> Pose {
        let rotation = Rotation::from_rotation_y(turn);
        Pose::from_parts(self.hinge - rotation * self.hinge, rotation)
    }

    /// Distance between the leaf and the middle of somebody, seen from above. `None` if they are
    /// above or below it.
    fn gap(&self, turn: f32, feet: Vector) -> Option<f32> {
        let beside = feet.y + HEIGHT > self.hinge.y && feet.y < self.hinge.y + self.height;
        let leaf = Rotation::from_rotation_y(turn) * self.across;
        let way = (feet - self.hinge).with_y(0.0);
        let share = (way.dot(leaf) / leaf.length_squared()).clamp(0.0, 1.0);
        beside.then(|| (way - leaf * share).length())
    }
}

/// The doors of both houses. The parts of one leaf come from the same wall.
pub(super) fn find(structure: &crate::structure::Structure) -> Vec<Door> {
    let mut doors: Vec<(usize, Door, Vector, Vector)> = Vec::new();
    for (i, piece) in structure.pieces.iter().enumerate().filter(|(_, p)| p.door) {
        let corners = piece.slab.outline.iter();
        let corners = corners.map(|c| {
            piece
                .slab
                .pose
                .transform_point(Vector::new(c[0], c[1], 0.0))
        });
        let (low, high) = corners.fold(
            (Vector::INFINITY, Vector::NEG_INFINITY),
            |(low, high), c| (low.min(c), high.max(c)),
        );
        let same = |(part, door, ..): &&mut (usize, Door, _, _)| {
            *part == piece.part && door.owner == piece.owner
        };
        if let Some((_, door, from, to)) = doors.iter_mut().find(same) {
            door.pieces.push(i);
            (*from, *to) = (from.min(low), to.max(high));
        } else {
            let door = Door {
                owner: piece.owner,
                pieces: vec![i],
                hinge: Vector::ZERO,
                across: Vector::ZERO,
                height: 0.0,
                turn: 0.0,
                before: 0.0,
                goal: 0.0,
            };
            doors.push((piece.part, door, low, high));
        }
    }
    let ready = doors.into_iter().map(|(_, door, low, high)| {
        // The knob is at the other end. Your house is turned by half a turn, and so are its doors.
        let bottom = high.with_y(low.y);
        let (hinge, end) = match door.owner {
            Owner::Neighbour => (low, bottom),
            Owner::You => (bottom, low),
        };
        Door {
            hinge,
            across: end - hinge,
            height: high.y - low.y,
            ..door
        }
    });
    ready.collect()
}

impl Collapse {
    /// The door that a piece is part of, if it still hangs in its frame.
    pub fn door_of(&self, piece: usize) -> Option<usize> {
        let hangs = self.structure.pieces[piece].door && self.standing(piece);
        let mut doors = self.doors.iter();
        hangs.then(|| doors.position(|door| door.pieces.contains(&piece)))?
    }

    pub fn doors_of(&self, owner: Owner) -> impl Iterator<Item = usize> + '_ {
        let doors = self.doors.iter().enumerate();
        doors.filter_map(move |(i, door)| (door.owner == owner).then_some(i))
    }

    pub fn door_is_open(&self, door: usize) -> bool {
        self.doors[door].goal != 0.0
    }

    /// Opens a door away from somebody who stands at `feet`, or closes it.
    pub fn use_door(&mut self, door: usize, feet: Vector, events: &mut Vec<Event>) {
        let door = &mut self.doors[door];
        door.goal = if door.goal == 0.0 {
            // A turn to the left takes the leaf this way.
            let way = Vector::Y.cross(door.across);
            -OPEN.copysign((feet - door.hinge).dot(way))
        } else {
            0.0
        };
        events.push(Event::Door {
            at: door.hinge + door.across / 2.0 + Vector::Y * (door.height / 2.0),
            opens: door.goal != 0.0,
        });
    }

    /// Turns the doors on by one step. A leaf waits while somebody stands in its way.
    pub(crate) fn swing_doors(&mut self, feet: Vector) {
        for number in 0..self.doors.len() {
            let door = &mut self.doors[number];
            let still = door.turn == door.goal && door.before == door.turn;
            door.before = door.turn;
            if still {
                continue;
            }
            let way = (door.goal - door.turn).clamp(-SPEED * STEP, SPEED * STEP);
            let next = door.turn + way;
            if let (Some(now), Some(then)) = (door.gap(door.turn, feet), door.gap(next, feet))
                && then < RADIUS + APART
                && then < now
            {
                continue;
            }
            door.turn = next;
            let swing = door.swing(next);
            for &i in &self.doors[number].pieces {
                if self.pieces[i].body == self.base {
                    self.pieces[i].swing = Some(swing);
                    let place = swing * self.structure.pieces[i].slab.pose;
                    let collider = self.pieces[i].collider;
                    self.world.colliders[collider].set_position_wrt_parent(place);
                }
            }
        }
    }

    /// Hangs a piece that planks brought back into its door, wherever that is.
    pub(super) fn hang(&mut self, i: usize) {
        let door = self.door_of(i).map(|door| &self.doors[door]);
        self.pieces[i].swing = door.map(|door| door.swing(door.turn));
    }

    /// Where a piece is in its body: as it was built, but for the leaves of doors.
    pub(super) fn place_of(&self, i: usize) -> Pose {
        let built = self.structure.pieces[i].slab.pose;
        self.pieces[i].swing.map_or(built, |swing| swing * built)
    }

    /// Where the leaf of a door is on the way from the step before (0) to the last step (1).
    pub(super) fn leaf_between(&self, i: usize, blend: f32) -> Option<Pose> {
        let door = &self.doors[self.door_of(i)?];
        let turn = door.before + (door.turn - door.before) * blend;
        Some(door.swing(turn) * self.structure.pieces[i].slab.pose)
    }
}
