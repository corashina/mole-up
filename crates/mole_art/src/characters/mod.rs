//! Residents, guards and the mole's own paws, with code-driven poses.
//!
//! Characters are rigid parts on joints: no skinning, one draw call each. Round
//! shapes overlap at every joint so that no turn opens a gap.

mod dog;
mod motion;
mod paws;
mod people;
mod rig;
mod shape;

use crate::mesh::Mesh;
use crate::shader::MAX_JOINTS;
use glam::{Affine3A, Mat4, Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Homeowner,
    Dog,
    Gardener,
    PestController,
    ResidentTall,
    ResidentSmall,
    /// First-person paws. The origin is the camera, looking along -Z.
    MolePaws,
}

/// What a character is doing. Poses loop; `t` is seconds since it began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Idle,
    Walk,
    /// Heard something: leans, looks about.
    Alert,
    /// The kind's own move: stomp and shovel, sniff and dig, hose, scan, claw.
    Work,
    /// Residents and guards fleeing, arms up.
    Panic,
}

/// One joint. Parents always come before their children.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    pub name: &'static str,
    /// `None` for joint 0, the root.
    pub parent: Option<u8>,
    /// Pivot in model space, standing in the rest pose.
    pub pivot: Vec3,
}

/// Movement of a joint relative to its rest pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub rot: Quat,
    pub shift: Vec3,
    pub scale: Vec3,
}

impl Default for Turn {
    fn default() -> Self {
        Self {
            rot: Quat::IDENTITY,
            shift: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Character {
    pub kind: Kind,
    /// Vertices are in model space in the rest pose; `info[1]` is the joint.
    pub mesh: Mesh,
    pub joints: Vec<Joint>,
}

impl Character {
    /// Joint matrices for the shader, placed in the world by `root`.
    pub fn pose(&self, action: Action, t: f32, root: Mat4) -> [Mat4; MAX_JOINTS] {
        let turns = turns(self.kind, action, t);
        let mut out = [root; MAX_JOINTS];
        for (i, j) in self.joints.iter().enumerate() {
            let u = turns[i];
            let local = Affine3A::from_translation(j.pivot + u.shift)
                * Affine3A::from_scale_rotation_translation(u.scale, u.rot, Vec3::ZERO)
                * Affine3A::from_translation(-j.pivot);
            out[i] = j.parent.map_or(root, |p| out[p as usize]) * Mat4::from(local);
        }
        out
    }
}

/// Builds a character in its rest pose, standing on `y = 0`.
pub fn build(kind: Kind) -> Character {
    let (mesh, joints) = match kind {
        Kind::Homeowner => (people::homeowner(), people::HOMEOWNER.joints()),
        Kind::Dog => (dog::mesh(), dog::joints()),
        Kind::Gardener => (people::gardener(), people::GARDENER.joints()),
        Kind::PestController => (people::pest_controller(), people::PEST.joints()),
        Kind::ResidentTall => (people::resident_tall(), people::TALL.joints()),
        Kind::ResidentSmall => (people::resident_small(), people::SMALL.joints()),
        Kind::MolePaws => (paws::mesh(), paws::joints()),
    };
    Character { kind, mesh, joints }
}

fn turns(kind: Kind, action: Action, t: f32) -> [Turn; MAX_JOINTS] {
    match kind {
        Kind::Dog => dog::turns(action, t),
        Kind::MolePaws => paws::turns(action, t),
        _ => motion::person(kind, action, t),
    }
}

#[cfg(test)]
mod tests;
