//! What a thing that flies does to the place where it hits a house.

use rapier3d::prelude::*;

use super::{Collapse, KICK, MOST_SPEED, index, loosen};
use crate::Event;

/// Joules that break the bonds of one piece, for each unit of density and safety of its material.
/// A rock at full speed has 300 to 400: enough for wood and glass at once, for brick in two hits.
const TOUGHNESS: f32 = 0.24;
/// The damage reaches this many metres, for each cube root of a joule.
const REACH: f32 = 0.12;
/// Share of the energy that pushes what came loose, and the fastest it gets, in metres per second.
const PUSH: f32 = 0.25;
const FASTEST: f32 = 6.0;

impl Collapse {
    /// Breaks a house where something hits it, with `energy` in joules. Returns whether the piece
    /// that was hit came loose, so that the thing flies on through the hole.
    pub fn hit(
        &mut self,
        at: Vector,
        direction: Vector,
        energy: f32,
        events: &mut Vec<Event>,
    ) -> bool {
        let reach = REACH * libm::cbrtf(energy);
        let Some(target) = self.nearest_piece(at) else {
            return false;
        };
        let mut broken = Vec::new();
        let mut split = Vec::new();
        for i in 0..self.bonds.len() {
            let bond = self.structure.bonds[i];
            if self.bonds[i].broken {
                continue;
            }
            // The piece that was hit takes it all, and what is around it takes less with distance.
            let near = if bond.a == target || bond.b == target {
                1.0
            } else {
                let middle =
                    (self.position(bond.a).translation + self.position(bond.b).translation) / 2.0;
                (1.0 - middle.distance(at) / reach).max(0.0) * 0.5
            };
            if near <= 0.0 {
                continue;
            }
            let hold = |piece: usize| {
                let piece = &self.structure.pieces[piece];
                let material = &self.structure.materials[piece.material];
                material.density * material.safety * piece.soundness
            };
            let cost = TOUGHNESS * hold(bond.a).min(hold(bond.b));
            self.bonds[i].damage += near * energy / cost;
            if self.bonds[i].damage >= 1.0 {
                self.break_bond(i);
                broken.push(i);
                let body = self.pieces[bond.a].body;
                if body != self.base && !split.contains(&body) {
                    split.push(body);
                }
            }
        }
        self.report_cracks(&broken, events);
        self.release_loose(events);
        self.split(&split);
        self.check_support = true;
        let body = self.pieces[target].body;
        if body == self.base {
            return false;
        }
        self.push(body, direction, energy);
        self.pieces[target].group <= 2
    }

    fn nearest_piece(&self, at: Vector) -> Option<usize> {
        let (collider, _) = self.query().project_point(at, 0.5, true)?;
        usize::try_from(self.world.colliders[collider].user_data).ok()
    }

    fn push(&mut self, handle: RigidBodyHandle, direction: Vector, energy: f32) {
        let body = &mut self.world.bodies[handle];
        loosen(body);
        let speed = (2.0 * PUSH * energy / body.mass().max(1.0))
            .sqrt()
            .min(FASTEST);
        let velocity = body.linvel() + direction * speed;
        body.set_linvel(velocity.clamp_length_max(MOST_SPEED), true);
        let before = &mut self.before[index(handle)];
        before.kick = before.kick.max(KICK + speed);
        before.still = 0;
    }
}
