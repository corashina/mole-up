//! The leaf blower. Its wind sends light things back over the fence: rocks, gnomes, frying pans and
//! rockets. Pots, stones and pianos are too heavy.

use glam::Vec3;

use super::Tank;
use crate::{
    Body, Context, Effect, Gadget, Input, Item, Model, Moment, Part, Readiness, Refusal, STEP,
};

/// How far the wind reaches, in metres.
const REACH: f32 = 7.0;
/// The battery lasts for this long, and is full again after this time, in seconds.
const LASTS: f32 = 5.0;
const FILLS: f32 = 9.0;
/// Gusts that show the wind, and how fast they go, in metres per second.
const GUSTS: u32 = 3;
const SPEED: f32 = 12.0;

/// The wind while it blows.
#[derive(Clone, Copy, Debug)]
struct Wind {
    from: Vec3,
    look: Vec3,
    age: f32,
}

#[derive(Debug, Default)]
pub(super) struct Blower {
    battery: Tank,
    wind: Option<Wind>,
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
        let look = input.person.intent.look();
        self.wind = self.battery.on.then(|| Wind {
            from: eye,
            look,
            age: self.wind.map_or(0.0, |wind| wind.age) + STEP,
        });
        if self.battery.on {
            cx.effects.push(Effect::Wind {
                owner: cx.owner,
                from: eye,
                look,
                reach: REACH,
            });
        }
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        let Some(wind) = self.wind else { return };
        let from = wind.from - Vec3::Y * 0.3 + wind.look * 0.8;
        let long = (REACH - 0.8) / GUSTS as f32;
        let moved = (wind.age * SPEED) % long;
        for i in 0..GUSTS {
            let near = i as f32 * long + moved;
            let far = (near + long * 0.8).min(REACH - 0.8);
            if far - near > 0.3 {
                out.push(Part::between(
                    Model::Gust,
                    from + wind.look * near,
                    from + wind.look * far,
                ));
            }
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
