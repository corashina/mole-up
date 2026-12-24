//! Skeleton shared by every two-legged character, and the solver that turns a
//! readable [`Stance`] into joint movements.
//!
//! Feet and hands are placed first; legs stretch and elbows bend to reach them.
//! That is why feet stay planted and tools stay in the hand.

use super::{Joint, Turn};
use crate::shader::MAX_JOINTS;
use glam::{EulerRot, Mat3, Quat, Vec3, vec3};

pub const BODY: u8 = 1;
pub const HEAD: u8 = 2;
pub const LIDS: u8 = 3;
/// Arms and legs: left (+X) first, then right.
pub const ARM: [u8; 2] = [4, 6];
pub const FORE: [u8; 2] = [5, 7];
pub const LEG: [u8; 2] = [8, 10];
pub const FOOT: [u8; 2] = [9, 11];
pub const TOOL: u8 = 12;
/// Loose thing that swings: gown, blanket, hat, hair, rucksack, tank.
pub const SWAY: u8 = 13;
/// Brows, or a second loose thing: pan, nozzle, bobble.
pub const EXTRA: u8 = 14;
pub const MOUTH: u8 = 15;
/// The trunk above the middle and the legs below the knee. They only move by themselves while the
/// body is limp.
pub const CHEST: u8 = 16;
pub const SHIN: [u8; 2] = [17, 18];

/// `+1` for the character's left (index 0), `-1` for the right.
pub fn side(i: usize) -> f32 {
    if i == 0 { 1.0 } else { -1.0 }
}

/// Rest measurements in metres. Sided points are given for the left.
pub struct Rig {
    pub waist: Vec3,
    pub neck: Vec3,
    /// Midpoint between the eyes.
    pub eyes: Vec3,
    pub shoulder: Vec3,
    /// Shoulder to elbow, then elbow to the middle of the grip.
    pub arm: (f32, f32),
    pub hip: Vec3,
    pub ankle: f32,
    /// Height at which the leg enters the foot or boot.
    pub cuff: f32,
    /// How far the sole reaches in front of and behind the ankle.
    pub sole: (f32, f32),
    pub tool: Vec3,
    pub sway: (&'static str, u8, Vec3),
    pub extra: (&'static str, u8, Vec3),
    pub mouth: Vec3,
    /// Outer side of the ear, where the phone goes.
    pub ear: Vec3,
    /// Where a hand lies on top of the head or hat.
    pub crown: Vec3,
    /// How far from the middle a raised hand must stay, to clear a hat or a rucksack.
    pub clear: f32,
    /// How far in front of the shoulders hands must stay, to clear the belly.
    pub belly: f32,
    /// How far the back reaches behind the feet. They lie on it after a fall.
    pub back: f32,
}

pub fn sided(p: Vec3, i: usize) -> Vec3 {
    vec3(p.x * side(i), p.y, p.z)
}

impl Rig {
    pub fn elbow(&self, i: usize) -> Vec3 {
        sided(self.shoulder, i) - Vec3::Y * self.arm.0
    }
    pub fn grip(&self, i: usize) -> Vec3 {
        self.elbow(i) - Vec3::Y * self.arm.1
    }
    /// Where the trunk bends when the body is limp.
    pub fn middle(&self) -> Vec3 {
        self.waist.lerp(self.neck, 0.42)
    }
    /// Never inside a boot.
    pub fn knee(&self, i: usize) -> Vec3 {
        let half = (self.hip.y + self.ankle) / 2.0;
        sided(self.hip, i).with_y(half.max(self.cuff + 0.04))
    }
    pub fn foot(&self, i: usize) -> Vec3 {
        vec3(self.hip.x * side(i), self.ankle, self.hip.z)
    }

    pub fn joints(&self) -> Vec<Joint> {
        let j = |name, parent: u8, pivot| Joint {
            name,
            parent: Some(parent),
            pivot,
        };
        vec![
            Joint {
                name: "root",
                parent: None,
                pivot: Vec3::ZERO,
            },
            j("body", 0, self.waist),
            j("head", BODY, self.neck),
            j("eyelids", HEAD, self.eyes),
            j("arm_left", BODY, sided(self.shoulder, 0)),
            j("hand_left", BODY, self.elbow(0)),
            j("arm_right", BODY, sided(self.shoulder, 1)),
            j("hand_right", BODY, self.elbow(1)),
            j("leg_left", 0, sided(self.hip, 0)),
            j("foot_left", 0, self.foot(0)),
            j("leg_right", 0, sided(self.hip, 1)),
            j("foot_right", 0, self.foot(1)),
            j("tool", 0, self.tool),
            j(self.sway.0, self.sway.1, self.sway.2),
            j(self.extra.0, self.extra.1, self.extra.2),
            j("mouth", HEAD, self.mouth),
            j("chest", BODY, self.middle()),
            j("shin_left", LEG[0], self.knee(0)),
            j("shin_right", LEG[1], self.knee(1)),
        ]
    }
}

/// Where a hand goes.
#[derive(Clone, Copy)]
pub enum Hand {
    /// A point in body space, with the direction the index-finger side faces.
    Free { at: Vec3, grip: Vec3 },
    /// On the tool, in the tool's own axes from its pivot.
    Tool { at: Vec3, grip: Vec3 },
}

#[derive(Clone, Copy, Default)]
pub struct Step {
    pub at: Vec3,
    /// Toes down is positive.
    pub pitch: f32,
    /// Toes out is positive on either side.
    pub out: f32,
}

/// A whole-body pose in terms a person can read. Angles are radians as pitch
/// (forward), yaw (to the character's left), roll (to the right).
#[derive(Clone, Copy)]
pub struct Stance {
    pub shift: Vec3,
    pub lean: Vec3,
    /// Above 1 is taller and thinner.
    pub stretch: f32,
    pub head: Vec3,
    pub head_shift: Vec3,
    pub feet: [Step; 2],
    pub hands: [Hand; 2],
    /// Which way each elbow points, for the left side; mirrored for the right.
    pub elbows: [Vec3; 2],
    /// Tool pivot and rotation, in body space if the flag is set, else world.
    pub tool: (Vec3, Vec3, bool),
    /// 0 is the usual heavy-lidded look, 1 shut, negative wide open.
    pub lids: f32,
    pub mouth: Vec3,
    pub sway: Turn,
    pub extra: Turn,
}

pub fn euler(v: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, v.y, v.x, v.z)
}

/// Where a joint movement takes a point given in the rest pose.
pub fn moved(t: &Turn, pivot: Vec3, p: Vec3) -> Vec3 {
    pivot + t.shift + t.rot * (t.scale * (p - pivot))
}

fn unmoved(t: &Turn, pivot: Vec3, p: Vec3) -> Vec3 {
    pivot + (t.rot.inverse() * (p - pivot - t.shift)) / t.scale
}

/// Rotation that sends +Y to `y` and +Z as near as possible to `z`.
pub fn aim(y: Vec3, z: Vec3) -> Quat {
    let y = y.normalize_or(Vec3::Y);
    let z = (z - y * z.dot(y)).normalize_or(crate::mesh::frame(y).2);
    Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
}

/// Stretches a limb modelled straight down from `a0` to `b0` so that it spans
/// `a` to `b`, getting thinner as it gets longer.
pub fn span(a0: Vec3, b0: Vec3, a: Vec3, b: Vec3, front: Vec3) -> Turn {
    let k = ((a - b).length() / (a0 - b0).length()).clamp(0.3, 2.0);
    let w = k.powf(-0.4).clamp(0.85, 1.25);
    Turn {
        rot: aim(a - b, front),
        shift: a - a0,
        scale: vec3(w, k, w),
    }
}

pub fn solve(rig: &Rig, s: &Stance) -> [Turn; MAX_JOINTS] {
    let mut out = [Turn::default(); MAX_JOINTS];
    let w = s.stretch.powf(-0.5);
    let body = Turn {
        rot: euler(s.lean),
        shift: s.shift,
        scale: vec3(w, s.stretch, w),
    };
    out[BODY as usize] = body;
    // The head keeps more of its own shape than the belly does.
    let h = s.stretch.powf(-0.6);
    out[HEAD as usize] = Turn {
        rot: euler(s.head),
        shift: s.head_shift,
        scale: vec3(1.0 / w, h, 1.0 / w),
    };
    out[LIDS as usize].rot = Quat::from_rotation_x(s.lids.clamp(-0.55, 1.0) * 1.15);
    out[MOUTH as usize].scale = s.mouth;
    out[SWAY as usize] = s.sway;
    out[EXTRA as usize] = s.extra;

    let (at, turn, on_body) = s.tool;
    let mut tool = Turn {
        rot: euler(turn),
        shift: at - rig.tool,
        scale: Vec3::ONE,
    };
    if on_body {
        tool.shift = moved(&body, rig.waist, at) - rig.tool;
        tool.rot = body.rot * tool.rot;
    }
    out[TOOL as usize] = tool;

    for i in 0..2 {
        let step = s.feet[i];
        let rot = euler(vec3(step.pitch, step.out * side(i), 0.0));
        // Tipping a foot lifts its ankle so that toe and heel stay above ground.
        let tip = step.pitch.sin();
        let lift = (rig.sole.0 * tip).max(-rig.sole.1 * tip) + rig.ankle * (step.pitch.cos() - 1.0);
        let foot = Turn {
            rot,
            shift: step.at + Vec3::Y * lift,
            scale: Vec3::ONE,
        };
        out[FOOT[i] as usize] = foot;
        let hip0 = sided(rig.hip, i);
        let cuff0 = rig.foot(i).with_y(rig.cuff);
        let hip = moved(&body, rig.waist, hip0);
        let cuff = moved(&foot, rig.foot(i), cuff0);
        out[LEG[i] as usize] = span(
            hip0,
            cuff0,
            hip,
            cuff,
            Quat::from_rotation_y(step.out * side(i)) * Vec3::Z,
        );

        let (target, grip) = match s.hands[i] {
            Hand::Free { at, grip } => (at, grip),
            Hand::Tool { at, grip } => {
                let p = rig.tool + tool.shift + tool.rot * at;
                (
                    unmoved(&body, rig.waist, p),
                    body.rot.inverse() * (tool.rot * grip),
                )
            }
        };
        let (a, f) = reach(rig, i, target, grip, sided(s.elbows[i], i));
        out[ARM[i] as usize] = a;
        out[FORE[i] as usize] = f;
    }
    out
}

/// Bends one arm so that the hand arrives at `target`; long reaches stretch.
fn reach(rig: &Rig, i: usize, target: Vec3, grip: Vec3, pole: Vec3) -> (Turn, Turn) {
    let start = sided(rig.shoulder, i);
    let (l1, l2) = rig.arm;
    let v = target - start;
    let full = 0.985 * (l1 + l2);
    let k = (v.length() / full).clamp(1.0, 1.5);
    let (l1k, l2k) = (l1 * k, l2 * k);
    let d = v.length().clamp((l1k - l2k).abs() + 0.1 * l1k, full * k);
    let dir = v.normalize_or(Vec3::NEG_Y);
    let bend = (pole - dir * pole.dot(dir)).normalize_or(Vec3::NEG_Z);
    let c = ((l1k * l1k + d * d - l2k * l2k) / (2.0 * l1k * d)).clamp(-1.0, 1.0);
    let elbow = start + (dir * c + bend * (1.0 - c * c).sqrt()) * l1k;
    let hand = start + dir * d;
    let arm = Turn {
        rot: aim(start - elbow, -bend),
        shift: Vec3::ZERO,
        scale: vec3(1.0, k, 1.0),
    };
    let fore = Turn {
        rot: aim(elbow - hand, grip),
        shift: elbow - rig.elbow(i),
        scale: vec3(1.0, k, 1.0),
    };
    (arm, fore)
}
