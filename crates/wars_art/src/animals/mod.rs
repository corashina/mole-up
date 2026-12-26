//! Animals that somebody sends over the fence. They face +Z like the people and use the same
//! joints, but cost much less, because several of them are out at once.

mod bees;
mod gait;
mod goat;
mod mole;

pub(crate) use bees::bee;
pub use mole::{HILL, hill};

use crate::ao;
use crate::characters::{Joint, Turn, assemble, between, dog};
use crate::mesh::Mesh;
use crate::shader::MAX_JOINTS;
use crate::tools::repair::PLANK;
use glam::{Mat4, Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimalKind {
    /// Looks out of its hill, down to the chest. The origin is the middle of the hill on the lawn.
    Mole,
    Dog,
    Goat,
    /// One swarm, 1.5 m across. The origin is its middle.
    Bees,
}

impl AnimalKind {
    pub const ALL: [Self; 4] = [Self::Mole, Self::Dog, Self::Goat, Self::Bees];
}

/// What an animal does. `t` counts the seconds since it began. All of them repeat, except
/// [`AnimalAction::Jump`] and [`AnimalAction::Startled`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimalAction {
    Idle,
    Walk,
    Run,
    /// Over the fence. The game moves the animal up and down, and this turns its legs and its nose.
    /// Takes [`JUMP_SECONDS`].
    Jump,
    /// The dog sniffs, and the goat pulls at a wall in front of it and chews.
    Eat,
    Dig,
    /// The mole comes out of its hill and looks about. The others prick up their ears.
    Peek,
    /// Jumps on the spot with wide eyes for [`STARTLED_SECONDS`]. The mole dives into its hill and
    /// stays there.
    Startled,
}

/// How long a jump looks right.
pub const JUMP_SECONDS: f32 = 0.7;
/// After that it is time to run.
pub const STARTLED_SECONDS: f32 = 0.6;

/// The model of an animal at rest. `info[1]` of a vertex is its joint.
#[inline(never)]
pub fn mesh(kind: AnimalKind) -> Mesh {
    match kind {
        AnimalKind::Mole => mole::mesh(),
        AnimalKind::Dog => dog::mesh(),
        AnimalKind::Goat => goat::mesh(),
        AnimalKind::Bees => bees::mesh(),
    }
}

/// The joints of an animal. Cheap to make.
pub struct Animal {
    pub kind: AnimalKind,
    joints: Vec<Joint>,
}

impl Animal {
    pub fn new(kind: AnimalKind) -> Self {
        let joints = match kind {
            AnimalKind::Mole => mole::joints(),
            AnimalKind::Dog => dog::joints(),
            AnimalKind::Goat => dog::skeleton(&goat::GOAT),
            AnimalKind::Bees => bees::joints(),
        };
        Self { kind, joints }
    }

    /// The joints on the way from one action to another. `k` runs from 0 to 1.
    pub fn pose_between(
        &self,
        from: (AnimalAction, f32),
        to: (AnimalAction, f32),
        k: f32,
        root: Mat4,
    ) -> [Mat4; MAX_JOINTS] {
        let [a, b] = [from, to].map(|(action, t)| turns(self.kind, action, t));
        assemble(&self.joints, &between(&a, &b, k), root)
    }

    pub fn pose(&self, action: AnimalAction, t: f32, root: Mat4) -> [Mat4; MAX_JOINTS] {
        assemble(&self.joints, &turns(self.kind, action, t), root)
    }

    /// Where the middle of a thing in the mouth goes, from the matrices of [`Self::pose`]. A plank
    /// along X sticks out on both sides.
    pub fn in_mouth(&self, joints: &[Mat4; MAX_JOINTS]) -> Option<Mat4> {
        let at = match self.kind {
            AnimalKind::Dog => Vec3::new(0.0, 0.715, 0.70),
            AnimalKind::Goat => goat::MOUTH,
            _ => return None,
        };
        let flat = Quat::from_rotation_x(1.35);
        let grip = Mat4::from_rotation_translation(flat, at + Vec3::Y * PLANK.z * 0.5);
        Some(joints[2] * grip)
    }
}

/// Radius of a ball around the origin that holds every pose.
pub const RADIUS: f32 = 1.8;

fn turns(kind: AnimalKind, action: AnimalAction, t: f32) -> [Turn; MAX_JOINTS] {
    match kind {
        AnimalKind::Mole => mole::turns(action, t),
        AnimalKind::Bees => bees::turns(action, t),
        AnimalKind::Dog => dog::turned(&gait::dog(action, t)),
        AnimalKind::Goat => dog::solve(&goat::GOAT, &gait::goat(action, t)),
    }
}

/// The small shades between the parts of an animal.
fn shade(m: &mut Mesh) {
    ao::bake(m, 0.05, 0.3, 0.5);
}
