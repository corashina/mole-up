use glam::Vec3;

use super::{Vehicle, Visit};
use crate::{Context, Input, Item, Model, Moment, Order, Part, Person, STEP, Threat, over};

/// Seconds from the call until the courier rings, and until they give up.
const COMES: f32 = 6.0;
const RINGS: f32 = 14.0;
/// Whoever opens stands this close to the courier for this long, in metres and seconds. With the
/// way to the door it takes about 8 seconds.
const NEAR: f32 = 1.8;
const TALKS: f32 = 4.0;
/// Coins that go to the caller when nobody opens.
const BILL: u32 = 60;
const LEAVES: f32 = 6.0;
/// Metres per second on the scooter.
const RIDES: f32 = 4.0;
/// The scooter jumps over the side fence and both lanes of the street in one go, high enough for a
/// truck that stands there. The middle of the jump along x, half its length and its height, in
/// metres.
const STREET: f32 = 15.7;
const JUMP: [f32; 2] = [5.4, 6.5];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Courier {
    /// Seconds until they ring.
    Coming { left: f32 },
    /// Seconds until they give up, and seconds for which somebody has stood at the door.
    Ringing { left: f32, talked: f32 },
    /// Seconds since they left.
    Leaving { since: f32 },
}

/// A courier at the other person's door. That person goes there, or pays for the pizza.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pizza {
    /// Where the courier rings.
    door: Vec3,
    /// The sides from where the courier comes and to where they leave, along x.
    sides: [f32; 2],
    courier: Courier,
    id: u32,
}

impl Pizza {
    /// In from the side of the house, along its front, and out again.
    fn position(&self) -> Vec3 {
        let aside = match self.courier {
            Courier::Coming { left } => self.sides[0] * left,
            Courier::Ringing { .. } => 0.0,
            Courier::Leaving { since } => self.sides[1] * since,
        };
        let x = self.door.x + RIDES * aside;
        let [half, high] = JUMP;
        let off = (x.abs() - STREET) / half;
        Vec3::new(x, high * (1.0 - off * off).max(0.0), self.door.z)
    }
}

/// The side where no truck or crane is at work, and otherwise the first one.
fn free_side(first: f32, traffic: &[Vehicle]) -> f32 {
    let busy = |side: f32| traffic.iter().any(|vehicle| vehicle.is_beside(side));
    if busy(first) && !busy(-first) {
        -first
    } else {
        first
    }
}

impl Visit for Pizza {
    const ITEM: Item = Item::Pizza;

    fn new(_caller: &Person, _mark: Vec3, cx: &mut Context) -> Self {
        let from = free_side(-cx.owner.sign(), cx.traffic);
        Self {
            sides: [from, -from],
            door: cx.world.door(cx.owner.other()),
            courier: Courier::Coming { left: COMES },
            id: cx.new_id(),
        }
    }

    fn step(&mut self, input: &Input, cx: &mut Context) -> bool {
        let host = input.foe;
        if matches!(self.courier, Courier::Ringing { .. }) {
            self.sides[1] = free_side(-self.sides[0], cx.traffic);
        }
        match &mut self.courier {
            Courier::Coming { left } => {
                *left -= STEP;
                if over(*left) {
                    self.courier = Courier::Ringing {
                        left: RINGS,
                        talked: 0.0,
                    };
                    cx.happens(Item::Pizza, Moment::Warns, self.door);
                }
            }
            Courier::Ringing { left, talked } => {
                if !host.down && host.feet().distance(self.door) < NEAR {
                    *talked += STEP;
                } else {
                    *left -= STEP;
                }
                if over(TALKS - *talked) {
                    // Somebody opened and got a pizza for nothing.
                    self.courier = Courier::Leaving { since: 0.0 };
                    cx.happens(Item::Pizza, Moment::Works, self.door);
                    cx.happens(Item::Pizza, Moment::Ends, self.door);
                } else if over(*left) {
                    self.courier = Courier::Leaving { since: 0.0 };
                    cx.orders.push(Order::Give {
                        from: cx.owner.other(),
                        coins: BILL.min(host.coins),
                    });
                    cx.happens(Item::Pizza, Moment::Ends, self.door);
                }
            }
            Courier::Leaving { since } => {
                *since += STEP;
                return *since < LEAVES;
            }
        }
        true
    }

    fn begins_in(&self) -> f32 {
        match self.courier {
            Courier::Coming { left } => left,
            _ => f32::NEG_INFINITY,
        }
    }

    /// Not a danger, but the host has to know where to go, and by when.
    fn threat(&self) -> Option<Threat> {
        let Courier::Ringing { left, .. } = self.courier else {
            return None;
        };
        Some(Threat {
            id: self.id,
            item: Item::Pizza,
            at: self.door,
            radius: 0.0,
            left,
        })
    }

    fn show(&self, out: &mut Vec<Part>) {
        let heads = match self.courier {
            Courier::Leaving { .. } => self.sides[1],
            _ => -self.sides[0],
        };
        let yaw = heads * std::f32::consts::FRAC_PI_2;
        out.push(Part::new(Model::Courier, self.position(), yaw));
    }
}
