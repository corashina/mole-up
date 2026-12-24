//! Fallen walls crumble. A piece comes down whole, and once it lies still it breaks up into a small
//! lump. So the rubble of the front does not hide the back of the house, and things fly over it.

use rapier3d::prelude::*;

use super::{Collapse, STILL_STEPS, index, loosen};
use crate::{Event, STEP};

/// Rubble that lies for this many steps crumbles. What never comes to rest does so this many steps
/// after it fell.
const LIES: u16 = STILL_STEPS;
const OLDEST: u16 = 300;
/// The longest side of a lump, in metres, and the least and most of its old size that it keeps.
const LUMP: f32 = 0.5;
const KEEPS: [f32; 2] = [0.3, 0.6];
/// Seconds in which a piece shrinks for the eye. Its body does so at once.
const SHRINKS: f32 = 0.6;
/// Pieces that may crumble in one step. This spreads the work over several frames.
const PIECES_PER_STEP: usize = 12;

impl Collapse {
    /// Turns what has come down into low rubble, a few pieces in each step.
    pub(super) fn crumble(&mut self, events: &mut Vec<Event>) {
        self.shrink_wrecks();
        for piece in &mut self.pieces {
            if piece.size > piece.lump {
                let step = (1.0 - piece.lump) * STEP / SHRINKS;
                piece.size = (piece.size - step).max(piece.lump);
            }
        }
        if self.crowded {
            return;
        }
        let mut fallen = Vec::new();
        for i in 0..self.pieces.len() {
            if self.whole_rubble(i) && !fallen.contains(&self.pieces[i].body) {
                let body = self.pieces[i].body;
                if self.lies(body) {
                    fallen.push(body);
                }
            }
        }
        // The oldest first, so that every piece gets its turn.
        fallen.sort_by_key(|body| std::cmp::Reverse(self.before[index(*body)].age));
        let mut left = PIECES_PER_STEP;
        for body in fallen {
            if left == 0 {
                break;
            }
            let pieces: Vec<usize> = (0..self.pieces.len())
                .filter(|&i| self.pieces[i].body == body)
                .collect();
            // A large chunk takes a step of its own.
            left = left.saturating_sub(pieces.len());
            self.crumble_body(body, &pieces, events);
        }
    }

    /// Whether a piece has fallen and still has its full size.
    fn whole_rubble(&self, i: usize) -> bool {
        !self.standing(i) && self.pieces[i].lump == 1.0
    }

    fn lies(&self, body: RigidBodyHandle) -> bool {
        let before = &self.before[index(body)];
        let body = &self.world.bodies[body];
        body.is_fixed() || body.is_sleeping() || before.still >= LIES || before.age >= OLDEST
    }

    fn crumble_body(&mut self, body: RigidBodyHandle, pieces: &[usize], events: &mut Vec<Event>) {
        let middle = pieces.iter().map(|&i| self.position(i).translation);
        events.push(Event::Crumbled {
            at: middle.sum::<Vector>() / pieces.len() as f32,
            material: self.structure.pieces[pieces[0]].material,
            count: pieces.len() as u32,
        });
        for &i in pieces {
            let half = self.structure.pieces[i].half;
            let lump = (LUMP / 2.0 / half.max_element()).clamp(KEEPS[0], KEEPS[1]);
            self.resize(i, lump);
            self.let_go_of_rubble(i);
        }
        loosen(&mut self.world.bodies[body]);
        self.before[index(body)].still = 0;
        self.split(&[body]);
    }

    /// Gives the body of a piece a share of its full size, and as much less weight.
    pub(super) fn resize(&mut self, i: usize, size: f32) {
        let piece = &self.structure.pieces[i];
        let half = piece.half * size;
        let mass = piece.mass * size * size * size;
        let collider = &mut self.world.colliders[self.pieces[i].collider];
        collider.set_shape(SharedShape::cuboid(half.x, half.y, half.z));
        collider.set_mass(mass);
        collider.set_contact_force_event_threshold(6.0 * mass);
        self.pieces[i].lump = size;
    }

    /// Whether a piece is low rubble, which stops nothing that flies.
    pub(super) fn crumbled(&self, i: usize) -> bool {
        self.pieces[i].lump < 1.0
    }

    /// How large a piece looks, as a share of its full size.
    pub fn size(&self, i: usize) -> f32 {
        self.pieces[i].size
    }
}
