//! Sand that slides back into the tunnels dug through it.
//!
//! Every opened cell of sand sends one cell of sand down after a while. It comes to lie at the
//! bottom of the hole, so a tunnel fills from its floor, and one that reaches into firmer soil
//! fills only as far as its sand goes. Sand that slid in is loose: a footing can't stand on it.

use std::{cmp::Reverse, collections::BinaryHeap};

use rapier3d::math::{IVector, Vector};

use crate::{
    Event, STEP, Soil,
    collapse::Collapse,
    soil::{CELL, Cell},
};

/// Sand never comes this close to the middle of the mole, in metres.
const CLEAR: f32 = 1.0;
/// Seconds until sand tries again when the mole or rubble is in its way.
const WAIT: f32 = 1.0;
/// Density a filling cell gains each second. From empty to full is 2.
const RISE: f32 = 2.5;
/// Cells that may start to fill in one step. This spreads a large cave-in over several frames.
const MOST_STARTS: usize = 12;
/// Steps between two events while sand slides.
const REPORT_STEPS: u32 = 12;

#[derive(Default)]
pub struct Sand {
    steps: u32,
    /// Opened cells and the step in which their sand slides, soonest first.
    waiting: BinaryHeap<Reverse<(u32, Cell, usize)>>,
    /// Cells that fill up now.
    filling: Vec<Cell>,
    /// Soil, sum of the places and number of cells since the last event.
    slid: Option<(usize, Vector, u32)>,
}

impl Sand {
    pub fn step(
        &mut self,
        soil: &mut Soil,
        house: &mut Collapse,
        mole: Vector,
        events: &mut Vec<Event>,
    ) {
        self.steps += 1;
        for cell in soil.take_unstable() {
            let kind = usize::from(soil.kind_at(cell));
            if let Some(seconds) = soil.kinds()[kind].caves_in_after {
                self.wait(cell, kind, seconds);
            }
        }
        self.start(soil, house, mole);
        self.fill(soil, house, mole);
        if self.steps.is_multiple_of(REPORT_STEPS)
            && let Some((kind, places, count)) = self.slid.take()
        {
            events.push(Event::CavedIn {
                at: places / count as f32,
                soil: kind,
                volume: count as f32 * CELL.powi(3),
            });
        }
    }

    fn wait(&mut self, cell: Cell, kind: usize, seconds: f32) {
        let due = self.steps + (seconds / STEP) as u32;
        self.waiting.push(Reverse((due, cell, kind)));
    }

    fn start(&mut self, soil: &mut Soil, house: &Collapse, mole: Vector) {
        for _ in 0..MOST_STARTS {
            let Some(&Reverse((due, cell, kind))) = self.waiting.peek() else {
                return;
            };
            if due > self.steps {
                return;
            }
            self.waiting.pop();
            // Water binds sand: what turned to mud in the meantime stays where it is.
            if usize::from(soil.kind_at(cell)) != kind {
                continue;
            }
            let Some(place) = soil.landing_place(cell) else {
                continue;
            };
            let at = soil.point(place);
            if at.distance(mole) < CLEAR || house.rubble_near(at) {
                self.wait(cell, kind, WAIT);
                continue;
            }
            soil.start_filling(place, kind);
            self.filling.push(place);
            let (_, places, count) = self.slid.get_or_insert((kind, Vector::ZERO, 0));
            *places += at;
            *count += 1;
        }
    }

    fn fill(&mut self, soil: &mut Soil, house: &mut Collapse, mole: Vector) {
        let mut closed = Vec::new();
        self.filling.retain(|&cell| {
            if soil.point(cell).distance(mole) < CLEAR {
                return true;
            }
            let (solid, full) = soil.fill(cell, RISE * STEP);
            if solid {
                closed.push(IVector::from_array(cell.map(|c| c as i32)));
            }
            !full
        });
        house.soil_filled(&closed);
    }
}
