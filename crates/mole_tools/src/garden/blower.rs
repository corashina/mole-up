//! The leaf blower. Its wind sends light things back over the fence: rocks, gnomes, frying pans and
//! rockets. Pots, stones and pianos are too heavy.

use super::Tank;
use crate::{Context, Effect, Gadget, Input, Item, Moment, Readiness, Refusal};

/// How far the wind reaches, in metres.
const REACH: f32 = 7.0;
/// The battery lasts for this long, and is full again after this time, in seconds.
const LASTS: f32 = 5.0;
const FILLS: f32 = 9.0;

#[derive(Debug, Default)]
pub(super) struct Blower {
    battery: Tank,
}

impl Gadget for Blower {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        let eye = input.person.eye;
        let fills = FILLS * cx.tuning.wait;
        if let Some(on) = self.battery.run(input.fire, LASTS, fills) {
            let moment = if on { Moment::Fires } else { Moment::Ends };
            cx.happens(Item::LeafBlower, moment, eye);
        } else if input.pressed && !self.battery.on {
            cx.refuse(Refusal::Loading);
        }
        if self.battery.on {
            cx.effects.push(Effect::Wind {
                owner: cx.owner,
                from: eye,
                look: input.person.intent.look(),
                reach: REACH,
            });
        }
    }

    fn readiness(&self) -> Readiness {
        if self.battery.left < 1.0 {
            Readiness::Waiting(1.0 - self.battery.left)
        } else {
            Readiness::Ready
        }
    }
}
