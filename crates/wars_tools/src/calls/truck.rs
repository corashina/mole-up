use glam::Vec3;
use wars_core::Owner;

use super::{
    Visit,
    vehicle::{Lane, Stage, Vehicle},
};
use crate::{
    Context, Effect, Input, Item, Model, Moment, Order, Part, Person, STEP, Solid, Threat,
};

/// Seconds from the call until it stops, from then until the water flows, and of water.
const COMES: f32 = 8.0;
const STARTS: f32 = 1.0;
const POURS: f32 = 6.0;
/// The attacked side is warned this long before the water flows, in seconds.
const HEARD: f32 = 6.0;
/// The mud reaches this far at the end, in metres.
const RADIUS: f32 = 4.8;
const FIRST: f32 = 0.6;
/// Seconds between two looks at how far the mud has spread.
const SPREADS: f32 = 0.5;
/// The jet knocks people over within this distance of where it lands, in metres.
const JET: f32 = 1.2;
/// The nozzle is on the roof, at this height in metres.
const NOZZLE: f32 = 3.0;
/// The jet rises this far above a straight line, in metres. It has so many straight parts, and a
/// wave of this height runs along it.
const ARC: f32 = 1.5;
const PARTS: u32 = 14;
const WAVE: f32 = 0.07;
/// Places to stop beside the marked one, in metres towards the fence.
const TRIES: [f32; 4] = [0.0, 3.0, 6.0, 9.0];

/// The water lands at most this far from the middle along x, and between these distances from the
/// fence, in metres. So the mud always gets below a room of the house.
const ASIDE: f32 = 8.0;
const DEEP: [f32; 2] = [5.0, 19.0];

/// Turns the ground to mud, so that the house above it sinks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WaterTruck {
    owner: Owner,
    vehicle: Vehicle,
    /// Where the water lands.
    at: Vec3,
    id: u32,
}

impl WaterTruck {
    /// Where the jet leaves the truck.
    fn nozzle(&self) -> Vec3 {
        self.vehicle.position() + Vec3::Y * NOZZLE
    }

    /// Share of the water that is out, while it flows.
    fn pouring(&self) -> Option<f32> {
        let share = -self.begins_in() / POURS;
        (0.0..=1.0).contains(&share).then_some(share)
    }

    /// A place on the jet, from the nozzle at 0 to the ground at 1.
    fn jet(&self, share: f32) -> Vec3 {
        let straight = self.nozzle().lerp(self.at, share);
        straight + Vec3::Y * 4.0 * ARC * share * (1.0 - share)
    }
}

/// The closest place on the lawn from where water runs below the house of `side`.
fn beside_house(side: Owner, mark: Vec3) -> Vec3 {
    let x = mark.x.clamp(-ASIDE, ASIDE);
    let deep = (mark.z * side.sign()).clamp(DEEP[0], DEEP[1]);
    Vec3::new(x, 0.0, deep * side.sign())
}

impl Visit for WaterTruck {
    const ITEM: Item = Item::WaterTruck;

    fn new(_caller: &Person, mark: Vec3, cx: &mut Context) -> Self {
        let mark = beside_house(cx.owner.other(), mark);
        let lane = Lane::new(cx.owner, mark, cx.traffic);
        let toward_fence = cx.owner.sign();
        // It stops where the house is not in the way of the jet.
        let options = TRIES.map(|aside| {
            let z = mark.z + toward_fence * aside;
            let stand = lane.stand(if z * mark.z > 0.0 { z } else { 0.0 });
            let nozzle = stand + Vec3::Y * NOZZLE;
            let lands = cx.world.ray(nozzle, mark - Vec3::Y * 0.1).unwrap_or(mark);
            (stand, lands.with_y(0.0))
        });
        let (stand, at) = options
            .into_iter()
            .min_by(|a, b| a.1.distance(mark).total_cmp(&b.1.distance(mark)))
            .unwrap_or((mark, mark));
        Self {
            owner: cx.owner,
            vehicle: lane.send(stand, COMES),
            at,
            id: cx.new_id(),
        }
    }

    fn step(&mut self, input: &Input, cx: &mut Context) -> bool {
        let before = self.begins_in();
        self.vehicle.drive();
        let now = self.begins_in();
        if before > HEARD && now <= HEARD {
            cx.happens(Item::WaterTruck, Moment::Warns, self.vehicle.middle());
        }
        if before > 0.0 && now <= 0.0 {
            cx.happens(Item::WaterTruck, Moment::Fires, self.nozzle());
        }
        if let Some(share) = self.pouring() {
            let looks = |t: f32| (t / SPREADS) as u32;
            if looks(-now) != looks(-now + STEP) {
                let radius = FIRST + (RADIUS - FIRST) * share;
                cx.effects.push(Effect::Splash {
                    at: self.at,
                    reach: radius,
                });
                cx.orders.push(Order::Mud {
                    at: self.at,
                    radius,
                });
                cx.happens(Item::WaterTruck, Moment::Works, self.at);
            }
            for (who, person) in input.both(cx.owner) {
                if person.feet().distance(self.at) < JET {
                    let away = (person.feet() - self.at).normalize_or_zero();
                    cx.orders.push(Order::KnockOver {
                        who: who.into(),
                        push: Vec3::new(away.x, 0.0, away.z) * 3.2 + Vec3::Y * 1.5,
                    });
                }
            }
        } else if now < -POURS && matches!(self.vehicle.stage, Stage::Working { .. }) {
            self.vehicle.leave(cx.traffic);
            cx.happens(Item::WaterTruck, Moment::Ends, self.vehicle.middle());
        }
        !self.vehicle.gone()
    }

    fn begins_in(&self) -> f32 {
        match self.vehicle.stage {
            Stage::Coming { left } => left + STARTS,
            Stage::Working { since } => STARTS - since,
            Stage::Leaving { .. } => f32::NEG_INFINITY,
        }
    }

    fn threat(&self) -> Option<Threat> {
        let left = self.begins_in();
        (left > 0.0 && left <= HEARD).then_some(Threat {
            id: self.id,
            item: Item::WaterTruck,
            at: self.at,
            radius: JET,
            left,
        })
    }

    fn show(&self, out: &mut Vec<Part>) {
        if !self.vehicle.in_sight() {
            return;
        }
        let base = self.vehicle.position();
        out.push(Part::new(Model::WaterTruck, base, self.vehicle.yaw()));
        let Some(share) = self.pouring() else { return };
        // Each part begins where the last one ends. A small wave runs along, so that it flows.
        let joint = |i: u32| {
            let wave = libm::sinf(i as f32 * 1.7 - share * POURS * 14.0);
            self.jet(i as f32 / PARTS as f32) + Vec3::Y * WAVE * wave
        };
        out.extend((0..PARTS).map(|i| Part::between(Model::Water, joint(i), joint(i + 1))));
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
