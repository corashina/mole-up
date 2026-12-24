use std::f32::consts::FRAC_PI_2;

use glam::Vec3;

use crate::{
    Body, Context, Gadget, Input, Item, Load, Model, Part, Person, Solid, World, aim::launch,
};

/// Somebody puts a shield down this far in front of them, in metres, or this far from a wall that
/// is closer.
const AHEAD: f32 = 1.0;
const FROM_WALL: f32 = 0.25;
/// It stands at least this far from the fence, in metres.
const FROM_FENCE: f32 = 0.6;
/// From the eyes to the hands and to the feet, in metres.
const HANDS: f32 = 0.6;
const EYES: f32 = 1.6;

/// A mattress or a mirror that its owner carries to where they need it. It stands upright there
/// and stops what the other side sends. While somebody carries it, it stops nothing.
#[derive(Clone, Copy, Debug)]
pub struct Shield {
    item: Item,
    carried: bool,
}

impl Shield {
    pub(crate) fn new(item: Item) -> Self {
        Self {
            item,
            carried: false,
        }
    }

    /// Half the width, height and thickness in metres.
    fn half(&self) -> Vec3 {
        match self.item {
            Item::Mirror => Vec3::new(0.6, 0.95, 0.04),
            _ => Vec3::new(0.8, 0.95, 0.12),
        }
    }
}

impl Gadget for Shield {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        let world = cx.world;
        let Some(body) = cx.body.as_deref_mut() else {
            return;
        };
        if input.used {
            self.carried = true;
            body.at = input.person.eye - Vec3::Y * EYES;
            body.yaw = input.person.intent.yaw;
        } else if std::mem::take(&mut self.carried) {
            body.at = put_down(input.person, body.owner.sign(), world, AHEAD, FROM_WALL);
        }
    }

    fn solid(&self, body: Option<&Body>) -> Option<Solid> {
        let body = body.filter(|_| !self.carried)?;
        Some(Solid {
            owner: body.owner,
            item: self.item,
            at: body.at + Vec3::Y * self.half().y,
            yaw: body.yaw,
            half: self.half(),
        })
    }

    fn bumped(&mut self, load: Load, body: Option<&mut Body>) {
        let harm = match load {
            Load::Stone => 3,
            Load::Piano | Load::Bathtub => 5,
            _ => 1,
        };
        if let Some(body) = body {
            body.health = body.health.saturating_sub(harm);
        }
    }

    fn show(&self, body: Option<&Body>, out: &mut Vec<Part>) {
        let Some(body) = body else { return };
        let model = match (self.item, body.broken()) {
            (Item::Mirror, false) => Model::Mirror,
            (Item::Mirror, true) => Model::MirrorBroken,
            (_, false) => Model::Mattress,
            (_, true) => Model::MattressTorn,
        };
        let standing = Part::new(model, body.at, body.yaw);
        out.push(if self.carried {
            // On its side under the right arm, so that whoever carries it still sees the garden.
            let ahead = launch(body.yaw, 0.0, 1.0);
            let right = Vec3::new(-ahead.z, 0.0, ahead.x);
            Part {
                at: body.at + Vec3::Y * 0.75 + right * 0.6 - ahead * 0.7,
                yaw: body.yaw - FRAC_PI_2,
                roll: FRAC_PI_2,
                ..standing
            }
        } else {
            standing
        });
    }
}

/// Where something stands that a person puts down `far` metres in front of them, or `gap` metres
/// before a wall that is closer. `side` is the sign of z on their side.
pub(crate) fn put_down(person: &Person, side: f32, world: &dyn World, far: f32, gap: f32) -> Vec3 {
    let ahead = launch(person.intent.yaw, 0.0, 1.0);
    let hands = person.eye - Vec3::Y * HANDS;
    let wall = world.ray(hands, hands + ahead * (far + gap));
    let far = wall.map_or(far, |at| (at.distance(hands) - gap).max(0.0));
    let mut place = hands + ahead * far;
    place.z = side * (place.z * side).max(FROM_FENCE);
    let floor = world.ray(place, place - Vec3::Y * 4.0);
    floor.unwrap_or(place.with_y(0.0))
}
