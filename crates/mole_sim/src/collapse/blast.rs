//! What charges, mud and sliding sand do to the house and its rubble.

use rapier3d::prelude::*;

use super::{Before, Collapse, KICK, MOST_SPEED, index, loosen};
use crate::{Event, soil::CELL, soil::Soil};

/// A charge reaches this many times as far into the house as into the soil.
const REACH: f32 = 2.2;
/// Damage to a bond right at a charge of power 1. At 1 a bond breaks.
const FORCE: f32 = 4.0;
/// Share of its hold on the ground that a footing loses right at a charge of power 1.
const SHAKES_LOOSE: f32 = 3.0;
/// Rubble is thrown from within this many times that reach, at this speed in metres per second.
/// The strongest charge throws a small piece 6 m high.
const THROW_REACH: f32 = 1.5;
const THROW: f32 = 6.7;
/// Rubble of this weight gets half that speed, in kilograms.
const HEAVY: f32 = 400.0;

impl Collapse {
    /// Breaks and throws what is close to a charge.
    pub fn blast(
        &mut self,
        soil: &Soil,
        at: Vector,
        radius: f32,
        power: f32,
        events: &mut Vec<Event>,
    ) {
        let reach = radius * REACH;
        let mut broken = Vec::new();
        let mut hit = Vec::new();
        for i in 0..self.bonds.len() {
            let bond = self.structure.bonds[i];
            let (a, b) = (self.position(bond.a), self.position(bond.b));
            let near = 1.0 - ((a.translation + b.translation) / 2.0).distance(at) / reach;
            if self.bonds[i].broken || near <= 0.0 {
                continue;
            }
            let state = &mut self.bonds[i];
            state.damage += near * power * FORCE / bond.tough.max(1.0);
            if state.damage >= 1.0 {
                self.break_bond(i);
                broken.push(i);
                let body = self.pieces[bond.a].body;
                if body != self.base && !hit.contains(&body) {
                    hit.push(body);
                }
            }
        }
        // The shock also ruins the ground that is left around the hole.
        for (state, piece) in self.pieces.iter_mut().zip(&self.structure.pieces) {
            let Some(nearest) = piece.feet.iter().map(|f| f.distance(at)).reduce(f32::min) else {
                continue;
            };
            let near = (1.0 - nearest / reach).max(0.0);
            state.sunk = (state.sunk + near * power * SHAKES_LOOSE).min(1.0);
        }
        self.measure_footing(soil);
        self.report_cracks(&broken, events);
        self.review_rooms(soil, true, events);
        self.split(&hit);
        self.throw(at, reach * THROW_REACH, power);
        self.check_support = true;
    }

    fn throw(&mut self, at: Vector, reach: f32, power: f32) {
        for (handle, body) in self.world.bodies.iter_mut() {
            let away = body.center_of_mass() - at;
            let near = 1.0 - away.length() / reach;
            if handle == self.base || near <= 0.0 {
                continue;
            }
            loosen(body);
            let speed = near * power * THROW / (1.0 + body.mass() / HEAVY);
            // Mostly up, because that is where the open sky is.
            let way = (away.normalize_or(Vector::Y) + Vector::Y).normalize_or(Vector::Y);
            let velocity = body.linvel() + way * speed;
            body.set_linvel(velocity.clamp_length_max(MOST_SPEED), true);
            let before = &mut self.before[index(handle)];
            *before = Before {
                kick: before.kick.max(KICK + speed),
                still: 0,
                ..*before
            };
        }
    }

    /// Tells the physics about cells of soil that filled up.
    pub fn soil_filled(&mut self, cells: &[IVector]) {
        if cells.is_empty() {
            return;
        }
        let shape = self.world.colliders.get_mut(self.soil).expect("soil stays");
        let shape = shape
            .shape_mut()
            .as_voxels_mut()
            .expect("soil is made of voxels");
        for cell in cells {
            shape.set_voxel(*cell, true);
        }
    }

    /// Looks again at what the footings stand on, after soil turned to mud.
    pub fn soil_softened(&mut self, soil: &Soil) {
        self.measure_footing(soil);
        self.check_support = true;
    }

    /// Whether a fallen piece touches a soil cell.
    pub fn rubble_near(&self, cell: Vector) -> bool {
        let fallen = |_: ColliderHandle, c: &Collider| c.parent().is_some_and(|b| b != self.base);
        let w = &self.world;
        w.broad_phase
            .as_query_pipeline(
                w.narrow_phase.query_dispatcher(),
                &w.bodies,
                &w.colliders,
                QueryFilter::default().predicate(&fallen),
            )
            .project_point(cell, CELL, true)
            .is_some()
    }
}
