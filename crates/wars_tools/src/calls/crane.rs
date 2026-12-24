use glam::Vec3;
use wars_core::{BurstKind, GRAVITY, Owner};

use super::{
    Visit,
    vehicle::{Lane, Stage, Vehicle},
};
use crate::{
    Context, Input, Item, Model, Moment, Order, Part, Person, STEP, Solid, Threat, aim::first_touch,
};

/// Seconds from the call until it stops, and from then until the ball swings.
const COMES: f32 = 7.0;
const UNFOLDS: f32 = 3.0;
/// The attacked side is warned this long before the first hit, in seconds.
const HEARD: f32 = 7.0;
/// More of them with the improvement from the shop.
const SWINGS: u32 = 3;
/// The end of the arm is this high, in metres.
const HIGH: f32 = 13.0;
/// Heights that the ball can hit, in metres.
const HEIGHTS: [f32; 2] = [0.9, 8.0];
const RADIUS: f32 = 0.6;
/// Kilograms.
const MASS: f32 = 200.0;
/// The ball starts this far back, in radians, and the crane pulls it back there in so many seconds.
const BACK: f32 = 0.95;
const PULLS: f32 = 2.2;
/// Speed that it keeps after a wall, backwards.
const BOUNCES: f32 = 0.2;
/// The arm turns here on the crane, this far above the lawn, in metres.
const JOINT: f32 = 2.4;
/// The arm and the ball rise this much before they go aside, and sink again over the target, in
/// metres. So they pass above the cab and above a truck that stands ahead.
const OVER_CAB: f32 = 4.0;
/// The ball stops at this angle when it met nothing, in radians.
const THROUGH: f32 = 0.5;
/// It also stops this far from the middle of the plot along x, before it hits its own cab, in metres.
const GARDEN: f32 = 11.0;

/// Swings a heavy ball at the same place three times.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crane {
    owner: Owner,
    vehicle: Vehicle,
    /// The marked place, which the ball reaches with its full speed.
    at: Vec3,
    /// Level direction in which it swings.
    heading: Vec3,
    id: u32,
    /// Angle of the cable in radians: 0 hangs down, and more is farther along `heading`.
    angle: f32,
    /// Radians per second.
    spin: f32,
    pulls: Option<Pull>,
    /// Swings that are still to come.
    swings: u32,
}

/// The crane pulls the ball back.
#[derive(Clone, Copy, Debug)]
struct Pull {
    from: f32,
    since: f32,
}

impl Crane {
    fn cable(&self) -> f32 {
        HIGH - self.at.y
    }

    /// The end of the arm, once it is unfolded. The ball hangs from it.
    fn tip(&self) -> Vec3 {
        self.at.with_y(HIGH)
    }

    /// How far the arm is out, from 0 to 1.
    fn unfolded(&self) -> f32 {
        match self.vehicle.stage {
            Stage::Coming { .. } => 0.0,
            Stage::Working { since } => (since / UNFOLDS).min(1.0),
            Stage::Leaving { since, .. } => (1.0 - since).max(0.0),
        }
    }

    fn ball_at(&self, angle: f32) -> Vec3 {
        let (sin, cos) = libm::sincosf(angle);
        self.tip() + (self.heading * sin - Vec3::Y * cos) * self.cable()
    }

    fn swing(&mut self, input: &Input, cx: &mut Context) {
        let from = self.ball_at(self.angle);
        if self.spin == 0.0 {
            cx.happens(Item::Crane, Moment::Fires, from);
        }
        self.spin -= GRAVITY / self.cable() * libm::sinf(self.angle) * STEP;
        self.angle += self.spin * STEP;
        let way = self.ball_at(self.angle) - from;
        let direction = way.normalize_or(self.heading);
        for (who, person) in input.both(cx.owner) {
            let nearest = from.clamp(person.feet(), person.eye);
            if nearest.distance(from) < RADIUS + 0.4 && self.spin > 0.2 {
                let who = who.into();
                let push = self.heading * 5.0 + Vec3::Y * 4.0;
                cx.orders.push(Order::KnockOver { who, push });
            }
        }
        // The front of the ball touches the wall first.
        let front = from + direction * RADIUS;
        let touch = first_touch(cx.world, front, way, RADIUS * 0.7);
        if let Some(share) = touch.filter(|_| self.spin > 0.0) {
            let speed = self.spin * self.cable();
            let at = front + way * share;
            cx.orders.push(Order::Hit {
                owner: self.owner,
                at,
                direction,
                energy: MASS * speed * speed / 2.0,
            });
            cx.orders.push(Order::Burst {
                kind: BurstKind::Thud,
                owner: self.owner,
                at,
            });
            cx.happens(Item::Crane, Moment::Works, at);
            self.spin *= -BOUNCES;
        }
        let outside = self.ball_at(self.angle).x.abs() > GARDEN && self.spin > 0.0;
        if self.spin < 0.0 || self.angle > THROUGH || outside {
            self.swings -= 1;
            self.spin = 0.0;
            self.pulls = (self.swings > 0).then_some(Pull {
                from: self.angle,
                since: 0.0,
            });
        }
    }
}

impl Visit for Crane {
    const ITEM: Item = Item::Crane;

    fn new(caller: &Person, mark: Vec3, cx: &mut Context) -> Self {
        let at = mark.with_y(mark.y.clamp(HEIGHTS[0], HEIGHTS[1]));
        let lane = Lane::new(cx.owner, mark, cx.traffic);
        Self {
            owner: cx.owner,
            vehicle: lane.send(lane.stand(mark.z), COMES),
            at,
            heading: (mark - caller.eye).with_y(0.0).normalize_or(Vec3::NEG_Z),
            id: cx.new_id(),
            angle: 0.0,
            spin: 0.0,
            pulls: None,
            swings: SWINGS + cx.tuning.amount,
        }
    }

    fn step(&mut self, input: &Input, cx: &mut Context) -> bool {
        let before = self.begins_in();
        self.vehicle.drive();
        if before > HEARD && self.begins_in() <= HEARD {
            cx.happens(Item::Crane, Moment::Warns, self.vehicle.middle());
        }
        let Stage::Working { since } = self.vehicle.stage else {
            return !self.vehicle.gone();
        };
        if since < UNFOLDS {
            // The ball goes back while the arm comes out.
            self.angle = -BACK * smooth(since / UNFOLDS);
        } else if let Some(pull) = &mut self.pulls {
            pull.since += STEP;
            let share = pull.since / PULLS;
            self.angle = pull.from + (-BACK - pull.from) * smooth(share);
            if share >= 1.0 {
                self.pulls = None;
            }
        } else if self.swings > 0 {
            self.swing(input, cx);
        } else {
            self.vehicle.leave(cx.traffic);
            cx.happens(Item::Crane, Moment::Ends, self.vehicle.middle());
        }
        !self.vehicle.gone()
    }

    /// Until the first hit, about.
    fn begins_in(&self) -> f32 {
        // A quarter of a full swing, a little longer because it is a wide one.
        let falls = 1.06 * std::f32::consts::FRAC_PI_2 * libm::sqrtf(self.cable() / GRAVITY);
        let first = UNFOLDS + falls;
        match self.vehicle.stage {
            Stage::Coming { left } => left + first,
            Stage::Working { since } => first - since,
            Stage::Leaving { .. } => f32::NEG_INFINITY,
        }
    }

    fn threat(&self) -> Option<Threat> {
        let left = self.begins_in();
        (left > 0.0 && left <= HEARD).then_some(Threat {
            id: self.id,
            item: Item::Crane,
            at: self.at,
            radius: 2.0,
            left,
        })
    }

    fn show(&self, out: &mut Vec<Part>) {
        if !self.vehicle.in_sight() {
            return;
        }
        let base = self.vehicle.position();
        out.push(Part::new(Model::Crane, base, self.vehicle.yaw()));
        let joint = base + Vec3::Y * JOINT;
        // Folded up, the arm lies over the cab.
        let front = Vec3::Z * if self.vehicle.yaw() == 0.0 { -1.0 } else { 1.0 };
        let folded = joint + front * 4.5 + Vec3::Y * 1.2;
        let unfolded = self.unfolded();
        let aside = smooth((unfolded - 0.25) / 0.75);
        let rise = smooth(unfolded * 3.0) - smooth(unfolded * 2.5 - 1.5);
        let over_cab = Vec3::Y * OVER_CAB * rise;
        let end = folded.lerp(self.tip(), aside) + over_cab;
        out.push(Part::between(Model::CraneArm, joint, end));
        // The ball hangs close to the arm until that is out.
        let ball = (folded - Vec3::Y * 1.6).lerp(self.ball_at(self.angle), aside) + over_cab;
        out.push(Part::between(Model::Cable, ball, end));
        out.push(Part::new(Model::WreckingBall, ball, 0.0));
    }

    fn vehicle(&self) -> Option<&Vehicle> {
        Some(&self.vehicle)
    }

    fn vehicle_mut(&mut self) -> Option<&mut Vehicle> {
        Some(&mut self.vehicle)
    }

    fn solid(&self) -> Option<Solid> {
        self.vehicle.solid(Self::ITEM, self.owner)
    }
}

/// From 0 to 1, slow at both ends.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
