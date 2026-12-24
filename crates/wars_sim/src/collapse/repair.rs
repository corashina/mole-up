//! Planks: how a hole in a standing house closes again.

use std::collections::VecDeque;

use rapier3d::prelude::*;
use wars_core::Owner;
use wars_levels::PartKind;

use super::{Collapse, RoomStatus};

/// One load of planks closes about this much, in square metres. A larger gap takes several.
const PLANKS_COVER: f32 = 3.0;
/// Pieces of the house that must still stand around a hole, so that planks have something to
/// hold on to.
const LEAST_RIM: usize = 2;
/// Strength of nailed joints, as a share of the old ones.
const NAILS: f32 = 0.5;
/// Their stiffness, as a share of the old one. Planks bend, so they take over little load from
/// the walls beside them.
const SPRING: f32 = 0.03;
/// Weight of planks, as a share of what was there before.
pub const WEIGHT: f32 = 0.2;

/// A gap in a house that planks can close.
#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    /// The lowest number of the pieces that are gone. It stays while that piece is gone.
    pub id: usize,
    pub owner: Owner,
    /// The pieces that one load of planks brings back.
    pub pieces: Vec<usize>,
    pub at: Vector,
    /// Out of the wall, or up through a floor or roof.
    pub out: Vector,
    /// Square metres.
    pub size: f32,
}

impl Collapse {
    /// Whether planks can stand in for a piece. A room that has fallen stays lost.
    fn can_patch(&self, i: usize) -> bool {
        let kind = self.structure.pieces[i].kind;
        let lost = self.rooms[self.room_of[i]].status == RoomStatus::Fallen;
        !lost
            && !self.standing(i)
            && matches!(kind, PartKind::Wall | PartKind::Floor | PartKind::Roof)
    }

    /// The gaps with something standing around them. This looks at the whole house, so ask a few
    /// times a second and not in every step.
    pub fn holes(&self) -> Vec<Hole> {
        let rim = |i: usize| {
            let links = self.links(i).iter();
            links.filter(|l| self.standing(l.other)).count()
        };
        let mut seen: Vec<bool> = (0..self.pieces.len())
            .map(|i| !self.can_patch(i) || rim(i) == 0)
            .collect();
        let mut holes = Vec::new();
        for id in 0..self.pieces.len() {
            if seen[id] {
                continue;
            }
            seen[id] = true;
            let mut next = VecDeque::from([id]);
            let mut pieces = Vec::new();
            let mut size = 0.0;
            while let Some(i) = next.pop_front() {
                let area = self.structure.pieces[i].slab.area();
                if !pieces.is_empty() && size + area > PLANKS_COVER {
                    // Left for the next load of planks.
                    seen[i] = false;
                    continue;
                }
                size += area;
                pieces.push(i);
                let same_part = self.structure.pieces[i].part;
                for link in self.links(i) {
                    let part = self.structure.pieces[link.other].part;
                    if !seen[link.other] && part == same_part {
                        seen[link.other] = true;
                        next.push_back(link.other);
                    }
                }
            }
            if pieces.iter().map(|&i| rim(i)).sum::<usize>() >= LEAST_RIM {
                holes.push(self.describe(id, pieces, size));
            }
        }
        holes
    }

    fn describe(&self, id: usize, pieces: Vec<usize>, size: f32) -> Hole {
        let slabs = pieces.iter().map(|&i| &self.structure.pieces[i].slab);
        let at = slabs.map(|s| s.pose.translation * s.area()).sum::<Vector>() / size;
        let across = self.structure.pieces[id].slab.pose.rotation * Vector::Z;
        let owner = self.structure.pieces[id].owner;
        let outside = if across.y.abs() > 0.3 {
            Vector::Y
        } else {
            let house = self.structure.pieces.iter().filter(|p| p.owner == owner);
            let (sum, count) = house.fold((Vector::ZERO, 0.0), |(sum, count), p| {
                (sum + p.centre(), count + 1.0)
            });
            at - sum / count
        };
        Hole {
            id,
            owner,
            pieces,
            at,
            out: if across.dot(outside) < 0.0 {
                -across
            } else {
                across
            },
            size,
        }
    }

    /// Closes the hole with this id. The planks take the places of the lost pieces, which vanish
    /// from the rubble. Damage does not go down. Returns false when there is no such hole.
    pub fn patch(&mut self, id: usize) -> bool {
        let Some(hole) = self.holes().into_iter().find(|h| h.id == id) else {
            return false;
        };
        let mut left = Vec::new();
        for &i in &hole.pieces {
            self.let_go_of_rubble(i);
            let body = self.pieces[i].body;
            if !left.contains(&body) {
                left.push(body);
            }
        }
        for &i in &hole.pieces {
            self.put_back(i);
        }
        for &i in &hole.pieces {
            self.nail(i);
        }
        for &body in &left {
            // Bodies are never removed, so an empty one stays behind, switched off.
            if self.world.bodies[body].colliders().is_empty() {
                self.world.bodies[body].set_enabled(false);
            }
        }
        self.split(&left);
        self.check_support = true;
        true
    }

    pub(super) fn let_go_of_rubble(&mut self, i: usize) {
        for l in self.first_link[i]..self.first_link[i + 1] {
            if self.links[l].stiffness > 0.0 {
                self.break_bond(self.links[l].bond);
            }
        }
    }

    fn put_back(&mut self, i: usize) {
        self.stir(self.house(i));
        // The planks go where the pieces around them are now, which can have sunk a little.
        let around = self.links(i).iter().map(|l| &self.pieces[l.other]);
        let around: Vec<(f32, f32)> = around
            .filter(|p| p.body == self.base)
            .map(|p| (p.sag, p.sag - p.rest_sag))
            .collect();
        let n = around.len().max(1) as f32;
        let sag = around.iter().map(|a| a.0).sum::<f32>() / n;
        let sunk = around.iter().map(|a| a.1).sum::<f32>() / n;

        self.resize(i, 1.0);
        self.pieces[i].size = 1.0;
        let collider = self.pieces[i].collider;
        self.world
            .colliders
            .set_parent(collider, Some(self.base), &mut self.world.bodies);
        let piece = &mut self.pieces[i];
        piece.body = self.base;
        piece.group = 0;
        piece.settle = 0.0;
        piece.sag = sag;
        piece.rest_sag = sag - sunk;
        piece.patched = true;
        self.hang(i);
        let place = self.place_of(i);
        self.world.colliders[collider].set_position_wrt_parent(place);
    }

    /// Joins a piece to everything around it that stands, without any load on the joints so far.
    fn nail(&mut self, i: usize) {
        for l in self.first_link[i]..self.first_link[i + 1] {
            let link = self.links[l];
            if !self.standing(link.other) || !self.bonds[link.bond].broken {
                continue;
            }
            let number = link.bond;
            let bond = self.structure.bonds[number];
            let state = &mut self.bonds[number];
            state.broken = false;
            state.damage = 0.0;
            if !state.nailed {
                state.nailed = true;
                state.strength *= NAILS;
                state.stiffness *= SPRING;
            }
            state.rest = state.stiffness * (self.pieces[bond.a].sag - self.pieces[bond.b].sag);
            let stiffness = state.stiffness;
            for end in [bond.a, bond.b] {
                for link in &mut self.links[self.first_link[end]..self.first_link[end + 1]] {
                    if link.bond == number {
                        link.stiffness = stiffness;
                    }
                }
            }
        }
    }
}
