//! The giant slingshot. It shoots flower pots, or whatever heavy thing its owner has picked up in
//! the garden, such as the piano that the other side has just dropped there.

use glam::Vec3;
use mole_core::Owner;

use super::{Pull, Wait, pass};
use crate::{
    Body, Context, Gadget, Input, Item, Load, Model, Moment, Order, Part, Readiness, Refusal, STEP,
    Threat, aim::landing_of, intent::direction, over,
};

/// The band leaves at this height above the lawn, in metres.
pub(crate) const MUZZLE: f32 = 1.5;
/// Where the rubber starts: this far to each side, and this high, in metres.
const PRONG: (f32, f32) = (0.46, 1.55);
/// How far it turns to each side, and its lowest and highest aim, in radians.
const TURN: f32 = 1.2;
const PITCH: [f32; 2] = [-0.1, 1.0];
/// Speed without and with full power, in metres per second. Heavy things fly at a share of it.
pub(crate) const SPEED: [f32; 2] = [8.0, 19.0];
const HEAVY: f32 = 0.8;
/// Seconds to full power, of creaking rubber before the shot, and until the next one.
pub(crate) const FILL: f32 = 1.2;
const WIND_UP: f32 = 1.2;
const LOAD: f32 = 7.0;
/// Half the size of a flower pot, for working out where it lands, in metres.
const HALF: f32 = 0.2;
/// People pick up what is this close to them on the lawn, in metres.
const PICK_UP: f32 = 1.3;
/// Things lie there for this long, and at most this many.
const LIES: f32 = 45.0;
const MOST: usize = 3;

/// A heavy thing in the garden of the slingshot's owner.
#[derive(Clone, Copy, Debug)]
struct Litter {
    load: Load,
    at: Vec3,
    left: f32,
}

#[derive(Debug)]
pub(super) struct Slingshot {
    owner: Owner,
    pull: Pull,
    /// How far the band is pulled, from 0 to 1.
    power: f32,
    pitch: f32,
    /// Seconds until the shot leaves.
    leaves: Option<f32>,
    wait: Wait,
    carried: Option<Load>,
    litter: Vec<Litter>,
    danger: Option<Threat>,
}

impl Slingshot {
    pub fn new(owner: Owner) -> Self {
        Self {
            owner,
            pull: Pull::default(),
            power: 0.0,
            pitch: 0.3,
            leaves: None,
            wait: Wait::default(),
            carried: None,
            litter: Vec::new(),
            danger: None,
        }
    }

    fn load(&self) -> Load {
        self.carried.unwrap_or(Load::FlowerPot)
    }

    fn velocity(&self, yaw: f32) -> Vec3 {
        let [slow, fast] = SPEED;
        let share = if self.carried.is_some() { HEAVY } else { 1.0 };
        direction(yaw, self.pitch) * (slow + (fast - slow) * self.power) * share
    }

    fn tidy(&mut self, input: &Input, cx: &mut Context) {
        self.litter.retain_mut(|one| {
            one.left -= STEP;
            !over(one.left)
        });
        if self.carried.is_some() || input.person.down {
            return;
        }
        let eye = input.person.eye.with_y(0.0);
        let near = |one: &Litter| one.at.distance(eye) < PICK_UP;
        if let Some(i) = self.litter.iter().position(near) {
            let one = self.litter.swap_remove(i);
            self.carried = Some(one.load);
            cx.happens(Item::Slingshot, Moment::Works, one.at);
        }
    }

    fn shoot(&mut self, muzzle: Vec3, yaw: f32, cx: &mut Context) {
        let velocity = self.velocity(yaw);
        cx.orders.push(Order::Launch {
            load: self.load(),
            owner: cx.owner,
            at: muzzle,
            velocity,
        });
        cx.happens(Item::Slingshot, Moment::Fires, muzzle);
        // A wall can have fallen since the band was let go.
        let landing = landing_of(cx.world, muzzle, velocity, HALF);
        if let Some(danger) = &mut self.danger {
            (danger.at, danger.left) = (landing.at, landing.seconds);
        }
        self.leaves = None;
        self.carried = None;
        self.power = 0.0;
        self.wait.begin(LOAD * cx.tuning.wait);
    }
}

impl Gadget for Slingshot {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        pass(&mut self.danger);
        self.tidy(input, cx);
        self.wait.pass();
        let Some(body) = cx.body.as_mut().filter(|body| !body.broken()) else {
            return;
        };
        let muzzle = body.at + Vec3::Y * MUZZLE;
        if let Some(left) = &mut self.leaves {
            *left -= STEP;
            if over(*left) {
                let yaw = body.yaw;
                self.shoot(muzzle, yaw, cx);
            }
            return;
        }
        if !self.wait.over() {
            if input.pressed {
                cx.refuse(Refusal::Loading);
            }
            return;
        }
        if input.used {
            body.turn(input.person.intent.yaw, TURN);
            let [low, high] = PITCH;
            self.pitch = input.person.intent.pitch.clamp(low, high);
        }
        let (yaw, middle) = (body.yaw, body.middle());
        let shoots = self.pull.release(input, true).is_some();
        if !shoots {
            self.power = self.pull.power(FILL).unwrap_or(0.0);
            return;
        }
        self.leaves = Some(WIND_UP);
        let landing = landing_of(cx.world, muzzle, self.velocity(yaw), HALF);
        self.danger = Some(Threat {
            id: cx.new_id(),
            item: Item::Slingshot,
            at: landing.at,
            radius: self.load().reach(),
            left: WIND_UP + landing.seconds,
        });
        cx.happens(Item::Slingshot, Moment::Warns, middle);
    }

    fn landed(&mut self, load: Load, at: Vec3) {
        let fits = matches!(load, Load::Stone | Load::Piano | Load::Bathtub);
        if !fits || at.y > 0.6 || Owner::of_side(at.z) != self.owner {
            return;
        }
        let one = Litter {
            load,
            at: at.with_y(0.0),
            left: LIES,
        };
        // The same thing lands a few times while it bounces.
        let bounced = self
            .litter
            .iter_mut()
            .find(|old| old.load == load && LIES - old.left < 2.5 && old.at.distance(one.at) < 6.0);
        if let Some(old) = bounced {
            old.at = one.at;
            return;
        }
        if self.litter.len() == MOST {
            self.litter.remove(0);
        }
        self.litter.push(one);
    }

    fn broke(&mut self) {
        if self.leaves.take().is_some() {
            self.danger = None;
        }
        self.power = 0.0;
    }

    fn readiness(&self) -> Readiness {
        if self.leaves.is_some() {
            Readiness::Waiting(1.0)
        } else if self.wait.over() {
            Readiness::Ready
        } else {
            Readiness::Waiting(self.wait.share())
        }
    }

    fn power(&self) -> Option<f32> {
        self.pull.power(FILL)
    }

    fn threats(&self, out: &mut Vec<Threat>) {
        out.extend(self.danger);
    }

    fn show(&self, body: Option<&Body>, out: &mut Vec<Part>) {
        for one in &self.litter {
            out.push(Part::new(model(one.load), one.at, one.at.x));
        }
        let Some(body) = body else { return };
        let mut fork = Part::new(Model::Slingshot, body.at, body.yaw);
        fork.roll = if body.broken() { 1.2 } else { 0.0 };
        out.push(fork);
        if body.broken() || !self.wait.over() {
            return;
        }
        // The pouch goes back and down while the band is pulled.
        let back = direction(body.yaw, self.pitch) * (0.2 + 1.1 * self.power);
        let at = body.at + Vec3::Y * MUZZLE - back;
        let mut pouch = Part::new(model(self.load()), at, body.yaw);
        pouch.pitch = self.pitch;
        out.push(pouch);
        let right = direction(body.yaw, 0.0).cross(Vec3::Y);
        for side in [-1.0, 1.0] {
            let prong = body.at + Vec3::Y * PRONG.1 + right * PRONG.0 * side;
            let end = at + right * HALF * 0.8 * side;
            out.push(Part::between(Model::Band, prong, end));
        }
    }
}

fn model(load: Load) -> Model {
    match load {
        Load::Stone => Model::LyingStone,
        Load::Piano => Model::LyingPiano,
        Load::Bathtub => Model::LyingBathtub,
        _ => Model::FlowerPot,
    }
}
