//! Water pipes and power cables, and what happens when they break.

use mole_levels::{Break, House, Rules, UtilityKind};
use rapier3d::math::Vector;

use crate::{Event, STEP, Soil};

/// The claws break a pipe or cable this close to the middle of a scrape, in metres. A tunnel is
/// wider than this, so the mole can also uncover one without breaking it.
const CLAW_REACH: f32 = 0.5;
/// Water comes out in a ball of this size, and spreads this fast, in metres and seconds.
const FIRST_SPLASH: f32 = 0.5;
const SPREAD: f32 = 1.0;
/// Steps between two looks at which soil got wet. Each look redraws soil.
const SOAK_STEPS: u32 = 10;

/// A pipe or cable in the ground.
#[derive(Clone, Debug)]
pub struct Utility {
    pub id: String,
    pub kind: UtilityKind,
    /// Corners of the run.
    pub path: Vec<Vector>,
    /// What breaking it does, from the level data.
    pub effect: Break,
    /// Where it was broken, if it was.
    pub broken_at: Option<Vector>,
    /// Seconds until the effect ends. 0 before it breaks and after it is dealt with.
    pub left: f32,
}

impl Utility {
    /// The point on it that is closest to `from`.
    #[must_use]
    pub fn nearest_point(&self, from: Vector) -> Option<Vector> {
        self.path
            .windows(2)
            .map(|ends| {
                let run = ends[1] - ends[0];
                let along = (from - ends[0]).dot(run) / run.length_squared().max(1e-6);
                ends[0] + run * along.clamp(0.0, 1.0)
            })
            .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
    }

    fn active(&self) -> bool {
        self.left > 0.0
    }
}

/// Water in the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flood {
    pub at: Vector,
    /// How far the water has spread by now, in metres.
    pub radius: f32,
    /// How far it will spread.
    pub full_radius: f32,
    /// Seconds until the water is gone. The mud stays.
    pub left: f32,
    /// The pipe it comes from, as an index in [`crate::Sim::utilities`].
    pub utility: Option<usize>,
}

impl Flood {
    fn covers(&self, p: Vector) -> bool {
        p.y < 0.0 && p.distance(self.at) < self.radius
    }
}

pub struct Hazards {
    utilities: Vec<Utility>,
    floods: Vec<Flood>,
    /// Speed of the mole in water, where 1 is normal.
    wading: f32,
    steps: u32,
}

impl Hazards {
    pub fn new(house: &House, rules: &Rules) -> Self {
        let utilities = house.utilities.iter().map(|u| Utility {
            id: u.id.clone(),
            kind: u.kind,
            path: u.path.iter().copied().map(Vector::from).collect(),
            effect: rules.utilities[&u.kind].clone(),
            broken_at: None,
            left: 0.0,
        });
        Self {
            utilities: utilities.collect(),
            floods: Vec::new(),
            wading: rules
                .utilities
                .get(&UtilityKind::WaterPipe)
                .map_or(1.0, |pipe| pipe.mole_speed),
            steps: 0,
        }
    }

    pub fn utilities(&self) -> &[Utility] {
        &self.utilities
    }

    pub fn floods(&self) -> &[Flood] {
        &self.floods
    }

    pub fn nearest(&self, kind: UtilityKind, from: Vector) -> Option<(usize, Vector)> {
        self.utilities
            .iter()
            .enumerate()
            .filter(|(_, u)| u.kind == kind && u.broken_at.is_none())
            .filter_map(|(i, u)| Some((i, u.nearest_point(from)?)))
            .min_by(|a, b| a.1.distance(from).total_cmp(&b.1.distance(from)))
    }

    pub fn blackout(&self) -> f32 {
        self.utilities
            .iter()
            .filter(|u| u.kind == UtilityKind::PowerCable)
            .map(|u| u.left)
            .fold(0.0, f32::max)
    }

    pub fn guard_sight(&self) -> f32 {
        let active = self.utilities.iter().filter(|u| u.active());
        active.map(|u| u.effect.guard_sight).fold(1.0, f32::min)
    }

    pub fn scanner_off(&self) -> bool {
        self.utilities
            .iter()
            .any(|u| u.active() && u.effect.scanner_off)
    }

    /// Speed of the mole at a point, where 1 is normal.
    pub fn pace(&self, mole: Vector) -> f32 {
        if self.floods.iter().any(|f| f.covers(mole)) {
            self.wading
        } else {
            1.0
        }
    }

    pub fn flood(&mut self, at: Vector, radius: f32, seconds: f32, utility: Option<usize>) {
        self.floods.push(Flood {
            at,
            radius: FIRST_SPLASH.min(radius),
            full_radius: radius,
            left: seconds,
            utility,
        });
    }

    /// Breaks whatever the claws hit according to `events`.
    pub fn scratch(&mut self, events: &mut Vec<Event>) {
        for i in 0..events.len() {
            if let Event::Dug { at, .. } = events[i] {
                self.strike(at, CLAW_REACH, events);
            }
        }
    }

    /// Breaks every pipe and cable that comes within `reach` of a point.
    pub fn strike(&mut self, at: Vector, reach: f32, events: &mut Vec<Event>) {
        for i in 0..self.utilities.len() {
            let utility = &mut self.utilities[i];
            let hit = utility.nearest_point(at).filter(|p| p.distance(at) < reach);
            let (None, Some(point)) = (utility.broken_at, hit) else {
                continue;
            };
            utility.broken_at = Some(point);
            utility.left = utility.effect.seconds;
            events.push(Event::UtilityBroke {
                at: point,
                utility: i,
                kind: utility.kind,
            });
            let (radius, seconds) = (utility.effect.flood_radius, utility.left);
            if radius > 0.0 {
                self.flood(point, radius, seconds, Some(i));
            }
        }
    }

    /// Lets water spread and time pass. Returns whether soil turned to mud.
    pub fn step(&mut self, soil: &mut Soil, events: &mut Vec<Event>) -> bool {
        for (i, utility) in self.utilities.iter_mut().enumerate() {
            if utility.active() {
                utility.left = (utility.left - STEP).max(0.0);
                if !utility.active() {
                    events.push(Event::UtilityEnded {
                        utility: i,
                        kind: utility.kind,
                    });
                }
            }
        }
        self.steps = self.steps.wrapping_add(1);
        let look = self.steps.is_multiple_of(SOAK_STEPS);
        let mut softened = false;
        for flood in &mut self.floods {
            flood.radius = (flood.radius + SPREAD * STEP).min(flood.full_radius);
            flood.left -= STEP;
            if look {
                softened |= soil.soak(flood.at, flood.radius);
            }
        }
        self.floods.retain(|flood| flood.left > 0.0);
        softened
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digging_past_a_cable_only_uncovers_it() {
        let campaign = mole_levels::campaign().expect("levels load");
        let mut hazards = Hazards::new(&campaign.houses[3], &campaign.rules);
        let (_, cable) = hazards
            .nearest(UtilityKind::PowerCable, Vector::ZERO)
            .expect("the bungalow has a cable");
        let scrape = |at| Event::Dug {
            at,
            soil: 0,
            volume: 0.1,
            strength: 1.0,
        };
        let mut events = vec![scrape(cable - Vector::Y * 0.7)];
        hazards.scratch(&mut events);
        assert_eq!(events.len(), 1);
        events.push(scrape(cable - Vector::Y * 0.3));
        hazards.scratch(&mut events);
        hazards.scratch(&mut events);
        assert_eq!(events.len(), 3, "it breaks once");
        assert!(hazards.blackout() > 30.0);
    }
}
