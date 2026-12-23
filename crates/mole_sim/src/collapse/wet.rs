//! Water from a hose makes walls soft for a time, so that the next hit breaks more.

use rapier3d::math::Vector;

use super::Collapse;
use crate::STEP;

/// Share of its toughness that a wet piece keeps against hits.
const SOFT: f32 = 0.2;

impl Collapse {
    /// Wets the standing pieces around a point. They stay soft for `seconds`.
    pub fn soak(&mut self, at: Vector, radius: f32, seconds: f32) {
        self.wet.resize(self.pieces.len(), 0.0);
        for i in 0..self.pieces.len() {
            let near = self.structure.pieces[i].centre().distance(at) < radius;
            if near && self.standing(i) {
                self.wet[i] = self.wet[i].max(seconds);
            }
        }
    }

    /// Lets the walls dry.
    pub(super) fn dry(&mut self) {
        let mut any = false;
        for left in &mut self.wet {
            *left = (*left - STEP).max(0.0);
            any |= *left > 0.0;
        }
        if !any {
            self.wet.clear();
        }
    }

    /// Seconds until a piece is dry again.
    pub fn wet(&self, piece: usize) -> f32 {
        self.wet.get(piece).copied().unwrap_or(0.0)
    }

    /// Share of its toughness that a piece has now.
    pub(super) fn firmness(&self, piece: usize) -> f32 {
        if self.wet(piece) > 0.0 { SOFT } else { 1.0 }
    }
}
