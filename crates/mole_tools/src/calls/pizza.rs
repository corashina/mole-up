use glam::Vec3;
use mole_core::Owner;

use super::{Call, CallEvent, Moment, Turn};
use crate::{Order, STEP, over, tools::World};

/// Seconds from the call until the courier rings, and until they give up.
const COMES: f32 = 6.0;
const RINGS: f32 = 14.0;
/// Whoever opens stands this close to the courier for this long, in metres and seconds. With the
/// way to the door it takes about 8 seconds.
const NEAR: f32 = 1.8;
const TALKS: f32 = 4.0;
/// Coins that go to the caller when nobody opens.
const BILL: u32 = 60;
const LEAVES: f32 = 5.0;
/// Metres per second.
const WALKS: f32 = 2.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Courier {
    /// Seconds until they ring.
    Coming {
        left: f32,
    },
    /// Seconds until they give up, and seconds for which somebody has stood at the door.
    Ringing {
        left: f32,
        talked: f32,
    },
    Leaving {
        since: f32,
    },
}

/// A courier at the other person's door. That person goes there, or pays for the pizza.
#[derive(Clone, Copy, Debug)]
pub struct Pizza {
    /// Who phoned.
    pub owner: Owner,
    /// Where the courier rings.
    pub door: Vec3,
    pub courier: Courier,
}

impl Pizza {
    pub(super) fn new(owner: Owner, door: Vec3) -> Self {
        Self {
            owner,
            door,
            courier: Courier::Coming { left: COMES },
        }
    }

    #[must_use]
    pub fn rings(&self) -> bool {
        matches!(self.courier, Courier::Ringing { .. })
    }

    /// Seconds until the courier rings, below 0 after that.
    #[must_use]
    pub fn rings_in(&self) -> f32 {
        match self.courier {
            Courier::Coming { left } => left,
            _ => f32::NEG_INFINITY,
        }
    }

    /// Where the courier walks: in from the side of the house, along its front, and back.
    #[must_use]
    pub fn position(&self) -> Vec3 {
        let seconds = match self.courier {
            Courier::Coming { left } => left,
            Courier::Ringing { .. } => 0.0,
            Courier::Leaving { since } => since,
        };
        self.door - Vec3::X * self.owner.sign() * WALKS * seconds
    }

    /// Share of the talk at the door that is over, while the courier rings.
    #[must_use]
    pub fn talked(&self) -> Option<f32> {
        match self.courier {
            Courier::Ringing { talked, .. } => Some(talked / TALKS),
            _ => None,
        }
    }

    /// Returns false when the courier is out of sight.
    pub(super) fn step(&mut self, turn: &mut Turn<'_, impl World>) -> bool {
        let host = self.owner.other();
        let person = &turn.people[host.index()];
        let moment = match &mut self.courier {
            Courier::Coming { left } => {
                *left -= STEP;
                if !over(*left) {
                    return true;
                }
                self.courier = Courier::Ringing {
                    left: RINGS,
                    talked: 0.0,
                };
                Moment::Arrived
            }
            Courier::Ringing { left, talked } => {
                if !person.down && person.feet().distance(self.door) < NEAR {
                    *talked += STEP;
                } else {
                    *left -= STEP;
                }
                let moment = if over(TALKS - *talked) {
                    Moment::Done
                } else if over(*left) {
                    turn.orders.push(Order::Give {
                        from: host,
                        coins: BILL.min(person.coins),
                    });
                    Moment::NobodyOpened
                } else {
                    return true;
                };
                self.courier = Courier::Leaving { since: 0.0 };
                moment
            }
            Courier::Leaving { since } => {
                *since += STEP;
                return *since < LEAVES;
            }
        };
        turn.events.push(CallEvent {
            owner: self.owner,
            call: Call::Pizza,
            moment,
            at: self.door,
        });
        true
    }
}
