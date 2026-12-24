//! The time before the first attack, in which both sides carry their machines out. It knows nothing
//! about the browser.

use wars_core::Owner;
use wars_sim::STEP;
use wars_tools::{Event, Moment, Order, Tools};

/// The neighbour holds fire for at least this long, in seconds.
const LEAST: f32 = 12.0;
/// And at most this long, and so much longer for each machine that you brought.
const MOST: f32 = 20.0;
const EACH: f32 = 14.0;
/// Whoever throws from farther away than this from the fence hits nobody, in metres.
const FRONT: f32 = 9.0;

/// The neighbour attacks nobody until you attack, or until all your machines stand in their places,
/// or until you had enough time for that.
#[derive(Clone, Copy, Debug)]
pub struct Truce {
    seconds: f32,
    most: f32,
}

impl Truce {
    #[must_use]
    pub fn new(tools: &Tools) -> Self {
        Self {
            seconds: 0.0,
            most: MOST + EACH * tools.waiting(Owner::You).count() as f32,
        }
    }

    /// Moves on by one step, after the tools have done theirs. Returns whether the truce is over.
    pub fn step(&mut self, tools: &Tools) -> bool {
        self.seconds += STEP;
        let ready = tools.waiting(Owner::You).next().is_none() && self.seconds >= LEAST;
        ready || self.seconds >= self.most || attacks(tools)
    }

    /// Seconds until it is over in any case.
    #[must_use]
    pub fn left(&self) -> f32 {
        (self.most - self.seconds).max(0.0)
    }
}

/// Whether you did something in the last step that the neighbour won't put up with.
fn attacks(tools: &Tools) -> bool {
    let you = |owner: &Owner| *owner == Owner::You;
    let sends = |order: &Order| match order {
        // A rock that somebody throws behind the house comes down in their own garden.
        Order::Launch { owner, at, .. } => you(owner) && at.z < FRONT,
        Order::Strike { owner, .. }
        | Order::Burn { owner, .. }
        | Order::Pay { owner, .. }
        | Order::Hit { owner, .. } => you(owner),
        _ => false,
    };
    let starts = |event: &Event| match event {
        Event::WindUp { owner, .. } | Event::PlaneCalled { owner, .. } => you(owner),
        Event::Used { owner, moment, .. } => {
            you(owner) && matches!(moment, Moment::Fires | Moment::Called)
        }
        _ => false,
    };
    tools.orders().iter().any(sends) || tools.events().iter().any(starts)
}
