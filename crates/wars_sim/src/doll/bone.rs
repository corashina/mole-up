//! One stiff part of a body, and the small corrections that hold a body together.
//!
//! A step is cut into short pieces. In each, all parts move freely, then joints, muscles and the
//! ground move them back to where they may be, and the way that they really went gives their speed.
//! (Müller and others, "Detailed Rigid Body Simulation with Extended Position Based Dynamics".)

use rapier3d::math::{Rotation, Vector};

/// The vector along the axis of a turn, as long as its angle. The angle is at most half a turn.
pub(super) fn vector(turn: Rotation) -> Vector {
    let turn = if turn.w < 0.0 { -turn } else { turn };
    let axis = Vector::new(turn.x, turn.y, turn.z);
    let long = axis.length();
    if long < 1e-6 {
        return axis * 2.0;
    }
    axis * (2.0 * libm::atan2f(long, turn.w) / long)
}

/// The other way around.
pub(super) fn turn(vector: Vector) -> Rotation {
    let angle = vector.length();
    if angle < 1e-6 {
        return Rotation::IDENTITY;
    }
    let (sin, cos) = libm::sincosf(angle / 2.0);
    let axis = vector * (sin / angle);
    Rotation::from_xyzw(axis.x, axis.y, axis.z, cos)
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Bone {
    /// The middle of its weight.
    pub at: Vector,
    pub turn: Rotation,
    pub velocity: Vector,
    pub spin: Vector,
    /// Where it was before the last piece of a step.
    before: (Vector, Rotation),
    /// One over its weight.
    light: f32,
    /// The same for turns around its own axes.
    loose: Vector,
}

impl Bone {
    pub fn new(at: Vector, turn: Rotation, (light, loose): (f32, Vector)) -> Self {
        Self {
            at,
            turn,
            velocity: Vector::ZERO,
            spin: Vector::ZERO,
            before: (at, turn),
            light,
            loose,
        }
    }

    /// Where a point given from the middle is now, and where it was before.
    pub fn point(&self, local: Vector) -> Vector {
        self.at + self.turn * local
    }

    pub fn point_before(&self, local: Vector) -> Vector {
        self.before.0 + self.before.1 * local
    }

    /// Moves freely for `dt` seconds.
    pub fn drift(&mut self, dt: f32) {
        self.before = (self.at, self.turn);
        self.at += self.velocity * dt;
        self.rotate(self.spin * dt);
    }

    /// Takes the speed from the way that it went in `dt` seconds.
    pub fn measure(&mut self, dt: f32) {
        self.velocity = (self.at - self.before.0) / dt;
        self.spin = vector(self.turn * self.before.1.inverse()) / dt;
    }

    pub fn rotate(&mut self, by: Vector) {
        self.turn = (turn(by) * self.turn).normalize();
    }

    /// How far a turning push of size 1 turns it.
    fn turned_by(&self, push: Vector) -> Vector {
        self.turn * (self.loose * (self.turn.inverse() * push))
    }

    /// How easily a push along `way` at `arm` from the middle moves that point.
    pub fn gives(&self, arm: Vector, way: Vector) -> f32 {
        let lever = arm.cross(way);
        self.light + lever.dot(self.turned_by(lever))
    }

    /// Moves it by a push at `arm` from its middle.
    pub fn push(&mut self, arm: Vector, push: Vector) {
        self.at += push * self.light;
        let by = self.turned_by(arm.cross(push));
        self.rotate(by);
    }

    /// How easily it turns around an axis.
    pub fn gives_turning(&self, axis: Vector) -> f32 {
        axis.dot(self.turned_by(axis))
    }
}

/// Two different bones of a body.
fn pair(bones: &mut [Bone], [a, b]: [usize; 2]) -> [&mut Bone; 2] {
    bones
        .get_disjoint_mut([a, b])
        .expect("a joint has two bones")
}

/// Brings two points of two bones together.
pub(super) fn join(bones: &mut [Bone], pairs: [usize; 2], at: [Vector; 2]) {
    let [parent, child] = pair(bones, pairs);
    let arms = [parent.turn * at[0], child.turn * at[1]];
    let gap = (parent.at + arms[0]) - (child.at + arms[1]);
    let far = gap.length();
    if far < 1e-7 {
        return;
    }
    let way = gap / far;
    let push = gap / (parent.gives(arms[0], way) + child.gives(arms[1], way));
    parent.push(arms[0], -push);
    child.push(arms[1], push);
}

/// Turns two bones against each other, the child by `by` compared with the parent.
pub(super) fn bend(bones: &mut [Bone], pairs: [usize; 2], by: Vector) {
    let angle = by.length();
    if angle < 1e-6 {
        return;
    }
    let axis = by / angle;
    let [parent, child] = pair(bones, pairs);
    let push = by / (parent.gives_turning(axis) + child.gives_turning(axis));
    let (back, on) = (parent.turned_by(push), child.turned_by(push));
    parent.rotate(-back);
    child.rotate(on);
}

/// Takes a share of the turning of two bones against each other away.
pub(super) fn calm(bones: &mut [Bone], pairs: [usize; 2], share: f32) {
    let [parent, child] = pair(bones, pairs);
    let turning = child.spin - parent.spin;
    let speed = turning.length();
    if speed < 1e-6 {
        return;
    }
    let axis = turning / speed;
    let push = turning * share / (parent.gives_turning(axis) + child.gives_turning(axis));
    let (on, back) = (parent.turned_by(push), child.turned_by(push));
    parent.spin += on;
    child.spin -= back;
}
