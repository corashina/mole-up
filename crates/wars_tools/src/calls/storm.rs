//! A storm to order. A dark cloud comes over the other house, rain makes its walls soft, lightning
//! strikes the roof, and then a tornado walks through the house.
//!
//! The attacked side can blow the tornado away with a leaf blower. It never comes near the fence.
//!
//! What it reports as [`Moment`]: `Called`, `Warns` when the cloud rumbles, `Fires` for each bolt,
//! `Works` when the tornado touches the ground, `Stopped` when somebody has blown it away, and
//! `Ends` when it goes.

use glam::Vec3;
use wars_core::Owner;

use crate::{
    Context, Effect, Gadget, Input, Item, Moment, Order, Person, Readiness, Refusal, STEP, Threat,
    over,
};

/// Seconds from the call until the cloud rumbles, until it rains, and until each bolt.
const RUMBLES: f32 = 3.0;
const RAINS: f32 = 7.0;
const BOLTS: [f32; 3] = [9.5, 12.0, 14.5];
/// The tornado touches the ground after so many seconds, and then walks for so many.
const TOUCHES: f32 = 17.0;
const WALKS: f32 = 9.0;
/// Then the cloud goes away for so many seconds.
const CLEARS: f32 = 5.0;
/// The attacked side is warned this long before the tornado, in seconds.
const HEARD: f32 = 8.0;

/// Bolts strike within this distance of the marked place, in metres. They come from this height.
const ASIDE: f32 = 2.6;
const SKY: f32 = 15.0;
/// What a bolt does to a house in joules, and to machines and people within some metres.
const BOLT: f32 = 9000.0;
const BOLT_REACH: f32 = 1.6;
const BOLT_HARM: u32 = 2;
/// A bolt can be seen for this long, in seconds.
const BOLT_SHOWS: f32 = 0.3;

/// Rain softens the walls within this distance of the marked place, in metres. They stay soft for
/// so many seconds, and it wets them once in a while.
const SOAKS: f32 = 2.4;
const SOFT_FOR: f32 = 6.0;
const SOAKS_EVERY: f32 = 1.0;

/// The tornado walks past the house from one side to the other, this far from the middle at both
/// ends, in metres.
const BESIDE: f32 = 6.6;
/// It sways by so many metres to the front and back, and so many times on its way.
const SWAYS: f32 = 1.1;
const TURNS: f32 = 1.5;
/// Between these distances from the fence, and this far from the middle along x, in metres.
const DEEP: [f32; 2] = [4.0, 19.0];
const WIDE: f32 = 10.0;
/// It takes along what is loose within this radius up to this height, in metres, and turns at this
/// speed in metres per second.
const RADIUS: f32 = 2.6;
const HEIGHT: f32 = 7.5;
const SPEED: f32 = 9.0;
/// People closer than this fall over, in metres.
const KNOCKS: f32 = 1.9;
/// It throws them around itself and up at these speeds, in metres per second.
const AROUND: f32 = 3.0;
const LIFTS: f32 = 5.0;
/// Seconds between two pieces that it tears out, and with how many joules.
const TEARS_EVERY: f32 = 0.7;
const TEARS: f32 = 6000.0;
/// It feels for walls at these heights, one after the other, in metres.
const HEIGHTS: [f32; 5] = [2.2, 4.6, 1.2, 5.8, 3.4];

/// A leaf blower pushes it at this speed in metres per second, and after so many seconds in that wind
/// it falls apart.
const PUSHED: f32 = 2.6;
const WITHSTANDS: f32 = 2.5;

/// What one sees and hears of an ordered storm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storm {
    /// The lawn below the middle of the cloud.
    pub at: Vec3,
    /// How far the cloud has gathered, from 0 to 1.
    pub cloud: f32,
    /// How hard it rains below it, from 0 to 1.
    pub rain: f32,
    /// Where the last bolt struck, and the seconds since then.
    pub bolt: Option<(Vec3, f32)>,
    /// Where the foot of the tornado is, and how much of it there is, from 0 to 1.
    pub tornado: Option<(Vec3, f32)>,
}

/// One storm, from the call to the clear sky.
#[derive(Clone, Copy, Debug)]
struct Visit {
    id: u32,
    side: Owner,
    /// The marked place on the lawn, and the way that the tornado walks along x: 1 or -1.
    mark: Vec3,
    way: f32,
    age: f32,
    bolt: Option<(Vec3, f32)>,
    /// How far leaf blowers have pushed the tornado, and for how many seconds.
    pushed: Vec3,
    weary: f32,
    /// When the tornado goes. Earlier if somebody blows it away.
    ends: f32,
    torn: u32,
}

impl Visit {
    /// Whether this moment, in seconds since the call, comes in this step.
    fn now(&self, moment: f32) -> bool {
        !over(moment - self.age + STEP) && over(moment - self.age)
    }

    /// Where the foot of the tornado is, or will come down.
    fn foot(&self) -> Vec3 {
        let share = ((self.age - TOUCHES) / WALKS).clamp(0.0, 1.0);
        let x = self.way * BESIDE * (2.0 * share - 1.0);
        let sway = libm::sinf((share * 2.0 - 1.0) * std::f32::consts::PI * TURNS) * SWAYS;
        let to = Vec3::new(x, 0.0, self.mark.z + sway) + self.pushed;
        let deep = (to.z * self.side.sign()).clamp(DEEP[0], DEEP[1]);
        Vec3::new(to.x.clamp(-WIDE, WIDE), 0.0, deep * self.side.sign())
    }

    fn walks(&self) -> bool {
        over(TOUCHES - self.age) && !over(self.ends - self.age)
    }

    fn strike(&mut self, input: &Input, cx: &mut Context) {
        let (aside, deep) = (cx.roll() * 2.0 - 1.0, cx.roll() * 2.0 - 1.0);
        let below = self.mark + Vec3::new(aside, 0.0, deep) * ASIDE;
        let from = below.with_y(SKY);
        let at = cx.world.ray(from, below - Vec3::Y * 0.1).unwrap_or(below);
        self.bolt = Some((at, 0.0));
        cx.orders.push(Order::Hit {
            owner: cx.owner,
            at,
            direction: -Vec3::Y,
            energy: BOLT,
        });
        cx.effects.push(Effect::Harm {
            at,
            reach: BOLT_REACH,
            harm: BOLT_HARM,
        });
        for (who, person) in input.both(cx.owner) {
            if person.feet().distance(at) < BOLT_REACH {
                let who = who.into();
                let push = away(at, person) * 2.5 + Vec3::Y * 3.5;
                cx.orders.push(Order::KnockOver { who, push });
            }
        }
        cx.happens(Item::Storm, Moment::Fires, at);
    }

    /// Takes loose things along, and tears a piece out of a wall now and then.
    fn rage(&mut self, input: &Input, cx: &mut Context) {
        let foot = self.foot();
        cx.orders.push(Order::Whirl {
            at: foot,
            radius: RADIUS,
            height: HEIGHT,
            speed: SPEED,
        });
        for (who, person) in input.both(cx.owner) {
            if (person.feet() - foot).with_y(0.0).length() < KNOCKS {
                let who = who.into();
                let push = away(foot, person).cross(-Vec3::Y) * AROUND + Vec3::Y * LIFTS;
                cx.orders.push(Order::KnockOver { who, push });
            }
        }
        let torn = ((self.age - TOUCHES) / TEARS_EVERY) as u32;
        if torn == self.torn {
            return;
        }
        self.torn = torn;
        let turn = cx.roll() * std::f32::consts::TAU;
        let out = Vec3::new(libm::cosf(turn), 0.0, libm::sinf(turn));
        let from = foot.with_y(HEIGHTS[torn as usize % HEIGHTS.len()]);
        // From one end through the middle to the other, so that a wall is hardly ever missed.
        let found = cx.world.ray(from - out * RADIUS, from + out * RADIUS);
        if let Some(at) = found {
            let along = out.cross(-Vec3::Y);
            cx.orders.push(Order::Hit {
                owner: cx.owner,
                at,
                direction: (along + Vec3::Y * 0.5).normalize(),
                energy: TEARS,
            });
        }
    }

    /// Returns false when the sky is clear again.
    fn step(&mut self, input: &Input, cx: &mut Context) -> bool {
        self.age += STEP;
        self.bolt = self.bolt.map(|(at, since)| (at, since + STEP));
        self.bolt = self.bolt.filter(|(_, since)| *since < BOLT_SHOWS);
        if self.now(RUMBLES) {
            cx.happens(Item::Storm, Moment::Warns, self.mark.with_y(SKY));
        }
        if self.age > RAINS && self.age < self.ends {
            let wets = |t: f32| ((t - RAINS) / SOAKS_EVERY) as u32;
            if self.now(RAINS + STEP) || wets(self.age) != wets(self.age - STEP) {
                for height in [1.2, 4.0] {
                    cx.orders.push(Order::Soak {
                        at: self.mark.with_y(height),
                        radius: SOAKS,
                        seconds: SOFT_FOR,
                    });
                }
                // Animals don't like it either.
                cx.effects.push(Effect::Splash {
                    at: self.mark,
                    reach: SOAKS,
                });
            }
        }
        if BOLTS.into_iter().any(|bolt| self.now(bolt)) {
            self.strike(input, cx);
        }
        if self.now(TOUCHES) {
            cx.happens(Item::Storm, Moment::Works, self.foot());
        }
        if self.walks() {
            self.rage(input, cx);
            if self.weary >= WITHSTANDS {
                self.ends = self.age;
                cx.happens(Item::Storm, Moment::Stopped, self.foot());
            }
        } else if self.now(TOUCHES + WALKS) && self.weary < WITHSTANDS {
            cx.happens(Item::Storm, Moment::Ends, self.foot());
        }
        self.age < self.ends + CLEARS
    }

    fn storm(&self) -> Storm {
        let grows = |from: f32, seconds: f32| ((self.age - from) / seconds).clamp(0.0, 1.0);
        let left = 1.0 - grows(self.ends, CLEARS);
        // The funnel comes down from the cloud, and goes up again faster.
        let funnel = grows(TOUCHES - 2.0, 2.0) * (1.0 - grows(self.ends, 1.2));
        Storm {
            at: self.mark.with_x(0.0),
            cloud: grows(0.0, RAINS).min(left),
            rain: grows(RAINS, 1.5).min(1.0 - grows(self.ends, 2.5)),
            bolt: self.bolt,
            tornado: (funnel > 0.0).then(|| (self.foot(), funnel)),
        }
    }
}

/// The way along the lawn from a place to a person.
fn away(from: Vec3, person: &Person) -> Vec3 {
    (person.feet() - from).with_y(0.0).normalize_or(Vec3::X)
}

/// The phone number of the weather service. One storm at a time comes for each caller.
#[derive(Debug, Default)]
pub(crate) struct WeatherService {
    visit: Option<Visit>,
}

impl WeatherService {
    fn call(&mut self, caller: &Person, cx: &mut Context) {
        if self.visit.is_some() {
            return cx.refuse(Refusal::LineBusy);
        }
        let Some(mark) = cx.mark(caller) else {
            return cx.refuse(Refusal::NothingToMark);
        };
        if !cx.pay(Item::Storm, caller) {
            return;
        }
        let side = cx.owner.other();
        let deep = (mark.z * side.sign()).clamp(DEEP[0], DEEP[1]);
        let way = if cx.roll() < 0.5 { 1.0 } else { -1.0 };
        self.visit = Some(Visit {
            id: cx.new_id(),
            side,
            mark: Vec3::new(mark.x.clamp(-BESIDE, BESIDE), 0.0, deep * side.sign()),
            way,
            age: 0.0,
            bolt: None,
            pushed: Vec3::ZERO,
            weary: 0.0,
            ends: TOUCHES + WALKS,
            torn: 0,
        });
        cx.happens(Item::Storm, Moment::Called, caller.eye);
    }
}

impl Gadget for WeatherService {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        if self.visit.as_mut().is_some_and(|v| !v.step(input, cx)) {
            self.visit = None;
        }
        if input.pressed {
            self.call(input.person, cx);
        }
    }

    fn blown(&mut self, in_wind: &dyn Fn(Vec3) -> bool, look: Vec3) {
        let Some(visit) = self.visit.as_mut().filter(|visit| visit.walks()) else {
            return;
        };
        let foot = visit.foot();
        if [0.6, 1.6, 2.6].iter().any(|y| in_wind(foot.with_y(*y))) {
            visit.pushed += look.with_y(0.0).normalize_or_zero() * PUSHED * STEP;
            visit.weary += STEP;
        }
    }

    fn readiness(&self) -> Readiness {
        match &self.visit {
            None => Readiness::Ready,
            Some(visit) if visit.age < TOUCHES => Readiness::OnItsWay(TOUCHES - visit.age),
            Some(visit) => {
                let all = visit.ends + CLEARS - TOUCHES;
                Readiness::Waiting(((visit.ends + CLEARS - visit.age) / all).clamp(0.0, 1.0))
            }
        }
    }

    /// The place where the tornado comes down, and then the tornado itself.
    fn threats(&self, out: &mut Vec<Threat>) {
        let coming = |visit: &&Visit| TOUCHES - visit.age <= HEARD && visit.age < visit.ends;
        out.extend(self.visit.iter().filter(coming).map(|visit| Threat {
            id: visit.id,
            item: Item::Storm,
            at: visit.foot(),
            radius: KNOCKS,
            left: (TOUCHES - visit.age).max(0.0),
        }));
    }

    fn storm(&self) -> Option<Storm> {
        self.visit.as_ref().map(Visit::storm)
    }
}
