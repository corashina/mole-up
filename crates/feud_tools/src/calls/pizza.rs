use feud_core::Owner;
use glam::Vec3;

use super::Visit;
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
const LEAVES: f32 = 5.0;
/// Metres per second on the scooter.
const RIDES: f32 = 4.0;
/// The side fences are this far from the middle along x. The scooter jumps over them.
const FENCE: f32 = 12.0;
const JUMP: [f32; 2] = [2.2, 1.7];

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
    /// Who phoned.
    owner: Owner,
    /// Where the courier rings.
    door: Vec3,
    courier: Courier,
    id: u32,
}

impl Pizza {
    /// In from the side of the house, along its front, and out on the other side.
    fn position(&self) -> Vec3 {
        let seconds = match self.courier {
            Courier::Coming { left } => -left,
            Courier::Ringing { .. } => 0.0,
            Courier::Leaving { since } => since,
        };
        let x = self.door.x + self.owner.sign() * RIDES * seconds;
        let [half, high] = JUMP;
        let off = (x.abs() - FENCE) / half;
        Vec3::new(x, high * (1.0 - off * off).max(0.0), self.door.z)
    }
}

impl Visit for Pizza {
    const ITEM: Item = Item::Pizza;

    fn new(_caller: &Person, _mark: Vec3, cx: &mut Context) -> Self {
        Self {
            owner: cx.owner,
            door: cx.world.door(cx.owner.other()),
            courier: Courier::Coming { left: COMES },
            id: cx.new_id(),
        }
    }

    fn step(&mut self, input: &Input, cx: &mut Context) -> bool {
        let host = input.foe;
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
        let yaw = self.owner.sign() * std::f32::consts::FRAC_PI_2;
        out.push(Part::new(Model::Courier, self.position(), yaw));
    }
}
