use glam::Vec3;
use mole_core::{GRAVITY, Owner};

use super::{Call, CallEvent, Moment, STREET, Stage, Turn, Vehicle};
use crate::{Order, STEP, Threat, ThreatKind, aim::first_touch, tools::World};

/// Seconds from the call until it stops, and from then until the ball swings.
const COMES: f32 = 7.0;
const UNFOLDS: f32 = 3.0;
/// The attacked side is warned this long before the first hit, in seconds.
const HEARD: f32 = 7.0;
const SWINGS: u32 = 3;
/// The end of the arm is this high, in metres.
const HIGH: f32 = 13.0;
/// Heights that the ball can hit, in metres.
const HEIGHTS: [f32; 2] = [0.9, 8.0];
const RADIUS: f32 = 0.6;
/// Kilograms.
const MASS: f32 = 400.0;
/// The ball starts this far back, in radians, and the crane pulls it back there in so many seconds.
const BACK: f32 = 0.95;
const PULLS: f32 = 2.2;
/// Speed that it keeps after a wall, backwards.
const BOUNCES: f32 = 0.2;
/// The ball stops at this angle when it met nothing, in radians.
const THROUGH: f32 = 0.5;

/// Swings a heavy ball at the same place three times.
#[derive(Clone, Copy, Debug)]
pub struct Crane {
    pub owner: Owner,
    pub vehicle: Vehicle,
    /// The marked place, which the ball reaches with its full speed.
    pub at: Vec3,
    /// Level direction in which it swings.
    pub heading: Vec3,
    id: u32,
    /// Angle of the cable in radians: 0 hangs down, and more is farther along `heading`.
    angle: f32,
    /// Radians per second.
    spin: f32,
    pulls: Option<Pull>,
    swings: u32,
}

/// The crane pulls the ball back.
#[derive(Clone, Copy, Debug)]
struct Pull {
    from: f32,
    since: f32,
}

impl Crane {
    pub(super) fn new(owner: Owner, id: u32, eye: Vec3, mark: Vec3) -> Self {
        let at = mark.with_y(mark.y.clamp(HEIGHTS[0], HEIGHTS[1]));
        let side = if mark.x < 0.0 { -1.0 } else { 1.0 };
        let stand = Vec3::new(side * STREET, 0.0, mark.z);
        Self {
            owner,
            vehicle: Vehicle::new(stand, -owner.sign(), COMES),
            at,
            heading: (mark - eye).with_y(0.0).normalize_or(Vec3::NEG_Z),
            id,
            angle: 0.0,
            spin: 0.0,
            pulls: None,
            swings: 0,
        }
    }

    fn cable(&self) -> f32 {
        HIGH - self.at.y
    }

    /// The end of the arm, once it is unfolded. The ball hangs from it.
    #[must_use]
    pub fn tip(&self) -> Vec3 {
        self.at.with_y(HIGH)
    }

    /// How far the arm is out, from 0 to 1.
    #[must_use]
    pub fn unfolded(&self) -> f32 {
        match self.vehicle.stage {
            Stage::Coming { .. } => 0.0,
            Stage::Working { since } => (since / UNFOLDS).min(1.0),
            Stage::Leaving { since } => (1.0 - since).max(0.0),
        }
    }

    /// The middle of the ball, while the arm is out.
    #[must_use]
    pub fn ball(&self) -> Option<Vec3> {
        (self.unfolded() > 0.0).then(|| self.ball_at(self.angle))
    }

    fn ball_at(&self, angle: f32) -> Vec3 {
        let (sin, cos) = libm::sincosf(angle);
        self.tip() + (self.heading * sin - Vec3::Y * cos) * self.cable()
    }

    /// Seconds until the first hit, about, and below 0 after that.
    #[must_use]
    pub fn strikes_in(&self) -> f32 {
        // A quarter of a full swing, a little longer because it is a wide one.
        let falls = 1.06 * std::f32::consts::FRAC_PI_2 * libm::sqrtf(self.cable() / GRAVITY);
        let first = UNFOLDS + falls;
        match self.vehicle.stage {
            Stage::Coming { left } => left + first,
            Stage::Working { since } => first - since,
            Stage::Leaving { .. } => f32::NEG_INFINITY,
        }
    }

    pub(super) fn threat(&self) -> Option<Threat> {
        let left = self.strikes_in();
        (left > 0.0 && left <= HEARD).then_some(Threat {
            id: self.id,
            kind: ThreatKind::Crane,
            at: self.at,
            radius: 2.0,
            left,
        })
    }

    /// Returns false when it is out of sight.
    pub(super) fn step(&mut self, turn: &mut Turn<'_, impl World>) -> bool {
        let before = self.strikes_in();
        let stopped = self.vehicle.drive();
        if before > HEARD && self.strikes_in() <= HEARD {
            self.report(turn, Moment::Heard, self.vehicle.position());
        }
        if stopped {
            self.report(turn, Moment::Arrived, self.vehicle.position());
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
        } else if self.swings < SWINGS {
            self.swing(turn);
        } else {
            self.vehicle.leave();
            self.report(turn, Moment::Done, self.vehicle.position());
        }
        !self.vehicle.gone()
    }

    fn swing(&mut self, turn: &mut Turn<'_, impl World>) {
        if self.spin == 0.0 {
            self.report(turn, Moment::Starts, self.ball_at(self.angle));
        }
        let from = self.ball_at(self.angle);
        self.spin -= GRAVITY / self.cable() * libm::sinf(self.angle) * STEP;
        self.angle += self.spin * STEP;
        let way = self.ball_at(self.angle) - from;
        let direction = way.normalize_or(self.heading);
        for who in Owner::BOTH {
            let person = &turn.people[who.index()];
            let nearest = from.clamp(person.feet(), person.eye);
            if nearest.distance(from) < RADIUS + 0.4 && self.spin > 0.2 {
                turn.orders.push(Order::KnockOver { who });
            }
        }
        // The front of the ball touches the wall first.
        let front = from + direction * RADIUS;
        let touch = first_touch(turn.world, front, way, RADIUS * 0.7);
        if let Some(share) = touch.filter(|_| self.spin > 0.0) {
            let speed = self.spin * self.cable();
            let at = front + way * share;
            turn.orders.push(Order::Strike {
                owner: self.owner,
                at,
                direction,
                energy: MASS * speed * speed / 2.0,
            });
            self.report(turn, Moment::Struck, at);
            self.spin *= -BOUNCES;
        }
        if self.spin < 0.0 || self.angle > THROUGH {
            self.swings += 1;
            self.spin = 0.0;
            self.pulls = (self.swings < SWINGS).then_some(Pull {
                from: self.angle,
                since: 0.0,
            });
        }
    }

    fn report(&self, turn: &mut Turn<'_, impl World>, moment: Moment, at: Vec3) {
        turn.events.push(CallEvent {
            owner: self.owner,
            call: Call::Crane,
            moment,
            at,
        });
    }
}

/// From 0 to 1, slow at both ends.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
