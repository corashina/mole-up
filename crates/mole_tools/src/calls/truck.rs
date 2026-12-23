use glam::Vec3;
use mole_core::Owner;

use super::{Call, CallEvent, Moment, STREET, Stage, Turn, Vehicle};
use crate::{Order, STEP, Threat, ThreatKind, tools::World};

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
/// Places to stop beside the marked one, in metres towards the fence.
const TRIES: [f32; 4] = [0.0, 3.0, 6.0, 9.0];

/// Turns the ground to mud, so that the house above it sinks.
#[derive(Clone, Copy, Debug)]
pub struct WaterTruck {
    pub owner: Owner,
    pub vehicle: Vehicle,
    /// Where the water lands.
    pub at: Vec3,
    id: u32,
}

impl WaterTruck {
    pub(super) fn new(owner: Owner, id: u32, mark: Vec3, world: &impl World) -> Self {
        let mark = mark.with_y(0.0);
        let side = if mark.x < 0.0 { -1.0 } else { 1.0 };
        let toward_fence = owner.sign();
        // It stops where the house is not in the way of the jet.
        let options = TRIES.map(|aside| {
            let z = mark.z + toward_fence * aside;
            let z = if z * mark.z > 0.0 { z } else { 0.0 };
            let stand = Vec3::new(side * STREET, 0.0, z);
            let nozzle = stand + Vec3::Y * NOZZLE;
            let lands = world.ray(nozzle, mark - Vec3::Y * 0.1).unwrap_or(mark);
            (stand, lands.with_y(0.0))
        });
        let (stand, at) = options
            .into_iter()
            .min_by(|a, b| a.1.distance(mark).total_cmp(&b.1.distance(mark)))
            .unwrap_or((mark, mark));
        Self {
            owner,
            vehicle: Vehicle::new(stand, -owner.sign(), COMES),
            at,
            id,
        }
    }

    /// Where the jet leaves the truck.
    #[must_use]
    pub fn nozzle(&self) -> Vec3 {
        self.vehicle.position() + Vec3::Y * NOZZLE
    }

    /// Seconds until the water flows, below 0 after that.
    #[must_use]
    pub fn pours_in(&self) -> f32 {
        match self.vehicle.stage {
            Stage::Coming { left } => left + STARTS,
            Stage::Working { since } => STARTS - since,
            Stage::Leaving { .. } => f32::NEG_INFINITY,
        }
    }

    /// Share of the water that is out, while it flows.
    #[must_use]
    pub fn pouring(&self) -> Option<f32> {
        let share = -self.pours_in() / POURS;
        (0.0..=1.0).contains(&share).then_some(share)
    }

    pub(super) fn threat(&self) -> Option<Threat> {
        let left = self.pours_in();
        (left > 0.0 && left <= HEARD).then_some(Threat {
            id: self.id,
            kind: ThreatKind::WaterTruck,
            at: self.at,
            radius: JET,
            left,
        })
    }

    /// Returns false when it is out of sight.
    pub(super) fn step(&mut self, turn: &mut Turn<'_, impl World>) -> bool {
        let before = self.pours_in();
        let stopped = self.vehicle.drive();
        let now = self.pours_in();
        let mut report = |moment, at| {
            turn.events.push(CallEvent {
                owner: self.owner,
                call: Call::WaterTruck,
                moment,
                at,
            });
        };
        if before > HEARD && now <= HEARD {
            report(Moment::Heard, self.vehicle.position());
        }
        if stopped {
            report(Moment::Arrived, self.vehicle.position());
        }
        if before > 0.0 && now <= 0.0 && now.is_finite() {
            report(Moment::Starts, self.nozzle());
        }
        if let Some(share) = self.pouring() {
            let looks = |t: f32| (t / SPREADS) as u32;
            if looks(-now) != looks(-now + STEP) {
                turn.orders.push(Order::Soak {
                    at: self.at,
                    radius: FIRST + (RADIUS - FIRST) * share,
                });
            }
            let hit = |owner: &Owner| turn.people[owner.index()].feet().distance(self.at) < JET;
            let hit = Owner::BOTH.into_iter().filter(hit);
            turn.orders.extend(hit.map(|who| Order::KnockOver { who }));
        } else if now < -POURS && matches!(self.vehicle.stage, Stage::Working { .. }) {
            self.vehicle.leave();
            report(Moment::Done, self.vehicle.position());
        }
        !self.vehicle.gone()
    }
}
