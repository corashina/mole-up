//! Everything that goes off without a hole in the lawn: what weapons throw, and what tools set off.

use rapier3d::math::Vector;
use wars_core::{Blast, BurstKind, Owner};

use crate::{Event, Sim};

/// Something that goes off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub kind: BurstKind,
    /// Who sent it.
    pub owner: Owner,
    pub at: Vector,
}

impl Sim {
    /// Lets something go off at the start of the next step, which also reports it. It breaks the
    /// house around it and throws people and loose things, as its [`Blast`] says.
    pub fn burst(&mut self, burst: Burst) {
        self.bursts.push(burst);
    }

    /// Lets acid or embers eat the walls around a point for one more moment. `seconds` is how long
    /// a laser would need for the same work in the middle.
    pub fn eat(&mut self, at: Vector, radius: f32, seconds: f32) {
        self.bites.push((at, radius, seconds));
    }

    pub(crate) fn go_off_all(&mut self) {
        for burst in std::mem::take(&mut self.bursts) {
            let Burst { kind, owner, at } = burst;
            self.events.push(Event::Burst { kind, owner, at });
            let blast = kind.blast();
            self.house.burst(at, &blast, &mut self.events);
            self.shake(at, &blast);
        }
        for (at, radius, seconds) in std::mem::take(&mut self.bites) {
            self.house.eat(at, radius, seconds, &mut self.events);
        }
    }

    /// Throws people who are too close.
    fn shake(&mut self, at: Vector, blast: &Blast) {
        if blast.power <= 0.0 {
            return;
        }
        for owner in Owner::BOTH {
            // From the feet up to the head.
            let near = self.feet(owner).is_some_and(|feet| {
                let height = (at.y - feet.y).clamp(0.0, crate::PERSON_HEIGHT);
                (feet + Vector::Y * height).distance(at) < blast.reach
            });
            if near {
                self.sit_down(owner);
            }
        }
    }
}
