//! Garden gnomes, the bowling ball and the paint balloon, which leave the hand like a rock. What
//! they do on the way is up to the simulation: a gnome comes apart in the air, and a ball rolls and
//! then goes off.

use wars_core::Owner;

use super::{Pull, Wait, pass};
use crate::{
    Context, Flyer, Gadget, Input, Item, Load, Moment, Order, Person, Readiness, Threat,
    aim::landing_of,
};

/// It leaves the hand this far in front of the eye, in metres.
const HAND: f32 = 0.4;

/// How one kind of thing is thrown.
#[derive(Debug)]
pub(crate) struct Throw {
    load: Load,
    item: Item,
    /// Metres per second after a tap and at full power.
    pub speed: [f32; 2],
    /// Seconds to full power.
    pub fill: f32,
    /// Seconds until the next one is in the hand.
    pause: f32,
    /// Radius of the place where it comes down, for the warning, in metres.
    wide: f32,
}

/// Heavy and clumsy: it does not fly as far as a rock.
pub(crate) const GNOMES: Throw = Throw {
    load: Load::Gnome,
    item: Item::Gnomes,
    speed: [5.0, 13.5],
    fill: 0.9,
    pause: 30.0,
    wide: 2.4,
};

/// It rolls the rest of the way.
pub(crate) const BALL: Throw = Throw {
    load: Load::BowlingBall,
    item: Item::BowlingBall,
    speed: [4.0, 10.5],
    fill: 1.1,
    pause: 40.0,
    wide: 1.2,
};

/// Light, so it flies as far as a rock. It hurts nobody, so the warning is only news.
pub(crate) const PAINT: Throw = Throw {
    load: Load::Balloon,
    item: Item::PaintBalloon,
    speed: [6.0, 15.5],
    fill: 0.9,
    pause: 45.0,
    wide: 0.0,
};

#[derive(Debug)]
pub(super) struct Thrower {
    what: &'static Throw,
    pull: Pull,
    wait: Wait,
    danger: Option<Threat>,
}

impl Thrower {
    pub fn new(what: &'static Throw) -> Self {
        Self {
            what,
            pull: Pull::default(),
            wait: Wait::default(),
            danger: None,
        }
    }
}

impl Gadget for Thrower {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        pass(&mut self.danger);
        self.wait.pass();
        let Some(filled) = self.pull.release(input, self.wait.over()) else {
            return;
        };
        self.wait.begin(self.what.pause * cx.tuning.wait);
        let [slow, fast] = self.what.speed;
        let speed = slow + (fast - slow) * (filled / self.what.fill).min(1.0);
        let look = input.person.intent.look();
        let at = input.person.eye + look * HAND;
        cx.orders.push(Order::Launch {
            load: self.what.load,
            owner: cx.owner,
            at,
            velocity: look * speed,
        });
        let landing = landing_of(cx.world, at, look * speed, 0.0);
        self.danger = Some(Threat {
            id: cx.new_id(),
            item: self.what.item,
            at: landing.at,
            radius: self.what.wide,
            left: landing.seconds,
        });
        cx.happens(self.what.item, Moment::Fires, at);
    }

    fn readiness(&self) -> Readiness {
        if self.wait.over() {
            Readiness::Ready
        } else {
            Readiness::Waiting(self.wait.share())
        }
    }

    fn threats(&self, out: &mut Vec<Threat>) {
        out.extend(self.danger);
    }

    fn power(&self) -> Option<f32> {
        self.pull.power(self.what.fill)
    }

    fn swings(&self, owner: Owner, person: &Person) -> Option<(Flyer, f32)> {
        /// Before that it can still be a mistake.
        const SEEN: f32 = 0.25;
        let power = self.power()?;
        let swings = self.what.load.runs() && power > SEEN;
        let look = person.intent.look();
        let flyer = Flyer {
            id: 0,
            load: self.what.load,
            owner,
            at: person.eye + look * HAND,
            velocity: look * self.what.speed[1],
        };
        swings.then_some((flyer, (1.0 - power) * self.what.fill))
    }
}
