//! What a body is made of: its parts, how they are joined and how far each joint turns.

use rapier3d::math::Vector;

/// Parts of a body. Those of the left side come before the same ones of the right side.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Limb {
    Belly,
    Chest,
    Head,
    LeftArm,
    RightArm,
    LeftHand,
    RightHand,
    LeftThigh,
    RightThigh,
    LeftShin,
    RightShin,
    LeftFoot,
    RightFoot,
}

impl Limb {
    pub const COUNT: usize = 13;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Belly,
        Self::Chest,
        Self::Head,
        Self::LeftArm,
        Self::RightArm,
        Self::LeftHand,
        Self::RightHand,
        Self::LeftThigh,
        Self::RightThigh,
        Self::LeftShin,
        Self::RightShin,
        Self::LeftFoot,
        Self::RightFoot,
    ];
}

/// Measurements of somebody who stands upright with hanging arms and looks along +Z, in metres.
/// Their left is at +X, and points on one side are those of the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    /// Where belly and chest meet.
    pub waist: f32,
    pub neck: Vector,
    /// Middle and radius of the head.
    pub head: Vector,
    pub skull: f32,
    pub shoulder: Vector,
    /// From the shoulder to the elbow, and from there to the hand.
    pub arm: [f32; 2],
    pub hip: Vector,
    pub knee: f32,
    pub ankle: f32,
    /// How far the shoes reach in front of the ankle and behind it.
    pub sole: [f32; 2],
    /// How thick belly and chest are, as radii.
    pub girth: [f32; 2],
}

impl Default for Build {
    fn default() -> Self {
        Self {
            waist: 0.84,
            neck: Vector::new(0.0, 1.24, 0.03),
            head: Vector::new(0.0, 1.46, 0.04),
            skull: 0.21,
            shoulder: Vector::new(0.33, 1.11, 0.0),
            arm: [0.27, 0.3],
            hip: Vector::new(0.15, 0.6, 0.0),
            knee: 0.35,
            ankle: 0.1,
            sole: [0.24, 0.1],
            girth: [0.3, 0.25],
        }
    }
}

/// A ball of a part of the body. Balls are what touches the world.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ball {
    pub limb: usize,
    /// From the middle of the part.
    pub at: Vector,
    pub radius: f32,
}

/// Where two parts are joined. `reach` is how far the joint turns around each axis, as the vector of
/// a turn. Around X the way down turns back, around Z it turns to the left.
#[derive(Clone, Copy, Debug)]
pub(super) struct Joint {
    pub parent: usize,
    pub child: usize,
    /// From the middle of the parent, and from that of the child.
    pub at: [Vector; 2],
    pub reach: [Vector; 2],
}

/// Weight of each part in kilograms. Together they weigh 78. Light limbs on a heavy body tremble,
/// so hands and feet weigh a little more than real ones.
const MASS: [f32; Limb::COUNT] = [
    20.0, 20.0, 7.0, 3.0, 3.0, 2.5, 2.5, 5.0, 5.0, 3.0, 3.0, 2.0, 2.0,
];

const fn v(x: f32, y: f32, z: f32) -> Vector {
    Vector::new(x, y, z)
}

/// A part and what it hangs on, with the reach of the joint on the left side.
const JOINTS: [(Limb, Limb, [Vector; 2]); 12] = {
    use Limb::*;
    const SHOULDER: [Vector; 2] = [v(-2.6, -0.8, -0.35), v(0.9, 0.8, 2.3)];
    const ELBOW: [Vector; 2] = [v(-2.2, -0.06, -0.06), v(0.0, 0.06, 0.06)];
    const HIP: [Vector; 2] = [v(-1.9, -0.4, -0.2), v(0.45, 0.4, 0.75)];
    const KNEE: [Vector; 2] = [v(0.0, -0.06, -0.06), v(2.1, 0.06, 0.06)];
    const ANKLE: [Vector; 2] = [v(-0.8, -0.3, -0.2), v(0.7, 0.3, 0.2)];
    [
        (Belly, Chest, [v(-0.4, -0.4, -0.3), v(0.75, 0.4, 0.3)]),
        (Chest, Head, [v(-0.6, -0.9, -0.45), v(0.6, 0.9, 0.45)]),
        (Chest, LeftArm, SHOULDER),
        (Chest, RightArm, SHOULDER),
        (LeftArm, LeftHand, ELBOW),
        (RightArm, RightHand, ELBOW),
        (Belly, LeftThigh, HIP),
        (Belly, RightThigh, HIP),
        (LeftThigh, LeftShin, KNEE),
        (RightThigh, RightShin, KNEE),
        (LeftShin, LeftFoot, ANKLE),
        (RightShin, RightFoot, ANKLE),
    ]
};

/// Whether joint number `i` belongs to the right side.
pub(super) fn on_right(i: usize) -> bool {
    i >= 2 && i % 2 == 1
}

/// Turns the vector of a turn of the left side into that of joint `i`.
pub(super) fn sided(turn: Vector, i: usize) -> Vector {
    if on_right(i) {
        v(turn.x, -turn.y, -turn.z)
    } else {
        turn
    }
}

impl Build {
    fn on(at: Vector, side: f32) -> Vector {
        v(at.x * side, at.y, at.z)
    }

    /// The middle of each part.
    pub(super) fn middles(&self) -> [Vector; Limb::COUNT] {
        let mut all = [Vector::ZERO; Limb::COUNT];
        all[Limb::Belly as usize] = v(0.0, (self.waist + self.hip.y) / 2.0, self.hip.z);
        all[Limb::Chest as usize] = v(0.0, (self.waist + self.neck.y) / 2.0, self.shoulder.z);
        all[Limb::Head as usize] = self.head;
        for (i, side) in [1.0, -1.0].into_iter().enumerate() {
            let shoulder = Self::on(self.shoulder, side);
            let hip = Self::on(self.hip, side);
            let [upper, fore] = self.arm;
            let down = |metres: f32| Vector::Y * -metres;
            all[Limb::LeftArm as usize + i] = shoulder + down(upper / 2.0);
            all[Limb::LeftHand as usize + i] = shoulder + down(upper + fore * 0.6);
            all[Limb::LeftThigh as usize + i] = hip.with_y((hip.y + self.knee) / 2.0);
            all[Limb::LeftShin as usize + i] = hip.with_y((self.knee + self.ankle) / 2.0);
            let ahead = (self.sole[0] - self.sole[1]) / 2.0;
            all[Limb::LeftFoot as usize + i] = hip.with_y(self.ankle * 0.6) + Vector::Z * ahead;
        }
        all
    }

    /// The point of each joint, in the order of [`JOINTS`].
    fn pivots(&self) -> [Vector; JOINTS.len()] {
        let both = |at: Vector| [Self::on(at, 1.0), Self::on(at, -1.0)];
        let [left, right] = both(self.shoulder);
        let elbow = self.shoulder - Vector::Y * self.arm[0];
        let [left_elbow, right_elbow] = both(elbow);
        let [left_hip, right_hip] = both(self.hip);
        let [left_knee, right_knee] = both(self.hip.with_y(self.knee));
        let [left_ankle, right_ankle] = both(self.hip.with_y(self.ankle));
        [
            v(0.0, self.waist, self.hip.z),
            self.neck,
            left,
            right,
            left_elbow,
            right_elbow,
            left_hip,
            right_hip,
            left_knee,
            right_knee,
            left_ankle,
            right_ankle,
        ]
    }

    pub(super) fn joints(&self) -> [Joint; JOINTS.len()] {
        let (middles, pivots) = (self.middles(), self.pivots());
        std::array::from_fn(|i| {
            let (parent, child, [low, high]) = JOINTS[i];
            let (parent, child) = (parent as usize, child as usize);
            let (low, high) = (sided(low, i), sided(high, i));
            Joint {
                parent,
                child,
                at: [parent, child].map(|limb| pivots[i] - middles[limb]),
                reach: [low.min(high), low.max(high)],
            }
        })
    }

    pub(super) fn balls(&self) -> Vec<Ball> {
        let middles = self.middles();
        let [belly, chest] = self.girth;
        let mut balls = Vec::with_capacity(18);
        let mut add = |limb: Limb, at: Vector, radius: f32| {
            let limb = limb as usize;
            balls.push(Ball {
                limb,
                at: at - middles[limb],
                radius,
            });
        };
        let low = middles[Limb::Belly as usize];
        add(Limb::Belly, low + Vector::X * 0.07, belly);
        add(Limb::Belly, low - Vector::X * 0.07, belly);
        let high = v(0.0, self.shoulder.y - chest * 0.4, self.shoulder.z);
        add(Limb::Chest, high + Vector::X * 0.11, chest);
        add(Limb::Chest, high - Vector::X * 0.11, chest);
        add(Limb::Head, self.head, self.skull);
        for (i, side) in [1.0, -1.0].into_iter().enumerate() {
            let limb = |left: Limb| Limb::ALL[left as usize + i];
            let elbow = Self::on(self.shoulder - Vector::Y * self.arm[0], side);
            add(limb(Limb::LeftArm), elbow, 0.08);
            add(limb(Limb::LeftHand), elbow - Vector::Y * self.arm[1], 0.085);
            let hip = Self::on(self.hip, side);
            add(limb(Limb::LeftThigh), hip.with_y(self.knee), 0.1);
            let sole = hip.with_y(0.07);
            let [toe, heel] = self.sole;
            add(limb(Limb::LeftFoot), sole + Vector::Z * (toe - 0.07), 0.07);
            add(limb(Limb::LeftFoot), sole - Vector::Z * (heel - 0.07), 0.07);
        }
        balls
    }

    /// One over the weight of each part, and over how hard it is to turn around its own axes.
    pub(super) fn weights(&self) -> [(f32, Vector); Limb::COUNT] {
        let [belly, chest] = self.girth;
        let leg = (self.hip.y - self.knee).max(0.15);
        let shin = (self.knee - self.ankle).max(0.15);
        // Half the size of each part. Thin ones count as thicker, which keeps their joints calm.
        let half = |limb: Limb| match limb {
            Limb::Belly => v(belly, (self.waist - self.hip.y) / 2.0 + 0.12, belly),
            Limb::Chest => v(chest + 0.08, (self.neck.y - self.waist) / 2.0 + 0.06, chest),
            Limb::Head => Vector::splat(self.skull),
            Limb::LeftArm | Limb::RightArm => v(0.12, self.arm[0] / 2.0 + 0.05, 0.12),
            Limb::LeftHand | Limb::RightHand => v(0.12, self.arm[1] / 2.0 + 0.06, 0.12),
            Limb::LeftThigh | Limb::RightThigh => v(0.13, leg / 2.0 + 0.06, 0.13),
            Limb::LeftShin | Limb::RightShin => v(0.12, shin / 2.0 + 0.06, 0.12),
            Limb::LeftFoot | Limb::RightFoot => v(0.12, 0.12, 0.17),
        };
        std::array::from_fn(|i| {
            let (h, mass) = (half(Limb::ALL[i]), MASS[i]);
            let around = |a: f32, b: f32| 1.0 / (mass / 3.0 * (a * a + b * b));
            let turns = v(around(h.y, h.z), around(h.x, h.z), around(h.x, h.y));
            (1.0 / mass, turns)
        })
    }
}
