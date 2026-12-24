use glam::Vec3;
use wars_core::{BurstKind, Owner, Parcel};

use crate::{
    Body, Context, Effect, Gadget, Input, Item, Model, Moment, Order, Part, Reach, Readiness, STEP,
    Threat, aim::launch, over,
};

/// Seconds that it hums before it pulls, and that something flies to it.
const HUMS: f32 = 2.5;
const PULLS: f32 = 1.4;
/// It keeps a machine for this long, in seconds.
const KEEPS: f32 = 14.0;
const COOLS: f32 = 80.0;
/// Share of the times that it goes for a machine, if there is one.
const BORROWS: f32 = 0.5;
/// Seconds until it looks again after it found nothing.
const LOOKS: f32 = 2.0;
/// It finds metal this close to the place that it points at, in metres.
const REACH: f32 = 4.5;
/// It turns this far to each side, in radians.
const SIDE: f32 = 1.2;
/// Machines fly this high over the fence, in metres.
const HIGH: f32 = 3.0;
/// What sticks to it is this far in front of it, in metres.
const FRONT: f32 = 1.5;
/// Furniture hits every wall on its way this hard, in joules, but not more often than so many
/// times a second.
const BREAKS: f32 = 9_000.0;
const OFTEN: f32 = 6.0;

/// Something metal, and where it was.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Metal {
    Machine(Item, Vec3),
    Furniture(Parcel, Vec3),
}

impl Metal {
    fn at(self) -> Vec3 {
        match self {
            Self::Machine(_, at) | Self::Furniture(_, at) => at,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Ready,
    /// Seconds until it pulls.
    Humming(Metal, f32),
    /// Seconds since it began.
    Pulling(Metal, f32),
    /// Seconds until the machine flies back.
    Keeping(Metal, f32),
    Cooling(f32),
}

/// Sends lightning to something metal, and then pulls it over: a machine of the other side for a
/// while, or furniture through the wall. It chooses by itself.
#[derive(Debug)]
pub(crate) struct Magnet {
    state: State,
    id: u32,
    /// To drop in the next step, because the magnet broke.
    lost: Option<Parcel>,
}

impl Default for Magnet {
    fn default() -> Self {
        Self {
            state: State::Ready,
            id: 0,
            lost: None,
        }
    }
}

/// Metal near a place on the other side: a machine, or furniture if there is none.
fn metal(cx: &Context, near: Vec3) -> Option<Metal> {
    let foe = cx.owner.other();
    let machines = cx.bodies.iter().filter(|body| {
        let there = body.owner == foe && !body.away && !body.broken();
        there && body.item.is_metal() && body.at.distance(near) <= REACH
    });
    let machine = machines.min_by(|a, b| a.at.distance(near).total_cmp(&b.at.distance(near)));
    if let Some(body) = machine {
        return Some(Metal::Machine(body.item, body.at));
    }
    let (parcel, at) = cx.world.furniture(near, REACH)?;
    (Owner::of_side(at.z) == foe).then_some(Metal::Furniture(parcel, at))
}

/// Where things stick to it.
fn front(body: &Body) -> Vec3 {
    body.at + launch(body.yaw, 0.0, FRONT)
}

impl Magnet {
    /// Goes for a random machine or for furniture, about as often.
    fn start(&mut self, cx: &mut Context, at: Vec3) {
        let foe = cx.owner.other();
        let metal_ones = |body: &&Body| {
            body.owner == foe && !body.away && !body.broken() && body.item.is_metal()
        };
        let machines = cx.bodies.iter().filter(metal_ones);
        let machines: Vec<Vec3> = machines.map(|body| body.at).collect();
        let one = (cx.roll() * machines.len() as f32) as usize;
        let borrows = !cx.dice.is_fixed(foe) && cx.roll() < BORROWS;
        let near = match machines.get(one).filter(|_| borrows) {
            Some(place) => Some(*place),
            None => cx.target(at, Reach::Straight),
        };
        let Some(found) = near.and_then(|near| metal(cx, near)) else {
            // Nothing there. It looks again a little later.
            self.state = State::Cooling(LOOKS);
            return;
        };
        let way = found.at() - at;
        if let Some(body) = cx.body.as_deref_mut() {
            body.turn(libm::atan2f(way.x, -way.z), SIDE);
        }
        self.state = State::Humming(found, HUMS);
        self.id = cx.new_id();
        cx.happens(Item::Magnet, Moment::Warns, at);
    }

    /// Moves what it pulls to its place `share` of the way.
    fn bring(&self, cx: &mut Context, metal: Metal, to: Vec3, share: f32) {
        let arc = |share: f32| {
            let share = share.clamp(0.0, 1.0);
            // Slow at first, and faster the closer it gets.
            metal.at().lerp(to, share * share)
        };
        match metal {
            Metal::Machine(item, _) => {
                let share = share.clamp(0.0, 1.0);
                let up = 4.0 * HIGH * share * (1.0 - share);
                cx.effects.push(Effect::Pull {
                    owner: cx.owner.other(),
                    item,
                    at: arc(share) + Vec3::Y * up,
                });
            }
            Metal::Furniture(parcel, _) => {
                let (from, at) = (arc(share - STEP / PULLS), arc(share));
                cx.orders.push(Order::Carry {
                    object: parcel.object,
                    at,
                    yaw: 0.0,
                });
                let turn = |share: f32| (share * PULLS * OFTEN) as i32;
                if turn(share) == turn(share - STEP / PULLS) {
                    return;
                }
                // It feels a little ahead, so that the wall breaks before it is inside.
                let ahead = (at - from).normalize_or_zero() * 1.2;
                if let Some(wall) = cx.world.ray(from, at + ahead) {
                    cx.orders.push(Order::Hit {
                        owner: cx.owner,
                        at: wall,
                        direction: ahead,
                        energy: BREAKS,
                    });
                }
            }
        }
    }
}

impl Gadget for Magnet {
    fn step(&mut self, _input: &Input, cx: &mut Context) {
        if let Some(parcel) = self.lost.take() {
            cx.orders.push(Order::Drop {
                object: parcel.object,
            });
        }
        let Some(body) = cx.body.as_deref_mut() else {
            return;
        };
        if body.broken() {
            return;
        }
        let (at, to, on) = (body.middle(), front(body), body.on);
        if cx.pulled {
            return;
        }
        let end = State::Cooling(COOLS * cx.tuning.wait);
        match self.state {
            State::Ready if on => self.start(cx, at),
            State::Ready => {}
            State::Humming(found, left) if over(left - STEP) => {
                // It can have moved, or be gone.
                self.state = metal(cx, found.at()).map_or(end, |found| {
                    cx.happens(Item::Magnet, Moment::Fires, at);
                    cx.orders.push(Order::Burst {
                        kind: BurstKind::Lightning,
                        owner: cx.owner,
                        at: found.at(),
                    });
                    State::Pulling(found, 0.0)
                });
            }
            State::Humming(found, left) => self.state = State::Humming(found, left - STEP),
            State::Pulling(found, since) => {
                let to = match found {
                    Metal::Machine(..) => to,
                    // By its middle.
                    Metal::Furniture(..) => to + Vec3::Y * 1.1,
                };
                self.bring(cx, found, to, (since + STEP) / PULLS);
                self.state = State::Pulling(found, since + STEP);
                if since + STEP < PULLS {
                    return;
                }
                cx.happens(Item::Magnet, Moment::Works, to);
                self.state = match found {
                    Metal::Machine(..) => State::Keeping(found, KEEPS),
                    Metal::Furniture(parcel, _) => {
                        self.lost = Some(parcel);
                        cx.happens(Item::Magnet, Moment::Ends, at);
                        end
                    }
                };
            }
            State::Keeping(found, left) if over(left - STEP) => {
                cx.happens(Item::Magnet, Moment::Ends, found.at());
                self.state = end;
            }
            State::Keeping(found, left) => {
                // In the last second it flies back.
                self.bring(cx, found, to, left.min(1.0));
                self.state = State::Keeping(found, left - STEP);
            }
            State::Cooling(left) if over(left - STEP) => self.state = State::Ready,
            State::Cooling(left) => self.state = State::Cooling(left - STEP),
        }
    }

    fn broke(&mut self) {
        if let State::Pulling(Metal::Furniture(parcel, _), _) = self.state {
            self.lost = Some(parcel);
        }
        self.state = State::Cooling(COOLS / 2.0);
    }

    fn readiness(&self) -> Readiness {
        match self.state {
            State::Ready => Readiness::Ready,
            State::Humming(_, left) => Readiness::OnItsWay(left),
            State::Pulling(_, since) => Readiness::OnItsWay((PULLS - since).max(0.0)),
            State::Keeping(_, left) => Readiness::OnItsWay(left),
            State::Cooling(left) => Readiness::Waiting((left / COOLS).min(1.0)),
        }
    }

    fn threats(&self, out: &mut Vec<Threat>) {
        if let State::Humming(found, left) = self.state {
            out.push(Threat {
                id: self.id,
                item: Item::Magnet,
                at: found.at(),
                radius: BurstKind::Lightning.blast().reach,
                left,
            });
        }
    }

    fn show(&self, body: Option<&Body>, out: &mut Vec<Part>) {
        let Some(body) = body else { return };
        let hum = match self.state {
            State::Humming(_, left) => libm::sinf(left * 60.0) * 0.04,
            _ => 0.0,
        };
        out.push(Part {
            roll: if body.broken() { 0.3 } else { hum },
            ..Part::new(Model::Magnet, body.at, body.yaw)
        });
    }
}
