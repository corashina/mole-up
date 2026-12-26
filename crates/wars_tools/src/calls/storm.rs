//! Bad weather to order: a dark cloud comes over the other house, and then one of four things
//! happens there. The sky itself stays as it is.
//!
//! - **Tornado:** it walks through the house from one side to the other and tears out walls.
//! - **Thundercloud:** rain makes the walls soft, and lightning strikes. It likes metal, so every
//!   second bolt goes into a machine nearby.
//! - **Hail cloud:** balls of ice fall on a wide area. They are missiles like any other, so a leaf
//!   blower or a shield stops them too.
//! - **Cyclone:** a ring of wind pulls at the house from all sides. Its middle is calm. People in
//!   the open fall over with each gust, and those with a roof over them do not.
//!
//! The attacked side can blow each of them away with a leaf blower: a cloud from below, a tornado
//! and a cyclone from beside. One cloud at a time fits over a house.
//!
//! What they report as [`Moment`]: `Called`, `Warns` when the cloud rumbles, `Fires` for each bolt
//! and each gust, `Works` when wind or ice arrive, `Stopped` when somebody has blown it away, and
//! `Ends` when it goes.

use glam::Vec3;
use wars_core::{Owner, StormKind};

use crate::{
    Context, Effect, Gadget, Input, Item, Load, Moment, Order, Person, Readiness, Refusal, STEP,
    Threat, over,
};

/// Seconds from the call until the cloud rumbles.
const RUMBLES: f32 = 3.0;
/// The cloud goes away for so many seconds.
const CLEARS: f32 = 5.0;
/// The attacked side is warned this long before it begins, in seconds.
const HEARD: f32 = 8.0;
/// Clouds hang at this height, in metres. Bolts and ice come from there.
const SKY: f32 = 15.0;

/// When and where one kind does its work. Times are in seconds, places in metres.
#[derive(Clone, Copy, Debug)]
struct Plan {
    /// From the call until the cloud is whole, and until it begins.
    gathers: f32,
    begins: f32,
    lasts: f32,
    /// Everything within this distance of the middle is in danger.
    radius: f32,
    /// How near to the fence and how far from it its middle can be.
    deep: [f32; 2],
    /// A leaf blower needs so many seconds.
    withstands: f32,
}

const fn plan(kind: StormKind) -> Plan {
    match kind {
        StormKind::Tornado => Plan {
            gathers: 7.0,
            begins: 13.0,
            lasts: 12.0,
            radius: KNOCKS,
            deep: [4.0, 19.0],
            withstands: 2.0,
        },
        StormKind::Thunder => Plan {
            gathers: 6.0,
            begins: 9.0,
            lasts: 11.5,
            radius: ASIDE + BOLT_REACH,
            deep: [5.0, 19.0],
            withstands: 2.5,
        },
        StormKind::Hail => Plan {
            gathers: 6.0,
            begins: 9.0,
            lasts: 12.0,
            radius: WIDELY,
            deep: [5.5, 19.0],
            withstands: 2.5,
        },
        StormKind::Cyclone => Plan {
            gathers: 8.0,
            begins: 14.0,
            lasts: 14.0,
            radius: StormKind::RING[1],
            deep: [9.0, 17.0],
            withstands: 3.5,
        },
    }
}

/// It never goes farther from the middle of the plot along x, in metres.
const WIDE: f32 = 10.0;

// ---- Thundercloud

/// Seconds from one bolt to the next. The first one comes when it begins.
const BOLT_EVERY: f32 = 2.0;
/// Bolts strike within this distance of the marked place, and look for metal within the other one,
/// in metres.
const ASIDE: f32 = 2.6;
const METAL: f32 = 6.0;
/// What a bolt does to a house in joules, and to machines and people within some metres.
const BOLT: f32 = 6000.0;
const BOLT_REACH: f32 = 1.6;
const BOLT_HARM: u32 = 2;
/// A bolt can be seen for this long, in seconds.
const BOLT_SHOWS: f32 = 0.3;
/// Rain softens the walls within this distance of the marked place, in metres. They stay soft for
/// so many seconds, and it wets them once in a while.
const SOAKS: f32 = 3.0;
const SOFT_FOR: f32 = 6.0;
const SOAKS_EVERY: f32 = 1.0;

// ---- Hail cloud

/// Ice falls within this distance of the marked place, in metres, this often, in seconds, and this
/// fast, in metres per second.
const WIDELY: f32 = 3.6;
const HAILS_EVERY: f32 = 0.2;
const FALLS: f32 = 26.0;
/// It ends early enough for the last ones to land.
const LAST_ONES: f32 = 1.0;

// ---- Tornado

/// It walks past the house from one side to the other, this far from the middle at both ends, in
/// metres.
const BESIDE: f32 = 6.6;
/// It sways by so many metres to the front and back, and so many times on its way.
const SWAYS: f32 = 1.1;
const TURNS: f32 = 1.5;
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
const TEARS_EVERY: f32 = 0.6;
const TEARS: f32 = 24_000.0;
/// Wind feels for walls at these heights, one after the other, in metres.
const HEIGHTS: [f32; 5] = [2.2, 4.6, 1.2, 5.8, 3.4];
/// It leaves alone what is lower than this, in metres.
const LOWEST: f32 = 0.8;
/// A leaf blower pushes it at this speed in metres per second.
const PUSHED: f32 = 2.6;

// ---- Cyclone

/// The same as for the tornado.
const WHIRLS: f32 = 6.5;
const PULLS_EVERY: f32 = 0.5;
const PULLS: f32 = 8500.0;
/// People in the open fall over with each gust. In between is time to get up and find a place.
const GUSTS_EVERY: f32 = 6.0;
/// The eye drifts so many metres to both sides.
const DRIFTS: f32 = 1.0;
/// Whoever has something above them within so many metres is under a roof.
const ROOF: f32 = 9.0;

/// What one sees and hears of ordered weather.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storm {
    pub kind: StormKind,
    /// The lawn below the middle of the cloud.
    pub at: Vec3,
    /// How far the cloud has gathered, from 0 to 1.
    pub cloud: f32,
    /// How hard it rains or hails below it, from 0 to 1.
    pub falls: f32,
    /// Where the last bolt struck, and the seconds since then.
    pub bolt: Option<(Vec3, f32)>,
    /// The foot of a tornado or the eye of a cyclone, and how much of it there is, from 0 to 1.
    pub wind: Option<(Vec3, f32)>,
}

/// One storm, from the call to the clear sky.
#[derive(Clone, Copy, Debug)]
struct Visit {
    id: u32,
    kind: StormKind,
    item: Item,
    side: Owner,
    /// The marked place on the lawn, and the way that a tornado walks along x: 1 or -1.
    mark: Vec3,
    way: f32,
    age: f32,
    bolt: Option<(Vec3, f32)>,
    /// How far leaf blowers have pushed the tornado, and for how many seconds they have blown.
    pushed: Vec3,
    weary: f32,
    /// When it is over. Earlier if somebody blows it away.
    ends: f32,
}

impl Visit {
    fn plan(&self) -> Plan {
        plan(self.kind)
    }

    /// Whether this moment, in seconds since the call, comes in this step.
    fn now(&self, moment: f32) -> bool {
        !over(moment - self.age + STEP) && over(moment - self.age)
    }

    /// The number of the beat that comes in this step, if there is one. The first one, 0, comes when
    /// it begins.
    fn beat(&self, every: f32) -> Option<u32> {
        let since = self.age - self.plan().begins;
        let n = (since / every).round().max(0.0);
        self.now(self.plan().begins + n * every).then_some(n as u32)
    }

    /// Where its middle is, or will be when it begins.
    fn middle(&self) -> Vec3 {
        let plan = self.plan();
        let share = ((self.age - plan.begins) / plan.lasts).clamp(0.0, 1.0);
        let swing = |times: f32| libm::sinf((share * 2.0 - 1.0) * std::f32::consts::PI * times);
        let to = match self.kind {
            StormKind::Tornado => {
                let x = self.way * BESIDE * (2.0 * share - 1.0);
                Vec3::new(x, 0.0, self.mark.z + swing(TURNS) * SWAYS) + self.pushed
            }
            StormKind::Cyclone => self.mark + Vec3::X * self.way * swing(1.0) * DRIFTS,
            StormKind::Thunder | StormKind::Hail => self.mark,
        };
        let deep = (to.z * self.side.sign()).clamp(plan.deep[0], plan.deep[1]);
        Vec3::new(to.x.clamp(-WIDE, WIDE), 0.0, deep * self.side.sign())
    }

    fn works(&self) -> bool {
        over(self.plan().begins - self.age) && !over(self.ends - self.age)
    }

    fn strike(&mut self, n: u32, input: &Input, cx: &mut Context) {
        let metal = |at: Vec3| at.with_y(0.0).distance(self.mark) < METAL;
        let machines = cx.bodies.iter().filter(|body| {
            let there = body.owner == self.side && !body.broken() && !body.away;
            there && body.item.is_metal() && metal(body.at)
        });
        // The nearest one first, until it is broken.
        let far = |at: Vec3| at.distance_squared(self.mark);
        let machine = machines.min_by(|a, b| far(a.at).total_cmp(&far(b.at)));
        let at = match machine.filter(|_| n % 2 == 1) {
            Some(body) => body.middle(),
            None => {
                let (aside, deep) = (cx.roll() * 2.0 - 1.0, cx.roll() * 2.0 - 1.0);
                let below = self.mark + Vec3::new(aside, 0.0, deep) * ASIDE;
                let from = below.with_y(SKY);
                cx.world.ray(from, below - Vec3::Y * 0.1).unwrap_or(below)
            }
        };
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
        cx.happens(self.item, Moment::Fires, at);
    }

    fn rain(&self, cx: &mut Context) {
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

    fn hail(&self, cx: &mut Context) {
        let turn = cx.roll() * std::f32::consts::TAU;
        let far = libm::sqrtf(cx.roll()) * WIDELY;
        let (z, x) = (libm::sinf(turn) * far, libm::cosf(turn) * far);
        let (right, front) = (cx.roll() * 2.0 - 1.0, cx.roll() * 2.0 - 1.0);
        cx.orders.push(Order::Launch {
            load: Load::Hailstone,
            owner: cx.owner,
            at: self.mark + Vec3::new(x, SKY - 1.0, z),
            velocity: Vec3::new(right, -FALLS, front),
        });
    }

    /// Takes loose things along, and throws people over who stand in it.
    fn rage(&self, input: &Input, cx: &mut Context) {
        let foot = self.middle();
        cx.orders.push(Order::Whirl {
            at: foot,
            radius: RADIUS,
            height: HEIGHT,
            speed: SPEED,
        });
        for (who, person) in input.both(cx.owner) {
            if (person.feet() - foot).with_y(0.0).length() < KNOCKS {
                throw(who, person, foot, cx);
            }
        }
        if let Some(n) = self.beat(TEARS_EVERY) {
            let out = around(cx.roll());
            let from = foot.with_y(HEIGHTS[n as usize % HEIGHTS.len()]);
            // From one end through the middle to the other, so that a wall is hardly ever missed.
            tear(from - out * RADIUS, from + out * RADIUS, TEARS, cx);
        }
    }

    /// The same all around a calm middle.
    fn circle(&self, input: &Input, cx: &mut Context) {
        let eye = self.middle();
        let [calm, wide] = StormKind::RING;
        cx.orders.push(Order::Whirl {
            at: eye,
            radius: wide,
            height: HEIGHT,
            speed: WHIRLS,
        });
        if let Some(n) = self.beat(PULLS_EVERY) {
            let out = around(cx.roll());
            let from = eye.with_y(HEIGHTS[n as usize % HEIGHTS.len()]);
            tear(from + out * wide, from + out * calm, PULLS, cx);
        }
        if self.beat(GUSTS_EVERY).is_some_and(|n| n > 0) {
            cx.happens(self.item, Moment::Fires, eye);
            for (who, person) in input.both(cx.owner) {
                let far = (person.feet() - eye).with_y(0.0).length();
                let roof = cx.world.ray(person.eye, person.eye + Vec3::Y * ROOF);
                if (calm..wide).contains(&far) && roof.is_none() {
                    throw(who, person, eye, cx);
                }
            }
        }
    }

    /// Returns false when the cloud has gone.
    fn step(&mut self, input: &Input, cx: &mut Context) -> bool {
        let plan = self.plan();
        self.age += STEP;
        self.bolt = self.bolt.map(|(at, since)| (at, since + STEP));
        self.bolt = self.bolt.filter(|(_, since)| *since < BOLT_SHOWS);
        if self.now(RUMBLES) {
            cx.happens(self.item, Moment::Warns, self.mark.with_y(SKY));
        }
        if self.age < self.ends && self.weary >= plan.withstands {
            self.ends = self.age;
            cx.happens(self.item, Moment::Stopped, self.middle());
        }
        if self.now(plan.begins) && self.age < self.ends && self.kind != StormKind::Thunder {
            cx.happens(self.item, Moment::Works, self.middle());
        }
        if self.works() {
            match self.kind {
                StormKind::Tornado => self.rage(input, cx),
                StormKind::Cyclone => self.circle(input, cx),
                StormKind::Hail => {
                    let left = self.ends - self.age;
                    if left > LAST_ONES && self.beat(HAILS_EVERY).is_some() {
                        self.hail(cx);
                    }
                }
                StormKind::Thunder => {
                    if let Some(n) = self.beat(BOLT_EVERY) {
                        self.strike(n, input, cx);
                    }
                }
            }
        }
        if self.kind == StormKind::Thunder && self.age < self.ends {
            let wets = |t: f32| ((t - plan.gathers) / SOAKS_EVERY).floor();
            if self.age > plan.gathers && wets(self.age) != wets(self.age - STEP) {
                self.rain(cx);
            }
        }
        if self.now(plan.begins + plan.lasts) && self.weary < plan.withstands {
            cx.happens(self.item, Moment::Ends, self.middle());
        }
        self.age < self.ends + CLEARS
    }

    /// Whether the wind of a leaf blower gets hold of it.
    fn feels(&self, in_wind: &dyn Fn(Vec3) -> bool) -> bool {
        let at = self.middle();
        let any = |far: f32, turns: u32, heights: &[f32]| {
            (0..turns).any(|i| {
                let foot = at + around(i as f32 / turns as f32) * far;
                heights.iter().any(|y| in_wind(foot.with_y(*y)))
            })
        };
        let begun = self.age >= self.plan().begins;
        match self.kind {
            StormKind::Tornado => begun && any(0.0, 1, &[0.6, 1.6, 2.6]),
            StormKind::Cyclone => begun && any(4.4, 12, &[0.8, 1.8]),
            // What hangs up there reaches down far enough for somebody who stands beside the house.
            StormKind::Thunder | StormKind::Hail => {
                self.age >= self.plan().gathers
                    && (any(0.0, 1, &[5.0, 6.5, 8.0]) || any(3.0, 8, &[5.0, 6.5, 8.0]))
            }
        }
    }

    fn storm(&self) -> Storm {
        let plan = self.plan();
        let grows = |from: f32, seconds: f32| ((self.age - from) / seconds).clamp(0.0, 1.0);
        let left = 1.0 - grows(self.ends, CLEARS);
        // The wind comes down from the cloud, and goes up again faster.
        let wind = grows(plan.begins - 2.0, 2.0) * (1.0 - grows(self.ends, 1.2));
        let windy = matches!(self.kind, StormKind::Tornado | StormKind::Cyclone);
        let falls = match self.kind {
            StormKind::Thunder => grows(plan.gathers, 1.5),
            StormKind::Hail => grows(plan.begins - 0.5, 1.0),
            StormKind::Tornado | StormKind::Cyclone => 0.0,
        };
        Storm {
            kind: self.kind,
            at: match self.kind {
                // It walks away from under its cloud.
                StormKind::Tornado => self.mark.with_x(0.0),
                _ => self.middle(),
            },
            cloud: grows(0.0, plan.gathers).min(left),
            falls: falls.min(1.0 - grows(self.ends, 1.5)),
            bolt: self.bolt,
            wind: (windy && wind > 0.0).then(|| (self.middle(), wind)),
        }
    }
}

/// A way along the lawn. `share` of a turn goes from 0 to 1.
fn around(share: f32) -> Vec3 {
    let turn = share * std::f32::consts::TAU;
    Vec3::new(libm::cosf(turn), 0.0, libm::sinf(turn))
}

/// Wind goes from one place to another, finds the first wall there, and tears at it sideways. In a
/// room without a wall on the way it takes the roof or the floor above.
fn tear(from: Vec3, to: Vec3, energy: f32, cx: &mut Context) {
    let above = (from + to) / 2.0;
    let roof = |cx: &Context| cx.world.ray(above.with_y(SKY), above.with_y(LOWEST));
    let Some(at) = cx.world.ray(from, to).or_else(|| roof(cx)) else {
        return;
    };
    let along = (to - from).normalize_or(Vec3::X).cross(-Vec3::Y);
    cx.orders.push(Order::Hit {
        owner: cx.owner,
        at,
        direction: (along + Vec3::Y * 0.5).normalize(),
        energy,
    });
}

/// Wind throws a person around its middle.
fn throw(who: Owner, person: &Person, middle: Vec3, cx: &mut Context) {
    let push = away(middle, person).cross(-Vec3::Y) * AROUND + Vec3::Y * LIFTS;
    cx.orders.push(Order::KnockOver {
        who: who.into(),
        push,
    });
}

/// The way along the lawn from a place to a person.
fn away(from: Vec3, person: &Person) -> Vec3 {
    (person.feet() - from).with_y(0.0).normalize_or(Vec3::X)
}

/// The phone number of the weather service for one kind of storm. One at a time comes for each
/// caller.
#[derive(Debug)]
pub(crate) struct WeatherService {
    kind: StormKind,
    item: Item,
    visit: Option<Visit>,
}

impl WeatherService {
    pub fn new(kind: StormKind, item: Item) -> Self {
        Self {
            kind,
            item,
            visit: None,
        }
    }

    fn call(&mut self, caller: &Person, cx: &mut Context) {
        if self.visit.is_some() || cx.clouded {
            return cx.refuse(Refusal::LineBusy);
        }
        let Some(mark) = cx.mark(caller) else {
            return cx.refuse(Refusal::NothingToMark);
        };
        if !cx.pay(self.item, caller) {
            return;
        }
        let (side, plan) = (cx.owner.other(), plan(self.kind));
        let deep = (mark.z * side.sign()).clamp(plan.deep[0], plan.deep[1]);
        self.visit = Some(Visit {
            id: cx.new_id(),
            kind: self.kind,
            item: self.item,
            side,
            mark: Vec3::new(mark.x.clamp(-BESIDE, BESIDE), 0.0, deep * side.sign()),
            way: if cx.roll() < 0.5 { 1.0 } else { -1.0 },
            age: 0.0,
            bolt: None,
            pushed: Vec3::ZERO,
            weary: 0.0,
            ends: plan.begins + plan.lasts,
        });
        cx.happens(self.item, Moment::Called, caller.eye);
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
        let there = |visit: &&mut Visit| visit.age < visit.ends && visit.feels(in_wind);
        if let Some(visit) = self.visit.as_mut().filter(there) {
            if visit.kind == StormKind::Tornado {
                visit.pushed += look.with_y(0.0).normalize_or_zero() * PUSHED * STEP;
            }
            visit.weary += STEP;
        }
    }

    fn readiness(&self) -> Readiness {
        let Some(visit) = &self.visit else {
            return Readiness::Ready;
        };
        let begins = visit.plan().begins;
        if visit.age < begins && visit.age < visit.ends {
            return Readiness::OnItsWay(begins - visit.age);
        }
        let gone = visit.ends + CLEARS;
        Readiness::Waiting(((gone - visit.age) / (visit.plan().lasts + CLEARS)).clamp(0.0, 1.0))
    }

    /// The place where it begins, and then where it is.
    fn threats(&self, out: &mut Vec<Threat>) {
        let left = |visit: &Visit| visit.plan().begins - visit.age;
        let coming = |visit: &&Visit| left(visit) <= HEARD && visit.age < visit.ends;
        out.extend(self.visit.iter().filter(coming).map(|visit| Threat {
            id: visit.id,
            item: visit.item,
            at: visit.middle(),
            radius: visit.plan().radius,
            left: left(visit).max(0.0),
        }));
    }

    fn storm(&self) -> Option<Storm> {
        self.visit.as_ref().map(Visit::storm)
    }
}
