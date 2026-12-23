//! Garden gnomes and the bowling ball, which leave the hand like a rock. What they do on the way is
//! up to the simulation: a gnome breaks into shards, and a ball rolls.

use mole_core::Owner;

use super::{Button, Turn};
use crate::{Item, Load, Moment, Order, STEP, World, over};

/// It leaves the hand this far in front of the eye, in metres.
const HAND: f32 = 0.4;

/// How one kind of thing is thrown.
pub(crate) struct Throw {
    load: Load,
    item: Item,
    /// Metres per second after a tap and at full power.
    pub speed: [f32; 2],
    /// Seconds to full power.
    pub fill: f32,
    /// Seconds until the next one is in the hand.
    pub pause: f32,
}

/// Heavy and clumsy: it does not fly as far as a rock.
pub(crate) const GNOMES: Throw = Throw {
    load: Load::Gnome,
    item: Item::Gnomes,
    speed: [5.0, 13.5],
    fill: 0.9,
    pause: 3.0,
};

/// It rolls the rest of the way.
pub(crate) const BALL: Throw = Throw {
    load: Load::BowlingBall,
    item: Item::BowlingBall,
    speed: [4.0, 10.5],
    fill: 1.1,
    pause: 6.0,
};

/// The wait for the next one.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Rest {
    pub left: f32,
}

impl Rest {
    pub fn wait(&mut self) {
        self.left = (self.left - STEP).max(0.0);
    }
}

impl Throw {
    pub fn step<W: World>(
        &self,
        rest: &mut Rest,
        button: &mut Button,
        owner: Owner,
        turn: &mut Turn<'_, W>,
    ) {
        let intent = turn.person(owner).intent;
        let Some(filled) = button.release(intent.fire, over(rest.left)) else {
            return;
        };
        rest.left = self.pause;
        let [slow, fast] = self.speed;
        let speed = slow + (fast - slow) * (filled / self.fill).min(1.0);
        let look = intent.look();
        let at = turn.person(owner).eye + look * HAND;
        turn.orders.push(Order::Launch {
            load: self.load,
            owner,
            at,
            velocity: look * speed,
        });
        turn.report(owner, self.item, Moment::Shot, at);
    }
}
