//! Animals that somebody sends over the fence. They face +Z like the people and use the same
//! joints, but cost much less, because several of them are out at once.

mod bees;
mod gait;
mod goat;
mod mole;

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

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [(AnimalKind, usize); 4] = [
        (AnimalKind::Mole, 1_750),
        (AnimalKind::Dog, 4_000),
        (AnimalKind::Goat, 1_700),
        (AnimalKind::Bees, 1_100),
    ];
    const ACTIONS: [AnimalAction; 8] = [
        AnimalAction::Idle,
        AnimalAction::Walk,
        AnimalAction::Run,
        AnimalAction::Jump,
        AnimalAction::Eat,
        AnimalAction::Dig,
        AnimalAction::Peek,
        AnimalAction::Startled,
    ];

    #[test]
    fn animals_stay_small_and_inside_their_ball() {
        for (kind, most) in KINDS {
            let (a, mesh) = (Animal::new(kind), mesh(kind));
            println!("{kind:?}: {}", mesh.triangle_count());
            assert!(mesh.triangle_count() <= most, "{kind:?}");
            for action in ACTIONS {
                for i in 0..60 {
                    let pose = a.pose(action, i as f32 * 0.07, Mat4::IDENTITY);
                    for v in &mesh.vertices {
                        let p = pose[v.info[1] as usize].transform_point3(v.position());
                        assert!(p.length() < RADIUS, "{kind:?} {action:?}: {p}");
                    }
                }
            }
        }
    }

    #[test]
    fn hooves_and_paws_stay_above_the_lawn() {
        for kind in [AnimalKind::Dog, AnimalKind::Goat] {
            let (a, mesh) = (Animal::new(kind), mesh(kind));
            for action in ACTIONS {
                for i in 0..40 {
                    let pose = a.pose(action, i as f32 * 0.05, Mat4::IDENTITY);
                    let low = mesh
                        .vertices
                        .iter()
                        .map(|v| pose[v.info[1] as usize].transform_point3(v.position()).y);
                    let low = low.fold(f32::MAX, f32::min);
                    assert!(low > -0.06, "{kind:?} {action:?}: {low}");
                }
            }
        }
    }

    #[test]
    fn a_startled_mole_hides_and_a_curious_one_shows() {
        let (a, mesh) = (Animal::new(AnimalKind::Mole), mole::mesh());
        let top = |action, t| {
            let pose = a.pose(action, t, Mat4::IDENTITY);
            let high = mesh
                .vertices
                .iter()
                .map(|v| pose[v.info[1] as usize].transform_point3(v.position()).y);
            high.fold(f32::MIN, f32::max)
        };
        assert!(top(AnimalAction::Peek, 1.0) > mole::HILL + 0.35);
        assert!(top(AnimalAction::Startled, STARTLED_SECONDS) < mole::HILL * 0.8);
        assert!(top(AnimalAction::Startled, 9.0) < mole::HILL * 0.8);
        assert!(top(AnimalAction::Walk, 2.0) < mole::HILL);
    }
}
