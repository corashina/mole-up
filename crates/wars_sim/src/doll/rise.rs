//! Getting up. This is no physics: every joint goes from how it lies over a few poses to standing.

use std::f32::consts::PI;

use rapier3d::math::{Rotation, Vector};

use super::bone::turn;
use super::build::{Limb, sided};
use super::{Doll, STEP, whole};

/// How far a hand or a foot may sink into the lawn on the way up, in metres.
const SINKS: f32 = 0.04;

/// A moment on the way up.
struct Pose {
    /// Share of the time.
    at: f32,
    /// How far the belly leans forward.
    lean: f32,
    spine: f32,
    neck: f32,
    /// These four and the feet are turns to the front and back, and how far arms go to the side.
    arms: [f32; 2],
    elbows: f32,
    hips: f32,
    knees: f32,
}

/// From the back: up to a seat, over the feet, and up.
const FROM_BACK: [Pose; 3] = [
    Pose {
        at: 0.36,
        lean: -0.3,
        spine: 0.5,
        neck: 0.25,
        arms: [0.75, 0.35],
        elbows: -0.25,
        hips: -1.35,
        knees: 0.6,
    },
    SQUAT,
    STAND,
];

/// From the belly: up on hands and knees, over the feet, and up.
const FROM_BELLY: [Pose; 3] = [
    Pose {
        at: 0.36,
        lean: 1.15,
        spine: 0.05,
        neck: -0.4,
        arms: [-1.35, 0.15],
        elbows: -0.25,
        hips: -1.25,
        knees: 1.5,
    },
    SQUAT,
    STAND,
];

const SQUAT: Pose = Pose {
    at: 0.68,
    lean: 0.75,
    spine: 0.4,
    neck: -0.5,
    arms: [-0.9, 0.2],
    elbows: -0.6,
    hips: -1.75,
    knees: 1.9,
};

const STAND: Pose = Pose {
    at: 1.0,
    lean: 0.0,
    spine: 0.0,
    neck: 0.0,
    arms: [0.0, 0.1],
    elbows: -0.15,
    hips: 0.0,
    knees: 0.0,
};

impl Pose {
    /// How each joint is bent, in the order of the joints of a [`super::Build`].
    fn joints(&self) -> [Vector; 12] {
        let x = |angle: f32| Vector::X * angle;
        // Feet stay level.
        let foot = -(self.lean + self.hips + self.knees);
        let arm = Vector::new(self.arms[0], 0.0, self.arms[1]);
        [
            x(self.spine),
            x(self.neck),
            arm,
            sided(arm, 3),
            x(self.elbows),
            x(self.elbows),
            x(self.hips),
            x(self.hips),
            x(self.knees),
            x(self.knees),
            x(foot.clamp(-0.8, 0.7)),
            x(foot.clamp(-0.8, 0.7)),
        ]
    }
}

#[derive(Clone, Debug)]
pub(super) struct Rise {
    seconds: f32,
    since: f32,
    /// How the body lay: every joint, the turn of the belly and its place. Joints turn by way of
    /// these vectors, so that no arm goes through the body.
    joints: [Vector; 12],
    belly: Rotation,
    from: Vector,
    /// The lowest point of the body then.
    floor: f32,
    to: Vector,
    on_back: bool,
    /// Where they look when they sit, and when they stand, as in [`crate::Intent`].
    first_yaw: f32,
    pub yaw: f32,
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// The way that somebody with this yaw looks, as a turn of the upright body.
fn facing(yaw: f32) -> Rotation {
    Rotation::from_rotation_y(PI - yaw)
}

impl Rise {
    pub fn new(doll: &Doll, feet: Vector, yaw: Option<f32>, seconds: f32) -> Self {
        let belly = &doll.bones[Limb::Belly as usize];
        let chest = &doll.bones[Limb::Chest as usize];
        let on_back = (chest.turn * Vector::Z).y > 0.0;
        let to_head = (belly.turn * Vector::Y).with_y(0.0);
        let mut ahead = if on_back { -to_head } else { to_head };
        if ahead.length() < 0.2 {
            // Still upright.
            ahead = (belly.turn * Vector::Z).with_y(0.0);
        }
        let first_yaw = libm::atan2f(ahead.x, -ahead.z);
        let lowest = doll.touches().map(|(at, radius)| at.y - radius);
        Self {
            seconds,
            since: 0.0,
            joints: std::array::from_fn(|i| whole(doll.bent(&doll.joints[i]), doll.bends[i])),
            belly: belly.turn,
            from: belly.at,
            floor: lowest.fold(f32::INFINITY, f32::min),
            to: feet,
            on_back,
            first_yaw,
            yaw: yaw.unwrap_or(first_yaw),
        }
    }

    /// Puts the body where it is one step later.
    pub fn step(&mut self, doll: &mut Doll) {
        self.since += STEP;
        let at = (self.since / self.seconds).min(1.0);
        let poses = if self.on_back {
            &FROM_BACK
        } else {
            &FROM_BELLY
        };
        // The last bit of the turn goes the short way round.
        let left = (self.yaw - self.first_yaw + PI).rem_euclid(2.0 * PI) - PI;
        let yaw = self.first_yaw + left * smooth(0.45, 1.0, at);
        let mut belly = self.belly;
        let mut joints = self.joints;
        let mut begin = 0.0;
        for pose in poses {
            let share = smooth(begin, pose.at, at);
            let lean = Rotation::from_rotation_x(pose.lean);
            belly = nearest(belly, facing(yaw) * lean, share);
            for (joint, wanted) in joints.iter_mut().zip(pose.joints()) {
                *joint = joint.lerp(wanted, share);
            }
            begin = pose.at;
        }
        self.place(doll, belly, &joints, at);
    }

    fn place(&self, doll: &mut Doll, belly: Rotation, joints: &[Vector; 12], at: f32) {
        let root = Limb::Belly as usize;
        doll.bones[root].turn = belly;
        doll.bones[root].at = Vector::ZERO;
        for (joint, bent) in doll.joints.iter().zip(joints) {
            let parent = doll.bones[joint.parent];
            let turn = (parent.turn * turn(*bent)).normalize();
            let child = &mut doll.bones[joint.child];
            child.turn = turn;
            child.at = parent.point(joint.at[0]) - turn * joint.at[1];
        }
        // The lowest part stands on the ground.
        let lowest = doll.touches().map(|(at, radius)| at.y - radius);
        let lowest = lowest.fold(f32::INFINITY, f32::min);
        let across = smooth(0.2, 0.85, at);
        let floor = self.floor + (self.to.y - self.floor) * smooth(0.3, 0.9, at);
        let flat = self.from.lerp(self.to, across);
        // Where it lay counts at first, because arms and legs may have lain lower than the ground.
        let own = (self.from.y - self.floor) * (1.0 - smooth(0.0, 0.3, at));
        let stands = -lowest * smooth(0.0, 0.3, at);
        // An arm that swings through below the body lifts it, and does not go deep into the lawn.
        let height = (floor + own + stands).max(floor - lowest - SINKS);
        let shift = Vector::new(flat.x, height, flat.z);
        for bone in &mut doll.bones {
            bone.at += shift;
            (bone.velocity, bone.spin) = (Vector::ZERO, Vector::ZERO);
        }
    }
}

/// The way from one turn to another, always the short way round.
fn nearest(from: Rotation, to: Rotation, share: f32) -> Rotation {
    from.slerp(to, share).normalize()
}
