use glam::Vec3;
use wars_core::{BurstKind, Owner, Parcel};

use crate::{
    Body, Context, Gadget, Input, Item, Load, Model, Moment, Order, Part, Person, Readiness,
    Refusal, STEP, Threat, aim::landing_of, over, tools::Rock,
};

/// It looks for furniture around a place this far ahead, in metres, and pulls it out of the house
/// through the wall.
const AHEAD: f32 = 3.0;
const REACH: f32 = 3.0;
/// Seconds until the furniture sticks to the nozzle.
const SUCKS: f32 = 0.9;
/// The motor howls this long before the furniture leaves, in seconds.
const HOWLS: f32 = 1.3;
/// Seconds until it can suck again after a shot.
const COOLS: f32 = 45.0;
/// Where the nozzle ends, seen from the eyes: ahead, to the right and up, in metres.
const NOZZLE: [f32; 3] = [1.3, 0.45, -0.3];

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Empty,
    /// Something flies from a place to the nozzle, for so many seconds now.
    Sucking(Parcel, Vec3, f32),
    /// Seconds for which the fire button has filled the power.
    Loaded(Parcel, Option<f32>),
    /// Speed of the shot, and seconds until it leaves.
    Howling(Parcel, f32, f32),
    Cooling(f32),
}

/// Sucks furniture out of the own house and shoots it over the fence, together with a bag full of
/// dust that bursts there.
#[derive(Debug)]
pub(crate) struct Vacuum {
    state: State,
    threat: Option<Threat>,
    /// Where it is in the hands, for whoever holds it.
    held: Option<(Vec3, f32, f32)>,
    /// To drop in the next step, because the person has let go.
    lost: Option<Parcel>,
    /// What it has shot, until that lands, and then where the bag bursts.
    shot: Option<Parcel>,
    bursts: Option<Vec3>,
}

impl Default for Vacuum {
    fn default() -> Self {
        Self {
            state: State::Empty,
            threat: None,
            held: None,
            lost: None,
            shot: None,
            bursts: None,
        }
    }
}

/// The middle of furniture that sticks to the nozzle. Large things are farther away and lower, so
/// that the person can look over them.
fn nozzle(person: &Person, parcel: Parcel) -> Vec3 {
    let look = person.intent.look();
    let right = look.cross(Vec3::Y).normalize_or(Vec3::X);
    let [ahead, aside, up] = NOZZLE;
    let radius = f32::from(parcel.radius) / 100.0;
    let at = person.eye
        + look * (ahead + radius)
        + right * (aside + 0.3 * radius)
        + Vec3::Y * (up - 0.6 * radius);
    at.with_y(at.y.max(0.6 * radius))
}

impl Vacuum {
    fn suck(&mut self, input: &Input, cx: &mut Context) {
        let look = input.person.intent.look();
        let around = input.person.eye + look * AHEAD;
        let found = cx.world.furniture(around, REACH);
        let own = found.filter(|(_, at)| Owner::of_side(at.z) == cx.owner);
        let Some((parcel, at)) = own else {
            return cx.refuse(Refusal::NothingToSuck);
        };
        self.state = State::Sucking(parcel, at, 0.0);
        cx.happens(Item::Vacuum, Moment::Warns, at);
    }

    /// Says where the furniture will land, for the other side.
    fn warn(&mut self, input: &Input, cx: &mut Context, parcel: Parcel, speed: f32, left: f32) {
        let load = Load::Furniture(parcel);
        let velocity = input.person.intent.look() * speed;
        let radius = f32::from(parcel.radius) / 100.0;
        let landing = landing_of(cx.world, nozzle(input.person, parcel), velocity, radius);
        let id = self.threat.map_or_else(|| cx.new_id(), |threat| threat.id);
        self.threat = Some(Threat {
            id,
            item: Item::Vacuum,
            at: landing.at,
            radius: load.reach(),
            left: left + landing.seconds,
        });
    }

    fn parcel(&self) -> Option<Parcel> {
        match self.state {
            State::Sucking(parcel, ..) | State::Loaded(parcel, _) | State::Howling(parcel, ..) => {
                Some(parcel)
            }
            State::Empty | State::Cooling(_) => None,
        }
    }
}

impl Gadget for Vacuum {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        if let Some(parcel) = self.lost.take() {
            cx.orders.push(Order::Drop {
                object: parcel.object,
            });
        }
        if let Some(at) = self.bursts.take() {
            cx.orders.push(Order::Burst {
                kind: BurstKind::Dust,
                owner: cx.owner,
                at,
            });
        }
        // A shot that has left is still a threat until it lands.
        if self.parcel().is_none()
            && let Some(threat) = &mut self.threat
        {
            threat.left -= STEP;
            if over(threat.left) {
                self.threat = None;
            }
        }
        if let State::Cooling(left) = self.state {
            self.state = if over(left - STEP) {
                State::Empty
            } else {
                State::Cooling(left - STEP)
            };
        }
        self.held = None;
        if !input.used {
            return;
        }
        let intent = input.person.intent;
        let at = self
            .parcel()
            .map_or(input.person.eye, |parcel| nozzle(input.person, parcel));
        self.held = Some((input.person.eye, intent.yaw, intent.pitch));
        let mut holds = |parcel: Parcel, at: Vec3| {
            cx.orders.push(Order::Carry {
                object: parcel.object,
                at,
                yaw: intent.yaw,
            });
        };
        match self.state {
            State::Empty if input.pressed => self.suck(input, cx),
            State::Cooling(_) if input.pressed => cx.refuse(Refusal::Loading),
            State::Empty | State::Cooling(_) => {}
            State::Sucking(parcel, from, since) => {
                let share = (since + STEP) / SUCKS;
                // Slow at first, and then all at once.
                holds(parcel, from.lerp(at, (share * share).min(1.0)));
                self.state = State::Sucking(parcel, from, since + STEP);
                if share >= 1.0 && !input.fire {
                    self.state = State::Loaded(parcel, None);
                    cx.happens(Item::Vacuum, Moment::Works, at);
                }
            }
            State::Loaded(parcel, filled) => {
                holds(parcel, at);
                self.state = match filled {
                    _ if input.fire => State::Loaded(parcel, Some(filled.unwrap_or(0.0) + STEP)),
                    None => self.state,
                    Some(filled) => {
                        let [slow, fast] = Rock::SPEED;
                        let speed = slow + (fast - slow) * (filled / Rock::FILL).min(1.0);
                        self.warn(input, cx, parcel, speed, HOWLS);
                        cx.happens(Item::Vacuum, Moment::Warns, at);
                        State::Howling(parcel, speed, HOWLS)
                    }
                };
            }
            State::Howling(parcel, speed, left) if over(left - STEP) => {
                self.warn(input, cx, parcel, speed, 0.0);
                cx.orders.push(Order::Launch {
                    load: Load::Furniture(parcel),
                    owner: cx.owner,
                    at,
                    velocity: intent.look() * speed,
                });
                cx.happens(Item::Vacuum, Moment::Fires, at);
                self.shot = Some(parcel);
                self.state = State::Cooling(COOLS * cx.tuning.wait);
            }
            State::Howling(parcel, speed, left) => {
                holds(parcel, at);
                self.warn(input, cx, parcel, speed, left - STEP);
                self.state = State::Howling(parcel, speed, left - STEP);
            }
        }
    }

    fn landed(&mut self, load: Load, at: Vec3) {
        if let Some(parcel) = self.shot
            && load == Load::Furniture(parcel)
        {
            self.shot = None;
            self.bursts = Some(at);
        }
    }

    fn let_go(&mut self) {
        if let Some(parcel) = self.parcel() {
            self.lost = Some(parcel);
            self.state = State::Empty;
            self.threat = None;
        }
    }

    fn readiness(&self) -> Readiness {
        match self.state {
            State::Cooling(left) => Readiness::Waiting((left / COOLS).min(1.0)),
            _ => Readiness::Ready,
        }
    }

    fn power(&self) -> Option<f32> {
        match self.state {
            State::Loaded(_, Some(filled)) => Some((filled / Rock::FILL).min(1.0)),
            _ => None,
        }
    }

    fn threats(&self, out: &mut Vec<Threat>) {
        out.extend(self.threat);
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        if let Some((eye, yaw, pitch)) = self.held {
            out.push(Part {
                pitch,
                ..Part::new(Model::Vacuum, eye, yaw)
            });
        }
    }
}
