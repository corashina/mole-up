//! A thing that flies into the house makes a hole where it lands.

use rapier3d::prelude::*;
use wars_levels::PartKind;

use super::{Before, Collapse, KICK, index, loosen};
use crate::Event;

/// The hit looks this far around for the house, in metres.
const NEAR: f32 = 1.5;
/// Joules that knock out a piece with joints of one kilonewton, in a house with a toughness of 1.
/// Strong walls take more, but less than their full share, or brick houses would hardly break.
const TOUGHNESS: f32 = 100.0;
const STRONG: f32 = 0.7;
/// Very heavy things waste most of their energy: they break no more than this many joules would. It
/// is less in a house that is not tough, see [`Collapse::holds`].
const MOST: f32 = 12_000.0;
/// The piece in the middle goes out for this share of what it costs, or less in a house that is not
/// tough. One rock makes a hole in the first house, and only cracks the walls of a later one.
const FIRST: f32 = 0.3;
/// From 0 to 1, how much farther a hit reaches into the house than along the wall.
const DEEP: f32 = 0.5;
/// Share of the energy that a hit piece flies away with, and its fastest speed in metres per
/// second.
const CARRIED: f32 = 0.35;
const FASTEST: f32 = 9.0;
/// Broken pieces with joints tougher than this stay together as chunks.
const CHUNKS: f32 = 2.0;
/// Pieces around the hole get cracks of up to this much damage.
const CRACKED: f32 = 0.3;
/// Rubble keeps this share of the speed that the energy could give it.
const ON_RUBBLE: f32 = 0.5;
/// Things fly on through rubble lighter than this, in kilograms.
const LIGHT: f32 = 60.0;

impl Collapse {
    /// Knocks out the piece at `at`, and more around it as long as `energy` in joules lasts. They fly
    /// along `direction`. Returns whether that piece was loose or came loose, so that the thing flies
    /// on through the hole.
    pub fn hit(
        &mut self,
        at: Vector,
        direction: Vector,
        energy: f32,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(start) = self.piece_at(at) else {
            return false;
        };
        let direction = direction.normalize_or(-Vector::Y);
        self.shove_furniture(at, direction, energy, events);
        if !self.standing(start) {
            self.push_rubble(self.pieces[start].body, direction, energy * ON_RUBBLE);
            return self.world.bodies[self.pieces[start].body].mass() < LIGHT;
        }

        let cost = self.cost(start);
        if energy < cost * FIRST * self.toughness(start).min(1.0) {
            self.repaint(start);
            for l in self.first_link[start]..self.first_link[start + 1] {
                let damage = &mut self.bonds[self.links[l].bond].damage;
                *damage = (*damage + energy / cost).min(0.95);
            }
            return false;
        }
        let useful = energy / (1.0 + energy / (MOST * self.holds(start)));
        let (out, spare) = self.knocked_out(start, at, direction, useful);
        let mass: f32 = out.iter().map(|&i| self.structure.pieces[i].mass).sum();
        for group in self.open(&out, spare, events) {
            let body = self.pieces[group[0]].body;
            let share = self.world.bodies[body].mass() / mass;
            self.push_rubble(body, direction, energy * share * CARRIED);
        }
        true
    }

    /// Takes pieces out of the house, and cracks the edge of the hole with the `spare` joules.
    /// Returns the pieces that stay together, for each chunk.
    pub(super) fn open(
        &mut self,
        out: &[usize],
        spare: f32,
        events: &mut Vec<Event>,
    ) -> Vec<Vec<usize>> {
        let mut is_out = vec![false; self.pieces.len()];
        for &i in out {
            is_out[i] = true;
        }
        let mut broken = Vec::new();
        for i in 0..self.bonds.len() {
            let bond = &self.structure.bonds[i];
            let state = &mut self.bonds[i];
            match (is_out[bond.a], is_out[bond.b]) {
                _ if state.broken => {}
                (true, true) if bond.tough > CHUNKS => {}
                (false, false) => {}
                _ => broken.push(i),
            }
        }
        for &bond in &broken {
            self.break_bond(bond);
        }
        // What is left of the blow cracks the edge of the hole.
        for &bond in &broken {
            let bond = self.structure.bonds[bond];
            let edge = if is_out[bond.a] { bond.b } else { bond.a };
            let toughness = self.toughness(edge);
            for l in self.first_link[edge]..self.first_link[edge + 1] {
                let state = &mut self.bonds[self.links[l].bond];
                let force =
                    (0.3 + spare / (state.strength * 1e-3 * TOUGHNESS * toughness)).min(CRACKED);
                state.damage = state.damage.max(force);
            }
        }
        self.report_cracks(&broken, events);
        let groups = self.groups(|i| is_out[i]);
        for group in &groups {
            self.let_go(group, events);
        }
        self.check_support = true;
        groups
    }

    /// Shoves a fallen piece.
    pub fn push_piece(&mut self, piece: usize, direction: Vector, energy: f32) {
        self.push_rubble(self.pieces[piece].body, direction, energy);
    }

    /// The piece at a point, standing or fallen.
    pub(super) fn piece_at(&self, at: Vector) -> Option<usize> {
        self.piece_within(at, NEAR, |_| true)
    }

    /// The closest piece of this kind that is not farther away than `reach`.
    pub(super) fn piece_within(
        &self,
        at: Vector,
        reach: f32,
        wanted: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        // Footings are in the ground, so a hit on the edge of the lawn goes for the wall. Low
        // rubble does not catch anything.
        let above = |_: ColliderHandle, c: &Collider| {
            let number = c.user_data as usize;
            let piece = self.structure.pieces.get(number);
            piece.is_some_and(|p| p.kind != PartKind::Footing && !self.crumbled(number))
                && wanted(number)
        };
        let w = &self.world;
        let pipeline = w.broad_phase.as_query_pipeline(
            w.narrow_phase.query_dispatcher(),
            &w.bodies,
            &w.colliders,
            QueryFilter::default().predicate(&above),
        );
        let (collider, _) = pipeline.project_point(at, reach, true)?;
        Some(w.colliders[collider].user_data as usize)
    }

    /// Joules that knock out one piece.
    fn cost(&self, i: usize) -> f32 {
        self.cost_of(i, |b| b.strength * (1.0 - b.damage))
    }

    /// The same as if its joints had no cracks.
    pub(super) fn cost_when_whole(&self, i: usize) -> f32 {
        self.cost_of(i, |b| b.strength)
    }

    /// How tough the house is that a piece belongs to.
    fn toughness(&self, piece: usize) -> f32 {
        self.structure.toughness[self.structure.pieces[piece].owner.index()]
    }

    /// Share of a very large blow that still counts. One rock opens a weak house, but one piano must
    /// not flatten it.
    pub(super) fn holds(&self, piece: usize) -> f32 {
        self.toughness(piece).min(1.0).sqrt()
    }

    fn cost_of(&self, i: usize, strength: impl Fn(&super::BondState) -> f32) -> f32 {
        let joined = self.links(i).iter().filter(|l| l.stiffness > 0.0);
        let joints: f32 = joined.map(|l| strength(&self.bonds[l.bond])).sum();
        TOUGHNESS * self.toughness(i) * libm::powf(joints * 1e-3, STRONG) * self.firmness(i)
    }

    /// The pieces that a hit takes out, from the middle outwards, and the energy left after them.
    pub(super) fn knocked_out(
        &self,
        start: usize,
        at: Vector,
        direction: Vector,
        mut energy: f32,
    ) -> (Vec<usize>, f32) {
        let mut out = vec![start];
        let mut taken = vec![false; self.pieces.len()];
        taken[start] = true;
        energy = (energy - self.cost(start)).max(0.0);
        loop {
            let edge = out.iter().flat_map(|&i| self.links(i));
            let next = edge
                .filter(|l| l.stiffness > 0.0 && !taken[l.other] && self.standing(l.other))
                .map(|l| l.other)
                .filter(|&i| self.structure.pieces[i].kind != PartKind::Footing)
                .min_by(|&a, &b| {
                    let away = |i: usize| {
                        let way = self.structure.pieces[i].centre() - at;
                        (way - direction * way.dot(direction).max(0.0) * DEEP).length()
                    };
                    away(a).total_cmp(&away(b)).then(a.cmp(&b))
                });
            let Some(next) = next.filter(|&i| self.cost(i) <= energy) else {
                return (out, energy);
            };
            energy -= self.cost(next);
            taken[next] = true;
            out.push(next);
        }
    }

    pub(super) fn push_rubble(&mut self, body: RigidBodyHandle, direction: Vector, energy: f32) {
        if body == self.base {
            return;
        }
        let before = &mut self.before[index(body)];
        let body = &mut self.world.bodies[body];
        loosen(body);
        let speed = (2.0 * energy / body.mass().max(1.0)).sqrt().min(FASTEST);
        body.set_linvel(body.linvel() + direction * speed, true);
        *before = Before {
            kick: before.kick.max(KICK + speed),
            still: 0,
            ..*before
        };
    }
}
