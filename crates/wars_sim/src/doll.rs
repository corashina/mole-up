//! Bodies of people who were knocked over: limp, thrown about by blasts, and up again.
//!
//! A [`Doll`] has 13 stiff parts on 12 joints. Each joint turns only as far as that of a person. Weak
//! muscles make arms flail in the air, brace for the ground and go limp after that. It touches the
//! ground, houses, rubble, furniture, trees and machines, and it never crosses a fence. In the end
//! it gets up from wherever and however it lies.

mod bone;
mod build;
mod muscles;
mod obstacle;
mod rise;
#[cfg(test)]
mod tests;

use std::f32::consts::{PI, TAU};

use rapier3d::math::{Pose, Rotation, Vector};
use wars_core::{GRAVITY, Owner};

pub use build::{Build, Limb};
pub(crate) use obstacle::{Obstacle, Shove};

use crate::{STEP, Soil};
use bone::{Bone, bend, calm, join, turn, vector};
use build::{Ball, Joint};
use rise::Rise;

/// Each step is cut into this many pieces.
const PIECES: usize = 10;
const PIECE: f32 = STEP / PIECES as f32;
/// How rough the ground and everything else is. At 1, a slope of 45 degrees holds a body.
const ROUGH: f32 = 0.75;
/// How fast something that is stuck in a wall comes out of it, in metres per second.
const COMES_OUT: f32 = 1.5;
/// No part is faster than this, in metres and radians per second.
const FASTEST: f32 = 13.0;
const FASTEST_SPIN: f32 = 22.0;
/// Share of the speed that is lost in a second, in the air and in turns.
const DRAG: f32 = 0.12;
const SPIN_DRAG: f32 = 0.9;
/// The same for turns of a body that lies on something.
const LYING_DRAG: f32 = 5.0;
/// Things within this distance of a ball can touch it in the same step, in metres.
const NEAR: f32 = 0.3;
/// Nobody gets up while they are faster than this, in metres per second.
const RESTS: f32 = 1.5;
/// A light thing gives way when a part comes at it faster than this, in metres per second.
const SHOVES: f32 = 0.8;
/// How far bodies stay from the middle of the fence between the gardens, in metres, and from the edge
/// of the plot, where the other fences stand.
const FENCE: f32 = 0.12;
const EDGE: f32 = 0.42;
/// A throw is aimed so that somebody lands at least this far from every fence, in metres.
const LANDS: f32 = 0.7;
/// A body slides on after it lands. This is one over how fast that slows it down.
const SLIDES: f32 = 0.6 / (ROUGH * GRAVITY);
/// How much faster the part at the place of a hit starts than the others, and how far from there.
const LOCAL: f32 = 0.9;
const LOCAL_REACH: f32 = 0.35;

/// What knocks somebody over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    /// Speed that it gives to the body, in metres per second.
    pub push: Vector,
    /// Where it hits. The parts of the body near there go first.
    pub at: Vector,
}

/// The part of a garden that somebody cannot leave: lowest and highest corner.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Yard {
    low: Vector,
    high: Vector,
}

impl Yard {
    pub fn new(side: Owner, soil: &Soil) -> Self {
        let (mut low, mut high) = soil.bounds();
        low += Vector::new(EDGE, 0.0, EDGE);
        high -= Vector::new(EDGE, 0.0, EDGE);
        match side {
            Owner::You => low.z = FENCE,
            Owner::Neighbour => high.z = -FENCE,
        }
        Self { low, high }
    }

    /// Slows a throw down so far that it ends inside. What cannot fly on goes up instead.
    fn aim(&self, from: Vector, push: Vector) -> Vector {
        let up = push.y.max(0.0);
        let height = from.y.max(0.0);
        let air = (up + (up * up + 2.0 * GRAVITY * height).sqrt()) / GRAVITY;
        let along = |at: f32, low: f32, high: f32, speed: f32| {
            let room = if speed > 0.0 { high - at } else { at - low };
            let room = (room - LANDS).max(0.0);
            // The speed at which flying and sliding together take all of the room.
            let most = ((air * air + 4.0 * SLIDES * room).sqrt() - air) / (2.0 * SLIDES);
            speed.clamp(-most, most)
        };
        let aimed = Vector::new(
            along(from.x, self.low.x, self.high.x, push.x),
            push.y,
            along(from.z, self.low.z, self.high.z, push.z),
        );
        let lost = push.with_y(0.0).length() - aimed.with_y(0.0).length();
        aimed + Vector::Y * lost.max(0.0) * 0.25
    }
}

/// What is around a body in one step.
pub(crate) struct Around<'a> {
    pub soil: &'a Soil,
    pub yard: Yard,
    pub obstacles: &'a [Obstacle],
}

/// How the body holds itself at the moment.
#[derive(Clone, Copy, Debug, Default)]
struct Mood {
    /// Seconds since the first hit.
    since: f32,
    /// Seconds since the trunk last touched something.
    airborne: f32,
    /// Speed of the trunk, in metres per second.
    speed: f32,
    /// Where the trunk is above the ground, and which way it falls.
    height: f32,
    falling: f32,
}

/// The body of somebody who was knocked over.
#[derive(Clone, Debug)]
pub struct Doll {
    bones: [Bone; Limb::COUNT],
    joints: [Joint; 12],
    balls: Vec<Ball>,
    /// How each joint was bent last. A turn by more than half a circle would else look like one the
    /// other way round.
    bends: [Vector; 12],
    /// Middles of the parts in the upright body.
    middles: [Vector; Limb::COUNT],
    /// Every part one step ago.
    before: [(Vector, Rotation); Limb::COUNT],
    mood: Mood,
    /// Makes each fall a little different.
    seed: f32,
    rise: Option<Rise>,
    /// Seconds in which another hit does nothing, so that one blast does not count twice.
    numb: f32,
}

impl Doll {
    /// Somebody who stands at `feet` and looks along `yaw`, as in [`crate::Intent`].
    pub(crate) fn new(build: &Build, feet: Vector, yaw: f32, velocity: Vector, seed: f32) -> Self {
        let stand = Rotation::from_rotation_y(PI - yaw);
        let (middles, weights) = (build.middles(), build.weights());
        let bones: [Bone; Limb::COUNT] = std::array::from_fn(|i| {
            let mut bone = Bone::new(feet + stand * middles[i], stand, weights[i]);
            bone.velocity = velocity;
            bone
        });
        Self {
            joints: build.joints(),
            balls: build.balls(),
            bends: [Vector::ZERO; 12],
            middles,
            before: bones.map(|bone| (bone.at, bone.turn)),
            bones,
            mood: Mood::default(),
            seed,
            rise: None,
            numb: 0.0,
        }
    }

    /// Throws the body. Does nothing right after another hit, or once it gets up.
    pub(crate) fn hit(&mut self, blow: &Blow, yard: &Yard) {
        if self.rise.is_some() || self.numb > 0.0 {
            return;
        }
        self.numb = 0.25;
        let middle = self.middle();
        let push = yard.aim(middle, blow.push);
        let way = push.with_y(0.0).normalize_or_zero();
        // Head over heels, and a little askew. A hit below the middle takes the legs away.
        let heels = if blow.at.y < middle.y { -1.0 } else { 0.7 };
        let much = heels * (0.36 + 0.16 * wobble(self.seed, 1.0));
        let over = Vector::Y.cross(way) * push.length() * much;
        let askew = Vector::new(
            wobble(self.seed, 2.0),
            wobble(self.seed, 3.0),
            wobble(self.seed, 4.0),
        );
        let spin = over + askew * push.length() * 0.16;
        for bone in &mut self.bones {
            let near = bone.at.distance(blow.at) / LOCAL_REACH;
            let first = LOCAL / (1.0 + near * near);
            bone.velocity += push * (0.85 + first) + spin.cross(bone.at - middle);
            bone.spin += spin;
        }
    }

    /// Whether it lies on something and hardly moves.
    pub(crate) fn rests(&self) -> bool {
        self.mood.airborne < 0.1 && self.mood.speed < RESTS
    }

    /// Whether it has been in the air for a moment.
    #[must_use]
    pub fn flies(&self) -> bool {
        self.mood.airborne > 0.08
    }

    /// Whether it is on its way up.
    #[must_use]
    pub fn rises(&self) -> bool {
        self.rise.is_some()
    }

    /// Begins to get up, and stands at `feet` after `seconds`. Without a `yaw` it looks wherever it
    /// happens to.
    pub(crate) fn get_up(&mut self, feet: Vector, yaw: Option<f32>, seconds: f32) {
        self.rise = Some(Rise::new(self, feet, yaw, seconds));
    }

    /// Where it looks in the end, once it gets up.
    pub(crate) fn yaw(&self) -> Option<f32> {
        self.rise.as_ref().map(|rise| rise.yaw)
    }

    /// Moves on by one step. `shoves` gets what light things feel.
    pub(crate) fn step(&mut self, around: &Around, shoves: &mut Vec<Shove>) {
        self.before = self.bones.map(|bone| (bone.at, bone.turn));
        self.numb = (self.numb - STEP).max(0.0);
        if let Some(mut rise) = self.rise.take() {
            rise.step(self);
            self.rise = Some(rise);
            return;
        }
        self.mood.since += STEP;
        self.mood.airborne += STEP;
        let trunk = &self.bones[Limb::Belly as usize];
        self.mood.speed = trunk.velocity.length();
        self.mood.falling = -trunk.velocity.y;
        let floors = self.floors(around.soil);
        self.mood.height = trunk.at.y - floors[0].0;
        // Which ball is near what does not change within a step.
        let near: Vec<(usize, &Obstacle)> = (0..self.balls.len())
            .flat_map(|i| {
                let at = self.ball(i);
                let reach = self.balls[i].radius + NEAR;
                let close = move |o: &&Obstacle| o.nearest(at, 0.0).0 < reach;
                around.obstacles.iter().filter(close).map(move |o| (i, o))
            })
            .collect();
        for piece in 1..=PIECES {
            self.piece(around, &floors, &near, piece as f32 * PIECE, shoves);
        }
    }

    /// Height and slope of the ground below each ball.
    fn floors(&self, soil: &Soil) -> Vec<(f32, Vector)> {
        let floor = |i: usize| {
            let at = self.ball(i);
            // Holes are open to the sky, so it looks down from just above the lawn.
            let height = soil.floor_below(Vector::new(at.x, 0.2, at.z));
            let slope = if height < -0.02 {
                soil.normal(at.with_y(height))
            } else {
                Vector::Y
            };
            // Nearly upright walls of a hole are no floor.
            let slope = Vector::new(slope.x, slope.y.max(0.35), slope.z).normalize_or(Vector::Y);
            (height, slope)
        };
        (0..self.balls.len()).map(floor).collect()
    }

    fn ball(&self, i: usize) -> Vector {
        let ball = &self.balls[i];
        self.bones[ball.limb].point(ball.at)
    }

    fn piece(
        &mut self,
        around: &Around,
        floors: &[(f32, Vector)],
        near: &[(usize, &Obstacle)],
        seconds: f32,
        shoves: &mut Vec<Shove>,
    ) {
        for bone in &mut self.bones {
            bone.velocity.y -= GRAVITY * PIECE;
            bone.drift(PIECE);
        }
        self.tense();
        for i in 0..self.joints.len() {
            let joint = &self.joints[i];
            let pairs = [joint.parent, joint.child];
            let now = whole(self.bent(joint), self.bends[i]);
            self.bends[i] = now;
            let kept = now.clamp(joint.reach[0], joint.reach[1]);
            if now != kept {
                let to = self.bones[joint.parent].turn * turn(kept);
                let by = vector(to * self.bones[joint.child].turn.inverse());
                bend(&mut self.bones, pairs, by);
            }
        }
        for joint in &self.joints {
            join(&mut self.bones, [joint.parent, joint.child], joint.at);
        }
        for (i, (height, slope)) in floors.iter().enumerate() {
            let above = (self.ball(i).y - height) * slope.y;
            self.touch(i, above, *slope, Vector::ZERO);
        }
        for &(i, obstacle) in near {
            let (far, out) = obstacle.nearest(self.ball(i), seconds);
            let Some(push) = self.touch(i, far, out, obstacle.velocity) else {
                continue;
            };
            if let Some(body) = obstacle.gives {
                shoves.push(Shove {
                    body,
                    at: self.ball(i),
                    push: -out * push,
                });
            }
        }
        for i in 0..self.balls.len() {
            let at = self.ball(i);
            for (far, out) in [
                (at.x - around.yard.low.x, Vector::X),
                (around.yard.high.x - at.x, -Vector::X),
                (at.z - around.yard.low.z, Vector::Z),
                (around.yard.high.z - at.z, -Vector::Z),
            ] {
                self.stop(i, far, out);
            }
        }
        for bone in &mut self.bones {
            bone.measure(PIECE);
        }
        for joint in &self.joints {
            let share = muscles::STIFF * PIECE;
            calm(&mut self.bones, [joint.parent, joint.child], share);
        }
        let lies = self.mood.airborne < 0.1;
        let spin_drag = if lies { LYING_DRAG } else { SPIN_DRAG };
        for bone in &mut self.bones {
            bone.velocity *= 1.0 - DRAG * PIECE;
            bone.spin *= 1.0 - spin_drag * PIECE;
            bone.velocity = bone.velocity.clamp_length_max(FASTEST);
            bone.spin = bone.spin.clamp_length_max(FASTEST_SPIN);
        }
    }

    /// How a joint is bent: the turn of the child in the space of the parent.
    /// At most half a circle.
    fn bent(&self, joint: &Joint) -> Vector {
        let (parent, child) = (&self.bones[joint.parent], &self.bones[joint.child]);
        vector(parent.turn.inverse() * child.turn)
    }

    /// Lets a ball rest on something whose surface is `far` from its middle, and rub on it. Returns
    /// how hard it hits, in newton-seconds, if it comes fast.
    fn touch(&mut self, i: usize, far: f32, out: Vector, moves: Vector) -> Option<f32> {
        let ball = self.balls[i];
        let deep = ball.radius - far;
        if deep <= 0.0 {
            return None;
        }
        if ball.limb <= Limb::Chest as usize {
            self.mood.airborne = 0.0;
        }
        let bone = &mut self.bones[ball.limb];
        let skin = bone.turn.inverse() * (bone.point(ball.at) - out * ball.radius - bone.at);
        let went = bone.point(skin) - bone.point_before(skin) - moves * PIECE;
        let came = -went.dot(out);
        let back = deep.min(came.max(0.0) + COMES_OUT * PIECE);
        let arm = bone.turn * skin;
        let weight = 1.0 / bone.gives(arm, out);
        bone.push(arm, out * back * weight);
        let along = went - out * went.dot(out);
        let slid = along.length();
        if slid > 1e-7 {
            let way = along / slid;
            let held = slid.min(ROUGH * back);
            let arm = bone.turn * skin;
            bone.push(arm, -way * held / bone.gives(arm, way));
        }
        (came > SHOVES * PIECE).then(|| came * weight / PIECE)
    }

    /// Stops a ball at a fence that nobody sees. It neither rubs nor throws back.
    fn stop(&mut self, i: usize, far: f32, out: Vector) {
        let ball = self.balls[i];
        let deep = ball.radius - far;
        if deep > 0.0 {
            let bone = &mut self.bones[ball.limb];
            let arm = bone.turn * ball.at;
            bone.push(arm, out * deep / bone.gives(arm, out));
        }
    }

    /// Between belly and chest.
    #[must_use]
    pub fn middle(&self) -> Vector {
        self.middle_between(1.0)
    }

    /// The same, `blend` of the way from the step before to the last one.
    #[must_use]
    pub fn middle_between(&self, blend: f32) -> Vector {
        let at = |i: Limb| {
            self.before[i as usize]
                .0
                .lerp(self.bones[i as usize].at, blend)
        };
        (at(Limb::Belly) + at(Limb::Chest)) / 2.0
    }

    /// Where a part is, for drawing it. The pose moves the part from the upright body of the
    /// [`Build`], whose feet stand at the origin. `blend` is as in [`Doll::middle_between`].
    #[must_use]
    pub fn limb_between(&self, limb: Limb, blend: f32) -> Pose {
        let i = limb as usize;
        let ((at, turn), bone) = (self.before[i], &self.bones[i]);
        let turn = turn.slerp(bone.turn, blend);
        let at = at.lerp(bone.at, blend);
        Pose::from_parts(at - turn * self.middles[i], turn)
    }

    /// Middle and radius of every ball of the body.
    pub(crate) fn touches(&self) -> impl Iterator<Item = (Vector, f32)> + '_ {
        (0..self.balls.len()).map(|i| (self.ball(i), self.balls[i].radius))
    }

    /// A box around the whole body.
    pub(crate) fn bounds(&self) -> (Vector, Vector) {
        self.touches().fold(
            (Vector::INFINITY, Vector::NEG_INFINITY),
            |(low, high), (at, radius)| {
                let around = Vector::splat(radius);
                (low.min(at - around), high.max(at + around))
            },
        )
    }
}

/// The same turn as `bent`, but the way round that is closer to the one `before`.
fn whole(bent: Vector, before: Vector) -> Vector {
    let angle = bent.length();
    if angle < 2.0 {
        return bent;
    }
    let other = bent * (1.0 - TAU / angle);
    if other.distance_squared(before) < bent.distance_squared(before) {
        other
    } else {
        bent
    }
}

/// A number from -1 to 1 that looks random.
fn wobble(seed: f32, which: f32) -> f32 {
    let much = libm::sinf(seed * 12.99 + which * 78.23) * 437.58;
    (much - much.floor()) * 2.0 - 1.0
}
