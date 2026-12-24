//! Who else comes when you phone: a water truck, a crane with a wrecking ball, a pizza courier, and
//! a storm.
//!
//! Truck and crane drive up outside the side fence of the attacked garden, in plain sight. Whoever
//! is attacked can throw things at them until the driver has had enough and leaves. They never drive
//! into each other: see [`vehicle`].

mod crane;
mod pizza;
mod storm;
mod truck;
mod vehicle;

use std::fmt::Debug;

use glam::Vec3;

pub(crate) use crane::Crane;
pub(crate) use pizza::Pizza;
pub use storm::Storm;
pub(crate) use storm::WeatherService;
pub(crate) use truck::WaterTruck;
pub(crate) use vehicle::Vehicle;

use crate::{
    Body, Context, Gadget, Input, Item, Load, Moment, Part, Person, Readiness, Refusal, Solid,
    Threat,
};

/// Somebody who comes after a phone call, does one thing and leaves.
pub(crate) trait Visit: Debug + Send + Sync + Sized {
    const ITEM: Item;

    /// They are on their way from now on. `mark` is the place that the caller looks at.
    fn new(caller: &Person, mark: Vec3, cx: &mut Context) -> Self;

    /// Returns false when they are out of sight.
    fn step(&mut self, input: &Input, cx: &mut Context) -> bool;

    /// Seconds until they begin, and below 0 after that.
    fn begins_in(&self) -> f32;

    fn threat(&self) -> Option<Threat>;

    fn show(&self, out: &mut Vec<Part>);

    /// What the other side can throw things at.
    fn vehicle(&self) -> Option<&Vehicle> {
        None
    }

    fn vehicle_mut(&mut self) -> Option<&mut Vehicle> {
        None
    }

    fn solid(&self) -> Option<Solid> {
        None
    }
}

/// The phone number of a [`Visit`]. One at a time comes for each caller.
#[derive(Debug)]
pub(crate) struct Line<V> {
    visit: Option<V>,
    /// What has hit the vehicle since the last step.
    bumps: Vec<Load>,
}

impl<V> Default for Line<V> {
    fn default() -> Self {
        Self {
            visit: None,
            bumps: Vec::new(),
        }
    }
}

impl<V: Visit> Line<V> {
    fn call(&mut self, caller: &Person, cx: &mut Context) {
        if self.visit.is_some() {
            return cx.refuse(Refusal::LineBusy);
        }
        let mark = if V::ITEM.needs_mark() {
            cx.mark(caller)
        } else {
            Some(caller.eye)
        };
        let Some(mark) = mark else {
            return cx.refuse(Refusal::NothingToMark);
        };
        if cx.pay(V::ITEM, caller) {
            self.visit = Some(V::new(caller, mark, cx));
            cx.happens(V::ITEM, Moment::Called, caller.eye);
        }
    }

    /// Lets the driver feel what has hit the vehicle.
    fn feel(&mut self, cx: &mut Context) {
        let vehicle = self.visit.as_mut().and_then(V::vehicle_mut);
        let Some(vehicle) = vehicle else {
            return self.bumps.clear();
        };
        for load in self.bumps.drain(..) {
            let at = vehicle.middle();
            if vehicle.bumped(load) {
                vehicle.leave(cx.traffic);
                cx.happens(V::ITEM, Moment::Stopped, at);
            }
        }
    }
}

impl<V: Visit> Gadget for Line<V> {
    fn step(&mut self, input: &Input, cx: &mut Context) {
        self.feel(cx);
        if self.visit.as_mut().is_some_and(|v| !v.step(input, cx)) {
            self.visit = None;
        }
        if input.pressed {
            self.call(input.person, cx);
        }
    }

    fn readiness(&self) -> Readiness {
        match self.visit.as_ref().map(V::begins_in) {
            None => Readiness::Ready,
            // At work or leaving, so nobody answers the phone.
            Some(left) => Readiness::OnItsWay(left.max(0.0)),
        }
    }

    fn threats(&self, out: &mut Vec<Threat>) {
        out.extend(self.visit.as_ref().and_then(V::threat));
    }

    fn show(&self, _body: Option<&Body>, out: &mut Vec<Part>) {
        if let Some(visit) = &self.visit {
            visit.show(out);
        }
    }

    fn solid(&self, _body: Option<&Body>) -> Option<Solid> {
        self.visit.as_ref()?.solid()
    }

    fn vehicle(&self) -> Option<Vehicle> {
        self.visit.as_ref()?.vehicle().copied()
    }

    fn bumped(&mut self, load: Load, _body: Option<&mut Body>) {
        self.bumps.push(load);
    }
}
