//! Sorts the thousands of contacts of a collapse into what is worth hearing.

use std::collections::HashMap;

use wars_audio::Material;
use wars_sim::{STEP, Vector};

/// The director plays only a few hits at once, so it never needs more than this per step.
const HITS_PER_STEP: usize = 12;
/// Anything that presses on the same spot again within this many steps is lying there, or still
/// settling, and is not a new hit.
const REST_STEPS: u32 = 20;
/// Softer hits, in joules, are rubble that settles. Hundreds of pieces do that for a long time.
const SOFTEST: f32 = 20.0;
/// Side of a "same spot" in metres. Something that falls crosses it in a few steps.
const SPOT: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub at: Vector,
    pub material: Material,
    pub energy: f32,
}

/// The hits of one step.
#[derive(Debug, Default)]
pub struct Hits {
    step: u32,
    /// When something last pressed on each spot.
    pressed: HashMap<[i32; 3], u32>,
    fresh: Vec<Hit>,
}

impl Hits {
    pub fn start_step(&mut self) {
        self.step += 1;
        self.fresh.clear();
        if self.step.is_multiple_of(120) {
            let step = self.step;
            self.pressed.retain(|_, last| step - *last <= REST_STEPS);
        }
    }

    pub fn add(&mut self, at: Vector, material: Material, energy: f32) {
        if !at.is_finite() || !energy.is_finite() {
            return;
        }
        let spot = [at.x, at.y, at.z].map(|v| (v / SPOT).round() as i32);
        let last = self.pressed.insert(spot, self.step);
        // Several pieces that hit one spot in the same step are one hit.
        let new = last.is_none_or(|last| self.step - last > REST_STEPS);
        if new && energy >= SOFTEST {
            self.fresh.push(Hit {
                at,
                material,
                energy,
            });
        }
    }

    /// The hardest new hits, hardest first, so that they win the few voices there are.
    pub fn hardest(&mut self) -> &[Hit] {
        self.fresh.sort_by(|a, b| b.energy.total_cmp(&a.energy));
        &self.fresh[..self.fresh.len().min(HITS_PER_STEP)]
    }
}

/// Follows whether one house is coming down. Neither the number of moving bodies nor the strain
/// says so by itself: rubble can stay awake long after everything is over.
#[derive(Debug, Default)]
pub struct Falling {
    down: f32,
    /// Share of the house that let go lately. Fades within about a second.
    lately: f32,
    /// Share that reached the ground lately. Fades faster.
    landed: f32,
    /// Seconds until it counts as over, if nothing more comes down.
    left: f32,
    /// The biggest sound already played for the present fall.
    played: f32,
}

/// When this share of the house lets go or lands at about the same time, it is coming down:
/// the warnings stop and the collapse music starts. A porch alone is not enough.
const LETS_GO: f32 = 0.15;
const LANDS: f32 = 0.05;
const HOLD_SECONDS: f32 = 2.5;

impl Falling {
    pub fn step(&mut self, down: f32) {
        self.lately *= 1.0 - STEP;
        let more = down - self.down;
        self.down = down;
        self.landed = self.landed * (1.0 - 3.0 * STEP) + more.max(0.0);
        if self.landed >= LANDS || (self.left > 0.0 && more > 0.001) {
            self.left = HOLD_SECONDS;
        }
        self.left = (self.left - STEP).max(0.0);
        self.played *= 1.0 - STEP;
    }

    /// A section let go. Returns how big the fall is by now, if that deserves a sound: a big
    /// house comes apart in dozens of sections, which are one collapse and not dozens.
    pub fn fell(&mut self, share: f32) -> Option<f32> {
        self.lately += share.clamp(0.0, 1.0);
        if self.lately >= LETS_GO {
            self.left = HOLD_SECONDS;
        }
        let size = self.lately.min(1.0);
        let louder = size > 0.01 && size > self.played * 1.5;
        if louder {
            self.played = size;
        }
        louder.then_some(size)
    }

    pub fn is_falling(&self) -> bool {
        self.left > 0.0
    }
}
