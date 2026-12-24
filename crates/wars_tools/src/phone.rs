use glam::Vec3;
use wars_core::{GRAVITY, Owner};

use crate::{Load, STEP, aim::first_touch, over, tools::World};

/// Coins for one plane.
pub const CALL_PRICE: u32 = 100;
/// Seconds from the call until it drops its load.
const COMES_AFTER: f32 = 10.0;
/// It is in sight for this long before and after the drop, in seconds.
const IN_SIGHT: f32 = 4.0;
/// The attacked side is warned this long before the load lands, in seconds.
const HEARD: f32 = 5.0;
/// Heights in metres by [`Owner::index`], so that two planes never meet, and speed in metres per
/// second.
const HEIGHTS: [f32; 2] = [30.0, 25.0];
const SPEED: f32 = 18.0;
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

    /// Where the plane is, while it is in sight.
    #[must_use]
    pub fn position(&self) -> Option<Vec3> {
        (self.left.abs() <= IN_SIGHT).then(|| self.hatch() - self.heading * SPEED * self.left)
    }

    /// Lets time pass. Returns whether the load drops now.
    pub(crate) fn fly(&mut self) -> bool {
        let before = self.left;
        self.left -= STEP;
        !over(before) && over(self.left)
    }

    /// A rocket scared the pilot: the load falls where the plane is now.
    pub(crate) fn drop_now(&mut self) {
        if let Some(here) = self.position().filter(|_| self.left > 0.0) {
            self.at = here.with_y(0.0);
            // The next step drops it and looks what is below.
            self.left = STEP;
        }
    }

    pub(crate) fn gone(&self) -> bool {
        self.left < -IN_SIGHT
    }
}
