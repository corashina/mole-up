//! A laser cuts pieces out of a house, one after the other.

use rapier3d::prelude::*;

use super::Collapse;
use crate::{Event, STEP};

/// Seconds that the beam needs for a piece with weak joints, and more for each joule that would
/// knock it out.
const QUICKEST: f32 = 0.05;
const HARDER: f32 = 0.0001;
/// The beam touches a piece this close to its end, in metres. It can also end on the lawn or at a
/// shield.
const TOUCH: f32 = 0.2;
/// Pieces beside the beam, with their middle this close to it in metres, get this share of its heat.
const BESIDE: f32 = 0.7;
const SPREAD: f32 = 0.6;
/// Speed of a cut piece out of the wall, in metres per second.
const FALLS_OUT: f32 = 1.2;

impl Collapse {
    /// Heats the house at `at` for one step. After a moment the joints of a piece give way and it
    /// falls out, along `direction`.
    pub fn burn(&mut self, at: Vector, direction: Vector, events: &mut Vec<Event>) {
        let Some(start) = self.piece_within(at, TOUCH, |i| self.standing(i)) else {
            return;
        };
        let mut hot = vec![(start, 1.0)];
        for link in self.links(start) {
            let piece = &self.structure.pieces[link.other];
            let near = piece.centre().distance(at) < BESIDE;
            let burns = piece.feet.is_empty() && self.standing(link.other);
            if link.stiffness > 0.0 && near && burns {
                hot.push((link.other, SPREAD));
            }
        }
        for (piece, share) in hot {
            self.heat(piece, share * STEP, direction, events);
        }
    }

    /// Heats one piece for as long as a beam would need `time` seconds.
    pub(super) fn heat(
        &mut self,
        piece: usize,
        time: f32,
        direction: Vector,
        events: &mut Vec<Event>,
    ) {
        let links = self.links(piece).iter();
        let joints: Vec<usize> = links
            .filter(|link| link.stiffness > 0.0)
            .map(|link| link.bond)
            .collect();
        self.repaint(piece);
        let seconds = QUICKEST + HARDER * self.cost_when_whole(piece);
        let mut cut = true;
        for &joint in &joints {
            // The damage makes a piece look cracked, and it stays when the beam moves on.
            let damage = &mut self.bonds[joint].damage;
            *damage += time / seconds;
            cut &= *damage >= 1.0;
            *damage = damage.min(0.99);
        }
        if !cut {
            return;
        }
        for &joint in &joints {
            self.break_bond(joint);
        }
        self.report_cracks(&joints, events);
        self.let_go(&[piece], events);
        let body = &mut self.world.bodies[self.pieces[piece].body];
        body.set_linvel(body.linvel() + direction * FALLS_OUT, true);
        self.check_support = true;
    }
}
