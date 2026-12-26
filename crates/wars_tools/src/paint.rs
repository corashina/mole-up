//! Paint on a house shows Grandpa, the Son and the machines where to attack.

use glam::Vec3;
use wars_core::Owner;

use crate::{Item, Model, Part, Reach, STEP, World, auto, over};

/// Family attacks the paint for this long, in seconds.
const FRESH: f32 = 20.0;
/// It is dry after this many seconds, even if a machine has not shot at it yet.
const DRY: f32 = 100.0;
/// A machine that sends several shots at once has this long for all of them, in seconds.
const VOLLEY: f32 = 5.0;
/// Seconds between two looks at whether something still stands there.
const LOOK: f32 = 0.5;

/// The mark of one person on the house of the other side.
#[derive(Clone, Debug, PartialEq)]
pub struct Paint {
    pub at: Vec3,
    /// Out of the wall or the roof.
    pub out: Vec3,
    age: f32,
    look: f32,
    /// Machines that have shot at it, and when.
    shots: Vec<(Item, f32)>,
}

impl Paint {
    /// `None` if there is nothing to paint, such as on the lawn. `foe` lives in the house.
    pub(crate) fn new(world: &impl World, foe: Owner, at: Vec3) -> Option<Self> {
        auto::stands(at, foe).then(|| Self {
            at,
            out: auto::facing(world, foe, at),
            age: 0.0,
            look: LOOK,
            shots: Vec::new(),
        })
    }

    /// Whether people still go for it.
    #[must_use]
    pub fn is_fresh(&self) -> bool {
        self.age < FRESH
    }

    /// Where a machine shoots, if this is its next shot since the paint came.
    pub(crate) fn target(
        &mut self,
        world: &(impl World + ?Sized),
        foe: Owner,
        item: Item,
        (from, reach): (Vec3, Reach),
    ) -> Option<Vec3> {
        let before = self.shots.iter().find(|shot| shot.0 == item);
        if before.is_some_and(|shot| self.age - shot.1 > VOLLEY) {
            return None;
        }
        let at = auto::close_to(world, foe, from, reach, self.at)?;
        if before.is_none() {
            self.shots.push((item, self.age));
        }
        Some(at)
    }

    /// Lets one step pass. `machines` are those that could still shoot. Returns false once it has
    /// done its work.
    pub(crate) fn lasts(
        &mut self,
        world: &impl World,
        foe: Owner,
        mut machines: impl Iterator<Item = Item>,
    ) -> bool {
        self.age += STEP;
        self.look -= STEP;
        if over(self.look) {
            self.look = LOOK;
            let from = Vec3::new(self.at.x, 2.0, 0.0);
            let there = |reach| auto::close_to(world, foe, from, reach, self.at).is_some();
            if !there(Reach::Straight) && !there(Reach::Above) {
                return false;
            }
        }
        let waits = machines.any(|item| self.shots.iter().all(|shot| shot.0 != item));
        self.age < DRY && (waits || self.is_fresh())
    }

    pub(crate) fn part(&self) -> Part {
        // Up leans to the front when the front goes down.
        Part {
            pitch: -libm::acosf(self.out.y.clamp(-1.0, 1.0)),
            ..Part::new(Model::Paint, self.at, libm::atan2f(self.out.x, -self.out.z))
        }
    }
}
