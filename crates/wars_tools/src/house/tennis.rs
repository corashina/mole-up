use glam::Vec3;

use crate::{
    Body, Context, Gadget, Input, Item, Load, Model, Moment, Order, Part, Person, Readiness, STEP,
    Threat,
    aim::{flat_throw, launch},
    over, turned,
};

/// Seconds that it hums before the first ball, between two balls, and to fill it again.
const HUMS: f32 = 1.5;
const EVERY: f32 = 0.4;
const FILLS: f32 = 42.0;
/// Balls in one load, and how many each step of the improvement from the shop adds.
const BALLS: u32 = 30;
const MORE: u32 = 4;
/// Metres per second.
const SPEED: f32 = 19.0;
/// It follows the person this fast, in radians per second. Whoever runs is faster.
const TURNS: f32 = 0.45;
/// It turns this far to each side, in radians.
const SIDE: f32 = 1.2;
/// The balls leave at this height and this far in front of its middle, in metres.
const MUZZLE: [f32; 2] = [1.15, 0.45];
/// Each ball goes this far beside the aim, in radians.
const SPREAD: f32 = 0.025;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Ready,
    /// Seconds until the first ball.
    Humming(f32),
    /// Balls that are left, and seconds until the next one.
    Shooting(u32, f32),
    /// Seconds until it is full.
    Filling(f32),
}

/// Shoots balls at the other person by itself. They hurt no house, but whoever is hit sits down.
#[derive(Debug)]
pub(crate) struct TennisMachine {
    state: State,
    pitch: f32,
    balls: u32,
    id: u32,
    /// Where it aims.
    at: Vec3,
}

impl Default for TennisMachine {
    fn default() -> Self {
        Self {
            state: State::Ready,
            pitch: 0.0,
            balls: 0,
            id: 0,
            at: Vec3::ZERO,
        }
    }
}

fn muzzle(body: &Body) -> Vec3 {
    let [up, ahead] = MUZZLE;
    body.at + Vec3::Y * up + launch(body.yaw, 0.0, ahead)
}

fn chest(person: &Person) -> Vec3 {
    person.feet() + Vec3::Y * 0.9
}

fn in_reach(body: &Body, foe: &Person) -> bool {
    flat_throw(muzzle(body), chest(foe), SPEED).is_some()
}

impl TennisMachine {
    /// Turns a little towards a person.
    fn follow(&mut self, body: &mut Body, input: &Input) {
        // Into smoke it shoots where somebody was last.
        if input.hidden {
            return;
        }
        let foe = input.foe;
        self.at = foe.feet();
        // Whoever is out of reach is safe.
        let Some(aim) = flat_throw(muzzle(body), chest(foe), SPEED) else {
            return;
        };
        let yaw = turned(body.owner, aim.yaw, SIDE);
        let most = TURNS * STEP;
        body.yaw += (yaw - body.yaw).clamp(-most, most);
        self.pitch += (aim.pitch - self.pitch).clamp(-most, most);
    }

    fn shoot(&mut self, cx: &mut Context, from: Vec3, yaw: f32) {
        self.balls += 1;
        let aside = |n: u32| (cx.chance(n) % 1000) as f32 / 500.0 - 1.0;
        let (right, up) = (aside(self.balls * 2), aside(self.balls * 2 + 1));
        cx.orders.push(Order::Launch {
            load: Load::TennisBall,
            owner: cx.owner,
            at: from,
            velocity: launch(yaw + right * SPREAD, self.pitch + up * SPREAD, SPEED),
        });
        cx.happens(Item::TennisMachine, Moment::Fires, from);
    }
}

impl Gadget for TennisMachine {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        let Some(mut body) = cx.body.as_deref().copied() else {
            return;
        };
        if body.broken() || body.away {
            return;
        }
        match self.state {
            State::Ready if body.on && !input.hidden && in_reach(&body, input.foe) => {
                self.state = State::Humming(HUMS);
                self.id = cx.new_id();
                self.at = input.foe.feet();
                cx.happens(Item::TennisMachine, Moment::Warns, body.middle());
            }
            State::Ready => {}
            State::Humming(left) => {
                self.follow(&mut body, input);
                self.state = if over(left - STEP) {
                    State::Shooting(BALLS + MORE * cx.tuning.amount, 0.0)
                } else {
                    State::Humming(left - STEP)
                };
            }
            State::Shooting(0, _) => {
                self.state = State::Filling(FILLS * cx.tuning.wait);
                cx.happens(Item::TennisMachine, Moment::Ends, body.middle());
            }
            State::Shooting(balls, left) => {
                self.follow(&mut body, input);
                self.state = if over(left) {
                    self.shoot(cx, muzzle(&body), body.yaw);
                    State::Shooting(balls - 1, EVERY)
                } else {
                    State::Shooting(balls, left - STEP)
                };
            }
            State::Filling(left) => {
                self.state = if over(left - STEP) {
                    State::Ready
                } else {
                    State::Filling(left - STEP)
                };
            }
        }
        if let Some(place) = cx.body.as_deref_mut() {
            *place = body;
        }
    }

    fn broke(&mut self) {
        self.state = State::Filling(FILLS / 2.0);
    }

    fn readiness(&self) -> Readiness {
        match self.state {
            State::Ready => Readiness::Ready,
            State::Humming(left) => Readiness::OnItsWay(left),
            // Until the last ball.
            State::Shooting(balls, _) => Readiness::OnItsWay(balls as f32 * EVERY),
            State::Filling(left) => Readiness::Waiting((left / FILLS).min(1.0)),
        }
    }

    fn threats(&self, out: &mut Vec<Threat>) {
        let left = match self.state {
            State::Humming(left) => left,
            State::Shooting(..) => 0.0,
            _ => return,
        };
        out.push(Threat {
            id: self.id,
            item: Item::TennisMachine,
            at: self.at,
            radius: 1.0,
            left: left + 0.5,
        });
    }

    fn show(&self, body: Option<&Body>, out: &mut Vec<Part>) {
        let Some(body) = body else { return };
        let tilt = if body.broken() { 0.35 } else { 0.0 };
        out.push(Part {
            roll: tilt,
            ..Part::new(Model::TennisMachine, body.at, body.yaw)
        });
        out.push(Part {
            pitch: self.pitch - tilt,
            roll: tilt,
            ..Part::new(Model::TennisBarrel, body.at + Vec3::Y * MUZZLE[0], body.yaw)
        });
    }
}
