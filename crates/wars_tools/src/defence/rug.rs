//! The rug, against what runs along the ground. It lies on the lawn until its owner pulls it away
//! from below whatever is on it.

use glam::Vec3;
use wars_core::Owner;

use crate::{
    Body, Context, Cue, Effect, Fate, Gadget, Input, Item, Load, Model, Moment, Mover, Moving,
    Order, Part, Readiness, Refusal, STEP, Timing,
    garden::Wait,
    intent::direction,
    mover::{Fallen, across, is_free},
};

/// Half its width and length, in metres.
const HALF: [f32; 2] = [1.0, 1.5];
/// It rolls out this far in front of the feet, to its middle, in metres.
const AHEAD: f32 = 2.3;
/// Seconds until it can be used again after a pull, and after a pull at nothing.
const RESTS: f32 = 15.0;
const MISSED: f32 = 3.0;
/// Seconds to roll out and to come back.
const ROLLS: f32 = 0.35;
/// Slower than this, something stands on it and could stay for long, in metres per second.
const STANDS: f32 = 0.3;
/// What flies back rises to this height, in metres.
const HIGH: f32 = 4.5;
/// How it is held, from the feet: ahead and up, in metres.
const ARMS: [f32; 2] = [0.5, 0.95];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Lying {
    at: Vec3,
    yaw: f32,
    /// Since it began to roll out, or since the pull.
    age: f32,
    pulled: bool,
}

/// Seconds until something is on the rug, and until it leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Crossing {
    enters: f32,
    leaves: f32,
}

impl Lying {
    /// How something that goes straight on crosses it.
    fn crossing(&self, at: Vec3, velocity: Vec3) -> Option<Crossing> {
        let ahead = direction(self.yaw, 0.0);
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let from = at - self.at;
        let (mut enters, mut leaves) = (0.0f32, f32::INFINITY);
        for (side, half) in [right, ahead].into_iter().zip(HALF) {
            let (at, speed) = (from.dot(side), velocity.dot(side));
            if speed.abs() < 1e-3 {
                if at.abs() > half {
                    return None;
                }
                continue;
            }
            let (one, other) = ((-half - at) / speed, (half - at) / speed);
            enters = enters.max(one.min(other));
            leaves = leaves.min(one.max(other));
        }
        (enters < leaves).then_some(Crossing { enters, leaves })
    }

    /// How good a pull would be now, and the sign for it.
    fn judge(&self, mover: &Mover) -> Option<(Timing, Option<Cue>)> {
        let Crossing { enters, leaves } = self.crossing(mover.at, mover.velocity)?;
        let on = enters < STEP;
        if on && mover.velocity.with_y(0.0).length() < STANDS {
            let now = Cue {
                close: 1.0,
                perfect: true,
            };
            return Some((Timing::Perfect, Some(now)));
        }
        let timing = if on { Timing::of(leaves) } else { Timing::Miss };
        let cue = Cue::of(leaves).map(|cue| Cue {
            perfect: timing == Timing::Perfect,
            ..cue
        });
        Some((timing, cue))
    }
}

#[derive(Debug, Default)]
pub(crate) struct Rug {
    lies: Option<Lying>,
    wait: Wait,
    cue: Option<Cue>,
    fallen: Vec<Fallen>,
    /// Where it is held, and the way the person looks.
    held: Option<(Vec3, f32)>,
}

impl Rug {
    fn lay_out(&mut self, input: &Input, cx: &mut Context) {
        let person = input.person;
        let yaw = person.intent.yaw;
        let ahead = direction(yaw, 0.0);
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let mut at = person.feet().with_y(0.0) + ahead * AHEAD;
        // Up to the fence, and not below it.
        let deep = HALF[0] * right.z.abs() + HALF[1] * ahead.z.abs();
        at.z = cx.owner.sign() * (at.z * cx.owner.sign()).max(deep + 0.1);
        let corners = [
            [0.0, 0.0],
            [-1.0, -1.0],
            [1.0, -1.0],
            [-1.0, 1.0],
            [1.0, 1.0],
        ];
        let free = corners.iter().all(|[x, z]| {
            let place = at + right * *x * HALF[0] + ahead * *z * HALF[1];
            is_free(cx.world, cx.owner, place)
        });
        if !free {
            return cx.refuse(Refusal::NoRoom);
        }
        self.lies = Some(Lying {
            at,
            yaw,
            age: 0.0,
            pulled: false,
        });
        cx.happens(Item::Rug, Moment::Warns, at);
    }

    /// Pulls it away from below everything that is on it.
    fn pull(&mut self, lying: Lying, cx: &mut Context) {
        let owner = cx.owner;
        let mut best = None;
        for mover in cx.movers.iter().filter(|mover| mover.runs) {
            let Some((timing, _)) = lying.judge(mover).filter(|one| one.0 != Timing::Miss) else {
                continue;
            };
            let perfect = timing == Timing::Perfect;
            best = Some(perfect || best == Some(true));
            let to = across(owner.other(), mover.at);
            if let Moving::Thing(Load::BowlingBall) = mover.what {
                self.stop_ball(mover, perfect.then_some(to), cx);
                continue;
            }
            cx.effects.push(Effect::Meet {
                owner,
                id: mover.id,
                fate: if perfect {
                    Fate::Thrown { to }
                } else {
                    Fate::Down
                },
                perfect,
            });
        }
        self.lies = Some(Lying {
            age: 0.0,
            pulled: true,
            ..lying
        });
        let rest = if best.is_some() { RESTS } else { MISSED };
        self.wait.begin(rest * cx.tuning.wait);
        let moment = match best {
            Some(true) => Moment::Works,
            Some(false) => Moment::Stopped,
            None => Moment::Fires,
        };
        cx.happens(Item::Rug, moment, lying.at);
    }

    /// The simulation has the ball. It flies to a place on the other lawn and rolls on from there, or
    /// it stops here.
    fn stop_ball(&mut self, ball: &Mover, to: Option<Vec3>, cx: &mut Context) {
        let (id, owner) = (ball.id, cx.owner);
        if let Some(to) = to {
            cx.orders.push(Order::Return {
                id,
                owner,
                velocity: crate::aim::arc(ball.at, to, HIGH),
            });
        } else {
            cx.orders.push(Order::Take { id });
            self.fallen.push(Fallen::new(Load::BowlingBall, ball.at));
        }
        cx.effects.push(Effect::Stopped {
            owner,
            id,
            perfect: to.is_some(),
        });
    }
}

impl Gadget for Rug {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.wait.pass();
        self.fallen.retain_mut(Fallen::pass);
        self.cue = None;
        let person = input.person;
        if let Some(lying) = &mut self.lies {
            lying.age += STEP;
            if lying.pulled && lying.age > ROLLS {
                self.lies = None;
            }
        }
        let ahead = direction(person.intent.yaw, 0.0);
        self.held = input.used.then(|| {
            let arms = person.feet() + ahead * ARMS[0] + Vec3::Y * ARMS[1];
            (arms, person.intent.yaw)
        });
        if !input.used {
            return;
        }
        match self.lies {
            Some(lying) if !lying.pulled => {
                let runs = cx.movers.iter().filter(|mover| mover.runs);
                let cues = runs.filter_map(|mover| lying.judge(mover)?.1);
                self.cue = cues.max_by(|a, b| {
                    let good = |cue: &Cue| f32::from(cue.perfect) + cue.close;
                    good(a).total_cmp(&good(b))
                });
                if input.pressed {
                    self.pull(lying, cx);
                }
            }
            None if input.pressed && self.wait.over() => self.lay_out(input, cx),
            _ if input.pressed => cx.refuse(Refusal::Loading),
            _ => {}
        }
    }

    fn cue(&self) -> Option<Cue> {
        self.cue
    }

    fn lies(&self) -> Option<Vec3> {
        self.lies.filter(|one| !one.pulled).map(|one| one.at)
    }

    fn take_up(&mut self) {
        self.lies = None;
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        out.extend(self.fallen.iter().map(Fallen::part));
        let Some(lying) = self.lies else {
            if let Some((at, yaw)) = self.held {
                out.push(Part::new(Model::RugRolled, at, yaw));
            }
            return;
        };
        let share = (lying.age / ROLLS).min(1.0);
        // It grows away from its owner, and goes back to them.
        let (long, back) = if lying.pulled {
            (1.0 - share, share)
        } else {
            (share, 1.0 - share)
        };
        let near = lying.at - direction(lying.yaw, 0.0) * HALF[1] * back;
        out.push(Part {
            stretch: long.max(0.02),
            ..Part::new(Model::Rug, near, lying.yaw)
        });
        if let Some((hands, _)) = self.held {
            let end = lying.at - direction(lying.yaw, 0.0) * HALF[1] + Vec3::Y * 0.03;
            out.push(Part::between(Model::Cord, end, hands - Vec3::Y * 0.1));
        }
    }

    fn readiness(&self) -> Readiness {
        if self.wait.over() {
            Readiness::Ready
        } else {
            Readiness::Waiting(self.wait.share())
        }
    }
}

/// Whether something of the simulation runs along the ground now: it rolls on the lawn.
pub(crate) fn rolls(load: Load, at: Vec3, side: Owner) -> bool {
    /// A ball that lies on the lawn is lower than this, in metres.
    const LOW: f32 = 0.3;
    load.runs() && at.y < LOW && Owner::of_side(at.z) == side
}
