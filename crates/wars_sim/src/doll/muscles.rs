//! What somebody does with arms and legs while they fall. It is weak, so gravity and walls win.

use rapier3d::math::Vector;

use super::bone::{bend, turn, vector};
use super::build::{Limb, sided};
use super::{Doll, PIECE, whole, wobble};

/// How much turning in the joints is lost in a second.
pub(super) const STIFF: f32 = 7.0;
/// How strong muscles are: for a body that was just hit and stands, in the air, and lying.
const STANDS: f32 = 160.0;
const FLIES: f32 = 130.0;
const LIES: f32 = 5.0;
/// For this many seconds after a hit they still try to stand.
const SHOCKED: f32 = 0.16;
/// Seconds before the ground in which they stretch out their arms and pull in their head.
const BRACES: f32 = 0.38;
/// Turns of the arms and of the legs in the air, in radians per second.
const FLAIL: f32 = 13.0;
const PEDAL: f32 = 10.0;

/// The joints of the limbs, by their number for the left side.
const SPINE: usize = 0;
const NECK: usize = 1;
const SHOULDER: usize = 2;
const ELBOW: usize = 4;
const HIP: usize = 6;
const KNEE: usize = 8;

const fn v(x: f32, y: f32, z: f32) -> Vector {
    Vector::new(x, y, z)
}

impl Doll {
    /// Pulls every joint a little towards where they want it.
    pub(super) fn tense(&mut self) {
        let (strength, wanted) = self.wants();
        let share = strength * PIECE * PIECE;
        for ((joint, wanted), bends) in self.joints.iter().zip(wanted).zip(&self.bends) {
            // The way through the reach of the joint, and not the shortest one.
            let now = whole(self.bent(joint), *bends);
            let next = turn(now + (wanted - now) * share);
            let to = self.bones[joint.parent].turn * next;
            let by = vector(to * self.bones[joint.child].turn.inverse());
            bend(&mut self.bones, [joint.parent, joint.child], by);
        }
    }

    /// How strong the muscles are, and how each joint should be bent.
    fn wants(&self) -> (f32, [Vector; 12]) {
        let mood = &self.mood;
        let mut all = [Vector::ZERO; 12];
        if mood.since < SHOCKED {
            return (STANDS, all);
        }
        // Which side of the body looks down.
        let chest = &self.bones[Limb::Chest as usize];
        let ahead = chest.turn * Vector::Z;
        if mood.airborne < 0.06 {
            // Dizzy: the head rolls, and now and then an arm or a leg twitches.
            let slow = libm::sinf(mood.since * 3.1 + self.seed);
            all[NECK] = v(0.1, 0.5 * slow, 0.0);
            for side in 0..2 {
                let one = side as f32;
                let twitch = wobble(self.seed, one + (mood.since * 2.5).floor()).max(0.0);
                all[SHOULDER + side] = sided(v(-0.3 * twitch, 0.0, 0.7), side + 2);
                all[ELBOW + side] = v(-0.4 - 0.5 * twitch, 0.0, 0.0);
                all[HIP + side] = sided(v(-0.15 - 0.4 * twitch, 0.0, 0.25), side + 2);
                all[KNEE + side] = v(0.3 + 0.6 * twitch, 0.0, 0.0);
            }
            return (LIES, all);
        }
        let lands_in = mood.height / mood.falling.max(0.1);
        if mood.falling > 1.0 && lands_in < BRACES {
            // Arms towards the ground, and the chin away from it.
            let down = -ahead.y;
            let arms = if down > -0.3 { -1.5 } else { 0.8 };
            all[SPINE] = v(0.35, 0.0, 0.0);
            all[NECK] = v(if down > 0.0 { -0.45 } else { 0.55 }, 0.0, 0.0);
            for side in 0..2 {
                all[SHOULDER + side] = sided(v(arms, 0.0, 0.45), side + 2);
                all[ELBOW + side] = v(-0.5, 0.0, 0.0);
                all[HIP + side] = v(-0.7, 0.0, 0.0);
                all[KNEE + side] = v(0.9, 0.0, 0.0);
            }
            return (FLIES, all);
        }
        // Arms go round and legs run on in the air. A short fall leaves no time for that.
        let t = mood.since;
        all[SPINE] = v(-0.15, 0.25 * libm::sinf(t * PEDAL), 0.0);
        all[NECK] = v(-0.2, 0.0, 0.0);
        for side in 0..2 {
            let turn = t * FLAIL + self.seed + side as f32 * 2.4;
            let (sin, cos) = libm::sincosf(turn);
            all[SHOULDER + side] = sided(v(-0.9 + 0.9 * sin, 0.0, 1.35 + 0.5 * cos), side + 2);
            all[ELBOW + side] = v(-0.7 - 0.5 * cos, 0.0, 0.0);
            let step = libm::sinf(t * PEDAL + side as f32 * std::f32::consts::PI);
            all[HIP + side] = sided(v(-0.6 + 0.7 * step, 0.0, 0.15), side + 2);
            all[KNEE + side] = v(0.9 - 0.5 * step, 0.0, 0.0);
        }
        (FLIES, all)
    }
}
