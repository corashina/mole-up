//! What goes off at a house breaks it all around, and does not push in one direction as a hit does.

use rapier3d::prelude::*;
use wars_core::Blast;

use super::Collapse;
use crate::Event;

/// Share of the energy that the pieces fly away with.
const CARRIED: f32 = 0.3;

/// No effect breaks more than this many joules can.
const MOST: f32 = 40_000.0;

impl Collapse {
    /// Knocks out the pieces around a point, the closest first, for as long as the energy lasts.
    /// What stays within reach gets cracks, so the next hit there breaks more.
    pub fn burst(&mut self, at: Vector, blast: &Blast, events: &mut Vec<Event>) {
        // What flew here has often knocked the closest piece loose just before.
        let start = self.piece_within(at, blast.reach, |piece| self.standing(piece));
        if let Some(start) = start.filter(|_| blast.energy > 0.0) {
            self.crack_around(at, blast);
            self.repaint(start);
            let useful = blast.energy.min(MOST * self.holds(start));
            let (out, spare) = self.knocked_out(start, at, Vector::ZERO, useful);
            let mass: f32 = out.iter().map(|&i| self.structure.pieces[i].mass).sum();
            for group in self.open(&out, spare, events) {
                let body = self.pieces[group[0]].body;
                let weight = self.world.bodies[body].mass();
                let away = self.world.bodies[body].center_of_mass() - at;
                // A little up, or most of it would only drop.
                let way = (away.normalize_or(Vector::Y) + Vector::Y * 0.4).normalize_or(Vector::Y);
                self.push_rubble(body, way, blast.energy * weight / mass * CARRIED);
            }
        }
    }

    fn crack_around(&mut self, at: Vector, blast: &Blast) {
        for (bond, state) in self.structure.bonds.iter().zip(&mut self.bonds) {
            if state.broken {
                continue;
            }
            let [a, b] = [bond.a, bond.b].map(|i| self.structure.pieces[i].centre());
            let near = 1.0 - ((a + b) / 2.0).distance(at) / blast.reach;
            state.damage = state.damage.max((near * 2.0).min(1.0) * blast.cracks);
        }
    }

    /// Eats the standing pieces around a point, the middle first. They drop out where they are.
    pub fn eat(&mut self, at: Vector, radius: f32, seconds: f32, events: &mut Vec<Event>) {
        let near: Vec<(usize, f32)> = (0..self.pieces.len())
            .filter(|&i| self.standing(i) && self.structure.pieces[i].feet.is_empty())
            .filter_map(|i| {
                let far = self.structure.pieces[i].centre().distance(at) / radius;
                (far < 1.0).then_some((i, 1.0 - 0.7 * far))
            })
            .collect();
        for (piece, share) in near {
            if self.standing(piece) {
                self.heat(piece, share * seconds, Vector::ZERO, events);
            }
        }
    }
}
