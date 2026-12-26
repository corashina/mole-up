//! People and animals, with code-driven poses.
//!
//! Characters are rigid parts on joints: no skinning, one draw call each. Round
//! shapes overlap at every joint so that no turn opens a gap.

pub(crate) mod dog;
mod fight;
mod limp;
pub(crate) mod motion;
mod people;
pub(crate) mod rig;
pub(crate) mod shape;

pub use fight::{BEAT_SECONDS, FALL_SECONDS, RELEASE_SECONDS};
pub use limp::{Limp, Measures, PARTS, measures};

use crate::mesh::Mesh;
use crate::shader::MAX_JOINTS;
use glam::{Affine3A, Mat4, Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Homeowner,
    Dog,
    Gardener,
    PestController,
    Camper,
    Pensioner,
    DogOwner,
    Surfer,
    TvFan,
    Farmer,
    Millionaire,
    Grandpa,
    Son,
    /// You, as others see you.
    Player,
}

impl Kind {
    /// Who lives in each house, in the order of the houses. All of them know every move of a fight.
    pub const NEIGHBOURS: [Self; 10] = [
        Self::Homeowner,
        Self::Camper,
        Self::Pensioner,
        Self::DogOwner,
        Self::Surfer,
        Self::Gardener,
        Self::TvFan,
        Self::Farmer,
        Self::Millionaire,
        Self::PestController,
    ];

    /// Your own family. They stand in your garden and know every move of a fight too.
    pub const FAMILY: [Self; 2] = [Self::Grandpa, Self::Son];
}

/// What a character is doing. `t` is seconds since it began. Poses loop, but
/// [`Action::WindUp`] and [`Action::Strike`] play once and hold their end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Idle,
    Walk,
    /// Heard something: leans, looks about.
    Alert,
    /// Neighbours hammer, and the dog digs.
    Work,
    /// Residents and guards fleeing, arms up.
    Panic,
    /// The warning before a guard acts. Ready after 0.5 s, then trembles for as
    /// long as it takes.
    WindUp,
    /// Neighbours throw, and the dog pounces. Starts where the wind-up
    /// ends. The others go straight to their [`Action::Work`].
    Strike,
    /// Points ahead and shouts: the mole is there!
    Point,
    /// Knocked silly for a moment.
    Dazed,
    /// Faster than [`Action::Walk`], with pumping arms.
    Run,
    /// Holds a rock behind the head, for as long as it takes.
    Aim,
    /// Follows [`Action::Aim`]. The rock leaves the hand after [`RELEASE_SECONDS`]. Plays once.
    Throw,
    /// Dials for a second and then shouts into the phone.
    Phone,
    /// Hammers at a wall in front of them.
    Repair,
    /// Stands behind a machine and cranks.
    Operate,
    /// Crouches with both hands over the head.
    Hide,
    /// Dances after a good hit.
    Gloat,
    /// Has to dance to the music of somebody else, with a beat every [`BEAT_SECONDS`] from the start.
    Dance,
    /// Holds something for both hands in front of the body. [`held_at`] says where it is.
    Carry {
        what: Carried,
        runs: bool,
    },
    /// Topples over, lies there and gets up. Plays once, in [`FALL_SECONDS`].
    Fall,
}

/// Something for both hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carried {
    /// [`crate::tools::guard::net`]
    Net,
    /// [`crate::tools::guard::rug_rolled`]
    Rug,
    /// The end of [`crate::tools::guard::cord`]
    Cord,
    /// [`crate::tools::guard::cardboard_folded`]
    Cardboard,
    /// [`crate::tools::support::grill_folded`]
    Grill,
    /// [`crate::tools::support::remote_control`]
    Remote,
    /// [`crate::tools::support::party_speaker`], on the shoulder.
    Speaker,
}

/// Where the thing that somebody carries has its origin, from their feet, and how it turns. They face
/// +Z. `None` for animals.
pub fn held_at(kind: Kind, what: Carried) -> Option<(Vec3, Quat)> {
    let (at, turn) = fight::carried(motion::rig(kind)?, what);
    Some((at, rig::euler(turn)))
}

/// What somebody holds in the right hand. The models are in [`crate::tools`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Rock,
    Phone,
    Hammer,
}

impl Action {
    pub fn holds(self, t: f32) -> Option<Held> {
        match self {
            Self::Aim => Some(Held::Rock),
            Self::Throw if t < RELEASE_SECONDS => Some(Held::Rock),
            Self::Phone => Some(Held::Phone),
            Self::Repair => Some(Held::Hammer),
            _ => None,
        }
    }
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
    /// Feet and shins move as one.
    high_boots: bool,
}

/// How long a change from one action to the next takes.
pub const BLEND_SECONDS: f32 = 0.15;

impl Character {
    /// Whether a joint is the head or hangs from it: jaw, eyelids and ears.
    pub fn in_head(&self, joint: u8) -> bool {
        self.joints.iter().enumerate().any(|(i, j)| {
            j.name == "head"
                && (i == joint as usize || self.joints[joint as usize].parent == Some(i as u8))
        })
    }

    /// Where the thing in the right hand goes, from the matrices of [`Self::pose`]. Its handle
    /// runs along Y.
    pub fn in_hand(&self, joints: &[Mat4; MAX_JOINTS]) -> Option<Mat4> {
        let tool = self.joints.iter().position(|j| j.name == "tool")?;
        Some(joints[tool] * Mat4::from_translation(self.joints[tool].pivot))
    }

    /// Joint matrices for the shader, placed in the world by `root`.
    pub fn pose(&self, action: Action, t: f32, root: Mat4) -> [Mat4; MAX_JOINTS] {
        assemble(&self.joints, &turns(self.kind, action, t), root)
    }

    /// A pose on the way from one action to another. `k` runs from 0 to 1 in
    /// about [`BLEND_SECONDS`].
    pub fn pose_between(
        &self,
        from: (Action, f32),
        to: (Action, f32),
        k: f32,
        root: Mat4,
    ) -> [Mat4; MAX_JOINTS] {
        let (a, b) = (
            turns(self.kind, from.0, from.1),
            turns(self.kind, to.0, to.1),
        );
        assemble(&self.joints, &between(&a, &b, k), root)
    }
}

/// Turns on the way from `a` to `b`, slower at both ends.
pub(crate) fn between(
    a: &[Turn; MAX_JOINTS],
    b: &[Turn; MAX_JOINTS],
    k: f32,
) -> [Turn; MAX_JOINTS] {
    let k = k.clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    std::array::from_fn(|i| Turn {
        rot: blend(a[i].rot, b[i].rot, k),
        shift: a[i].shift.lerp(b[i].shift, k),
        scale: a[i].scale.lerp(b[i].scale, k),
    })
}

/// The matrices of all joints for a body that stands at `root`.
pub(crate) fn assemble(
    joints: &[Joint],
    turns: &[Turn; MAX_JOINTS],
    root: Mat4,
) -> [Mat4; MAX_JOINTS] {
    let mut out = [root; MAX_JOINTS];
    for (i, j) in joints.iter().enumerate() {
        let u = turns[i];
        let local = Affine3A::from_translation(j.pivot + u.shift)
            * Affine3A::from_scale_rotation_translation(u.scale, u.rot, Vec3::ZERO)
            * Affine3A::from_translation(-j.pivot);
        out[i] = j.parent.map_or(root, |p| out[p as usize]) * Mat4::from(local);
    }
    out
}

/// Turns by way of the rest pose. The shortest way would change sides in the middle of a blend when
/// an arm that hangs down goes up.
fn blend(a: Quat, b: Quat, k: f32) -> Quat {
    let near = |q: Quat| if q.w < 0.0 { -q } else { q };
    let (a, b) = (near(a), near(b));
    let q = a * (1.0 - k) + b * k;
    if q.length_squared() < 1e-4 {
        b
    } else {
        q.normalize()
    }
}

/// Builds a character in its rest pose, standing on `y = 0`.
pub fn build(kind: Kind) -> Character {
    let (mesh, joints) = match kind {
        Kind::Homeowner => (people::homeowner(), people::HOMEOWNER.joints()),
        Kind::Dog => (dog::mesh(), dog::joints()),
        Kind::Gardener => (people::gardener(), people::GARDENER.joints()),
        Kind::PestController => (people::pest_controller(), people::PEST.joints()),
        Kind::Camper => (people::camper(), people::CAMPER.joints()),
        Kind::Pensioner => (people::pensioner(), people::PENSIONER.joints()),
        Kind::DogOwner => (people::dog_owner(), people::DOG_OWNER.joints()),
        Kind::Surfer => (people::surfer(), people::SURFER.joints()),
        Kind::TvFan => (people::tv_fan(), people::TV_FAN.joints()),
        Kind::Farmer => (people::farmer(), people::FARMER.joints()),
        Kind::Millionaire => (people::millionaire(), people::MILLIONAIRE.joints()),
        Kind::Grandpa => (people::grandpa(), people::GRANDPA.joints()),
        Kind::Son => (people::son(), people::SON.joints()),
        Kind::Player => (people::player(), people::PLAYER.joints()),
    };
    let mut character = Character {
        kind,
        mesh,
        joints,
        high_boots: false,
    };
    if let Some(rig) = motion::rig(kind) {
        character.high_boots = limp::high_boots(rig);
        limp::split(&mut character, rig);
    }
    character
}

fn turns(kind: Kind, action: Action, t: f32) -> [Turn; MAX_JOINTS] {
    use Action::{
        Aim, Alert, Carry, Dance, Dazed, Fall, Gloat, Hide, Idle, Operate, Panic, Phone, Repair,
        Run, Strike, Throw, WindUp, Work,
    };
    let action = match (kind, action) {
        // The dog cannot fight. It does what comes closest.
        (Kind::Dog, Run) => Panic,
        (Kind::Dog, Aim | Hide) => Alert,
        (Kind::Dog, Throw | Phone | Repair | Operate | Carry { .. }) => Work,
        (Kind::Dog, Gloat | Dance) => Idle,
        (Kind::Dog, Fall) => Dazed,
        (Kind::Dog, a) => a,
        (_, WindUp) => Aim,
        (_, Strike) => Throw,
        (_, Work) => Repair,
        (_, a) => a,
    };
    match kind {
        Kind::Dog => dog::turns(action, t),
        _ => motion::person(kind, action, t),
    }
}

#[cfg(test)]
mod tests;
