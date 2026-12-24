//! A ball that rolls over the lawn, through doors and into the walls behind them.

use rapier3d::math::Vector;
use wars_core::{BurstKind, Owner};

use super::{Flying, HARMLESS, LEAVES_HAND, LIES, reaches};
use crate::{Event, STEP, Soil, collapse::Collapse};

/// Slows down by this much on the lawn and on a floor, in metres per second squared.
const LAWN: f32 = 1.4;
const FLOOR: f32 = 0.6;
/// It rolls up a step as high as this, and falls down from anything higher, in metres.
const STEP_UP: f32 = 0.32;
/// Slower than this it lies still, in metres per second.
const RESTS: f32 = 0.5;
/// Speed that is left after a wall gave way, and after one that did not.
const THROUGH: f32 = 0.82;
const BACK: f32 = 0.3;
/// Share of its energy that each touch of rubble takes over, and speed that is left after it.
const AT_RUBBLE: f32 = 0.2;
const ASIDE: f32 = 0.96;
/// It goes off this many seconds after somebody threw it, or before that where it stops.
const FUSE: f32 = 4.0;

impl Flying {
    /// Comes down on something flat. `velocity` is how it arrives.
    pub(super) fn land(
        &mut self,
        velocity: Vector,
        piece: Option<usize>,
        house: &mut Collapse,
        events: &mut Vec<Event>,
    ) {
        let down = -velocity.y;
        if down > HARMLESS {
            self.knock(-Vector::Y * down, piece, house, events);
        }
        self.missile.velocity = velocity.with_y(0.0);
        self.rolls = true;
    }

    /// Rolls for one step. Returns who was hit.
    pub(super) fn roll(
        &mut self,
        people: [Option<Vector>; 2],
        soil: &Soil,
        house: &mut Collapse,
        events: &mut Vec<Event>,
    ) -> Option<Owner> {
        let radius = self.missile.kind.radius();
        let speed = self.missile.velocity.length();
        let (low, high) = soil.bounds();
        let here = self.missile.at;
        let left_plot =
            here.x.clamp(low.x, high.x) != here.x || here.z.clamp(low.z, high.z) != here.z;
        if left_plot {
            self.lies = Some(LIES);
            return None;
        }
        if speed < RESTS || self.age > FUSE {
            self.bursts = Some(BurstKind::Strike);
            self.gone = true;
            return None;
        }
        let ahead = self.missile.velocity / speed;
        let at = self.missile.at;
        let over = at + Vector::Y * STEP_UP;
        let wall = house
            .sweep_standing(over, ahead * speed * STEP, radius)
            .filter(|wall| wall.normal.y < 0.7);
        let share = wall.map_or(1.0, |wall| wall.share);
        self.missile.at = at + ahead * speed * STEP * share;
        if let Some(wall) = wall {
            let gave_way =
                speed > HARMLESS && self.knock(ahead * speed, Some(wall.piece), house, events);
            self.missile.velocity = if gave_way {
                ahead * speed * THROUGH
            } else {
                let out = wall.normal.with_y(0.0).normalize_or(-ahead);
                let into = (ahead * speed).dot(out).min(0.0);
                ahead * speed - out * into * (1.0 + BACK)
            };
            return None;
        }

        let here = self.missile.at;
        if let Some(rubble) = house.touching_rubble(here, radius) {
            // It pushes rubble aside, also heavy pieces.
            let energy = self.missile.kind.mass() * speed * speed / 2.0 * AT_RUBBLE;
            house.push_piece(rubble, ahead, energy);
            self.missile.velocity *= ASIDE;
        }
        let speed = self.missile.velocity.length();
        let above = here + Vector::Y * (STEP_UP + radius);
        let lawn = soil.floor_below(above);
        let floor = house.floor_below(above, 2.0 * STEP_UP + 2.0 * radius);
        let ground = floor.map_or(lawn, |floor| floor.max(lawn));
        if here.y - radius - ground > STEP_UP {
            // Over an edge, or into a hole in the lawn.
            self.rolls = false;
        } else {
            self.missile.at.y = ground + radius;
            let slows = if ground > lawn { FLOOR } else { LAWN };
            self.missile.velocity = ahead * (speed - slows * STEP).max(0.0);
        }
        Owner::BOTH.into_iter().find(|who| {
            let own = *who == self.missile.owner && self.age < LEAVES_HAND;
            let feet = people[who.index()].filter(|_| !own && speed > HARMLESS);
            // A ball at the feet is enough.
            feet.is_some_and(|feet| reaches(feet, self.missile.at, radius))
        })
    }

    /// Hits what is ahead. Returns whether it gave way.
    fn knock(
        &self,
        velocity: Vector,
        piece: Option<usize>,
        house: &mut Collapse,
        events: &mut Vec<Event>,
    ) -> bool {
        let Self { missile, .. } = self;
        // It hits a wall above the foundation.
        let lift = Vector::Y * if velocity.y == 0.0 { STEP_UP } else { 0.0 };
        super::strike(
            &super::Strike {
                kind: missile.kind,
                owner: missile.owner,
                at: missile.at + velocity.normalize_or_zero() * missile.kind.radius() + lift,
                velocity,
            },
            piece,
            house,
            events,
        )
    }
}
