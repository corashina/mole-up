//! Limp bodies. While somebody is thrown about, the simulation moves the parts of their body, and
//! no action does.

use super::rig::{
    ARM, BODY, CHEST, EXTRA, FOOT, FORE, HEAD, LEG, LIDS, MOUTH, Rig, SHIN, SWAY, TOOL,
};
use super::{Character, Kind, motion};
use crate::shader::MAX_JOINTS;
use glam::{Mat4, Quat, Vec3, vec3};

/// Parts of a limp body.
pub const PARTS: usize = 13;
/// The joint that each part moves, in the order of `wars_sim::Limb`.
const JOINT: [u8; PARTS] = [
    BODY, CHEST, HEAD, ARM[0], ARM[1], FORE[0], FORE[1], LEG[0], LEG[1], SHIN[0], SHIN[1], FOOT[0],
    FOOT[1],
];
/// Boots that reach this far above the ankle do not bend there, in metres.
const HIGH_BOOT: f32 = 0.15;

/// A limp body in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limp {
    /// Each part moves the model from its rest pose, in which it stands at the origin: first a turn
    /// about the origin and then a way. Belly, chest, head, and then left and right arm, hand,
    /// thigh, shin and foot. Turns are x, y, z, w.
    pub parts: [([f32; 3], [f32; 4]); PARTS],
    /// 1 shuts the eyes, and below 0 they are wide open.
    pub lids: f32,
    /// How far the mouth opens. 1 is as usual.
    pub mouth: f32,
}

/// Measurements that the simulation needs for a limp body, in metres. Points are those of the left
/// side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    /// Where belly and chest meet.
    pub waist: f32,
    pub neck: Vec3,
    pub head: Vec3,
    /// Radius of the head.
    pub skull: f32,
    pub shoulder: Vec3,
    pub arm: [f32; 2],
    pub hip: Vec3,
    pub knee: f32,
    pub ankle: f32,
    /// How far the sole reaches in front of the ankle and behind it.
    pub sole: [f32; 2],
    /// How thick belly and chest are, as radii.
    pub girth: [f32; 2],
}

/// The measurements of somebody on two legs. The dog has none.
pub fn measures(kind: Kind) -> Option<Measures> {
    let rig = motion::rig(kind)?;
    // Without gowns and rucksacks, and some softness for the ground.
    let thick = (rig.back.min(rig.belly) * 0.85).clamp(0.14, 0.33);
    Some(Measures {
        waist: rig.middle().y,
        neck: rig.neck,
        head: vec3(0.0, rig.ear.y + 0.01, rig.ear.z + 0.015),
        skull: (rig.ear.x * 0.85).clamp(0.14, 0.23),
        shoulder: rig.shoulder,
        arm: [rig.arm.0, rig.arm.1],
        hip: rig.hip,
        knee: rig.knee(0).y,
        ankle: rig.ankle,
        sole: [rig.sole.0, rig.sole.1],
        girth: [thick, thick * 0.88],
    })
}

/// Gives the upper half of the trunk and the lower half of the legs their own joints.
pub(super) fn split(character: &mut Character, rig: &Rig) {
    let (middle, knee) = (rig.middle().y, rig.knee(0).y);
    for v in &mut character.mesh.vertices {
        let joint = &mut v.info[1];
        let y = v.pos[1];
        if *joint == BODY && y > middle {
            *joint = CHEST;
        } else if let Some(i) = LEG.iter().position(|leg| leg == joint)
            && y < knee
        {
            *joint = SHIN[i];
        }
    }
}

impl Character {
    /// Whether a loose thing on the trunk goes with the chest. A skirt goes with the belly.
    fn on_chest(&self, joint: u8) -> bool {
        let all = self.mesh.vertices.iter().filter(|v| v.info[1] == joint);
        let (sum, count) = all.fold((0.0, 0.0), |(sum, n), v| (sum + v.pos[1], n + 1.0));
        sum > self.joints[CHEST as usize].pivot.y * count
    }

    /// Joint matrices for the shader, for a limp body.
    pub fn limp(&self, limp: &Limp) -> [Mat4; MAX_JOINTS] {
        let part = |(at, turn): ([f32; 3], [f32; 4])| {
            Mat4::from_rotation_translation(Quat::from_array(turn), at.into())
        };
        let mut out = [part(limp.parts[0]); MAX_JOINTS];
        for (joint, pose) in JOINT.into_iter().zip(limp.parts) {
            out[joint as usize] = part(pose);
        }
        if self.kind == Kind::Dog {
            return out;
        }
        for (shin, foot) in SHIN.into_iter().zip(FOOT) {
            if self.high_boots {
                out[foot as usize] = out[shin as usize];
            }
        }
        out[TOOL as usize] = out[FORE[1] as usize];
        for joint in [SWAY, EXTRA] {
            let parent = self.joints[joint as usize].parent.unwrap_or(BODY);
            let parent = if parent == BODY && self.on_chest(joint) {
                CHEST
            } else {
                parent
            };
            out[joint as usize] = out[parent as usize];
        }
        let head = out[HEAD as usize];
        let around = |joint: u8, turn: Mat4| {
            let pivot = self.joints[joint as usize].pivot;
            head * Mat4::from_translation(pivot) * turn * Mat4::from_translation(-pivot)
        };
        let lids = Quat::from_rotation_x(limp.lids.clamp(-0.55, 1.0) * 1.15);
        out[LIDS as usize] = around(LIDS, Mat4::from_quat(lids));
        let open = vec3(1.0, limp.mouth, 1.0);
        out[MOUTH as usize] = around(MOUTH, Mat4::from_scale(open));
        out
    }

    /// On the way from one set of matrices to another, for the moment in which a body goes limp or
    /// is up again. Every joint takes the short way.
    pub fn mix(
        &self,
        a: &[Mat4; MAX_JOINTS],
        b: &[Mat4; MAX_JOINTS],
        k: f32,
    ) -> [Mat4; MAX_JOINTS] {
        let mut out = *b;
        for (i, joint) in self.joints.iter().enumerate() {
            let [a, b] = [a[i], b[i]].map(|m| {
                let (scale, turn, _) = m.to_scale_rotation_translation();
                (scale, turn, m.transform_point3(joint.pivot))
            });
            let turn = a.1.slerp(b.1, k);
            out[i] =
                Mat4::from_scale_rotation_translation(a.0.lerp(b.0, k), turn, a.2.lerp(b.2, k))
                    * Mat4::from_translation(-joint.pivot);
        }
        out
    }
}

pub(super) fn high_boots(rig: &Rig) -> bool {
    rig.cuff > rig.ankle + HIGH_BOOT
}
