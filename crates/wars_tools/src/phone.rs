use glam::Vec3;
use wars_core::{GRAVITY, Owner};

use crate::{Load, STEP, aim::first_touch, over, tools::World};

/// Coins for one plane.
pub const CALL_PRICE: u32 = 100;
/// Seconds from the call until it drops its load.
const COMES_AFTER: f32 = 10.0;
/// It is over the plot for this long before and after the drop, in seconds. Rockets reach it only
/// then, and its owner can call the next one afterwards.
const CLOSE: f32 = 4.0;
/// It flies this long after the drop, in seconds. By then it is far out of sight, as at the call.
const LEAVES_FOR: f32 = COMES_AFTER;
/// The attacked side is warned this long before the load lands, in seconds.
const HEARD: f32 = 5.0;
/// Heights in metres by [`Owner::index`], so that two planes never meet, and speed in metres per
/// second around the drop.
const HEIGHTS: [f32; 2] = [25.0, 30.0];
const SPEED: f32 = 18.0;
/// It brakes until this many seconds before the drop, and speeds up again as long after it. A plane
/// that flies straight away at one speed looks as if it stood still. In seconds, and in metres per
/// second squared.
const STEADY: f32 = 3.0;
const THRUST: f32 = 12.0;
/// Of its load, which does not fall through a small hole, in metres.
const HALF_WIDTH: f32 = 0.6;

/// A plane that somebody phoned for.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub owner: Owner,
    pub load: Load,
    /// Where the load will land.
    pub at: Vec3,
    /// Level direction in which it flies.
    pub heading: Vec3,
    /// Seconds until the drop, below 0 after it.
    pub left: f32,
    /// It still has its load.
    pub loaded: bool,
    pub(crate) id: u32,
}

impl Plane {
    pub(crate) fn new(
        owner: Owner,
        load: Load,
        id: u32,
        eye: Vec3,
        mark: Vec3,
        world: &(impl World + ?Sized),
    ) -> Self {
        let mut plane = Self {
            owner,
            load,
            at: mark,
            heading: (mark - eye).with_y(0.0).normalize_or(Vec3::NEG_Z),
            left: COMES_AFTER,
            loaded: true,
            id,
        };
        plane.look_down(world);
        plane
    }

    fn height(&self) -> f32 {
        HEIGHTS[self.owner.index()]
    }

    /// Where the load leaves the plane. It falls straight down.
    pub(crate) fn hatch(&self) -> Vec3 {
        self.at.with_y(self.height())
    }

    /// Finds what is below now: a roof can be gone since the call.
    pub(crate) fn look_down(&mut self, world: &(impl World + ?Sized)) {
        let (hatch, lawn) = (self.hatch(), self.at.with_y(0.0));
        let share = first_touch(world, hatch, lawn - hatch, HALF_WIDTH);
        self.at = hatch.lerp(lawn, share.unwrap_or(1.0));
    }

    /// Seconds until the load lands.
    #[must_use]
    pub fn lands_in(&self) -> f32 {
        self.left + libm::sqrtf(2.0 * (self.height() - self.at.y) / GRAVITY)
    }

    /// Whether the attacked side knows about it.
    #[must_use]
    pub fn heard(&self) -> bool {
        self.lands_in() <= HEARD
    }

    /// Where the plane is, `blend` of the way from the step before to the last one. It comes out of
    /// the distance and goes back into it.
    #[must_use]
    pub fn position(&self, blend: f32) -> Vec3 {
        let left = self.left + STEP * (1.0 - blend);
        let fast = (left.abs() - STEADY).max(0.0);
        let away = SPEED * left.abs() + 0.5 * THRUST * fast * fast;
        self.hatch() - self.heading * away.copysign(left)
    }

    /// Whether it is over the plot, and not in the distance.
    #[must_use]
    pub fn close(&self) -> bool {
        self.left.abs() <= CLOSE
    }

    /// Lets time pass. Returns whether the load should drop now.
    pub(crate) fn fly(&mut self) -> bool {
        let before = self.left;
        self.left -= STEP;
        !over(before) && over(self.left)
    }

    /// A rocket scared the pilot: the load falls where the plane is now.
    /// Returns false if it was about to do that anyway.
    pub(crate) fn drop_now(&mut self) -> bool {
        let early = self.close() && self.left > STEP;
        if early {
            self.at = self.position(1.0).with_y(0.0);
            // The next step drops it and looks what is below.
            self.left = STEP;
        }
        early
    }

    /// Whether it has done its work, so that its owner can call the next one.
    pub(crate) fn done(&self) -> bool {
        self.left < -CLOSE
    }

    /// Whether nobody can see it any more.
    pub(crate) fn gone(&self) -> bool {
        self.left < -LEAVES_FOR
    }
}
