//! What the houses are for people and for things that fly: walls, floors and falling rubble.

use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::*;

use super::{Collapse, NOT_A_PIECE, loosen};
use crate::doll::{Obstacle, Shove};

/// People push rubble lighter than this away, in kilograms.
const LIGHT: f32 = 60.0;
/// Rubble knocks people over from this weight and speed on, in kilograms and metres per second.
const HEAVY: f32 = 4.0;
const FAST: f32 = 3.0;

/// Limp bodies look for things to touch this far around them, in metres.
const ROOM: f32 = 0.35;

/// What a part of a body touches.
#[derive(Clone, Copy, Debug, Default)]
pub struct Touch {
    /// How far the body must move.
    pub push: Vector,
    /// How falling rubble moved that hit it, in metres per second.
    pub fell_on: Option<Vector>,
}

/// Where a ball that flies meets a house.
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub piece: usize,
    /// Share of the way that it flew until then.
    pub share: f32,
    /// Out of the wall, towards the ball.
    pub normal: Vector,
}

/// Half the thickness of a look, in metres.
const SIGHT: f32 = 0.05;

impl Collapse {
    /// Runs a question about all pieces, but without soil and furniture.
    fn ask<T>(&self, question: impl FnOnce(QueryPipeline<'_>) -> T) -> T {
        self.ask_about(|_| true, question)
    }

    /// The same about only some of the pieces.
    fn ask_about<T>(
        &self,
        wanted: impl Fn(usize) -> bool,
        question: impl FnOnce(QueryPipeline<'_>) -> T,
    ) -> T {
        let pieces = self.pieces.len();
        self.ask_colliders(|number| number < pieces && wanted(number), question)
    }

    /// The same about what is in the way of people, so also about furniture. Lamps and pictures are
    /// in nobody's way until they fall. The game lists low lamps among the solid things.
    fn ask_for_person<T>(&self, question: impl FnOnce(QueryPipeline<'_>) -> T) -> T {
        let pieces = self.pieces.len();
        let wanted = |number: usize| {
            let object = number.checked_sub(pieces);
            !object.is_some_and(|object| self.hangs_still(object))
        };
        self.ask_colliders(wanted, question)
    }

    /// `wanted` gets the number of a piece, or that of a piece of furniture after all of those.
    fn ask_colliders<T>(
        &self,
        wanted: impl Fn(usize) -> bool,
        question: impl FnOnce(QueryPipeline<'_>) -> T,
    ) -> T {
        let solid = |_: ColliderHandle, c: &Collider| {
            c.user_data == NOT_A_PIECE || wanted(c.user_data as usize)
        };
        let filter = QueryFilter::default()
            .exclude_collider(self.soil)
            .predicate(&solid);
        let w = &self.world;
        let dispatcher = w.narrow_phase.query_dispatcher();
        question(
            w.broad_phase
                .as_query_pipeline(dispatcher, &w.bodies, &w.colliders, filter),
        )
    }

    /// Pushes a ball of a body out of walls and furniture. Light rubble gives way.
    pub fn push_person(&mut self, ball: Vector, radius: f32) -> Touch {
        let found = self.ask_for_person(|all| all.project_point(ball, radius, false));
        let Some((collider, nearest)) = found else {
            return Touch::default();
        };
        let away = ball - nearest.point;
        let distance = away.length().max(1e-4);
        let push = if nearest.is_inside {
            -away / distance * (distance + radius).min(0.12)
        } else if distance < radius {
            away / distance * (radius - distance)
        } else {
            return Touch::default();
        };
        let touch = Touch {
            push,
            fell_on: None,
        };
        let Some(handle) = self.world.colliders[collider].parent() else {
            return touch;
        };
        if handle == self.base || self.is_standing_furniture(handle) {
            return touch;
        }
        let body = &mut self.world.bodies[handle];
        let towards = body
            .velocity_at_point(nearest.point)
            .dot(push.normalize_or_zero());
        let fell_on = body.mass() > HEAVY && towards > FAST;
        let fell_on = fell_on.then(|| body.velocity_at_point(nearest.point));
        if body.mass() < LIGHT {
            loosen(body);
            let kick = -push.normalize_or_zero() * body.mass() * 0.25;
            body.apply_impulse_at_point(kick, nearest.point, true);
        }
        Touch { push, fell_on }
    }

    /// How heavy rubble moves that comes down on a ball of a body, if there is any. It moves nothing.
    pub fn falls_on(&self, ball: Vector, radius: f32) -> Option<Vector> {
        let (collider, nearest) =
            self.ask_for_person(|all| all.project_point(ball, radius, false))?;
        let away = ball - nearest.point;
        if !nearest.is_inside && away.length() > radius {
            return None;
        }
        let handle = self.world.colliders[collider].parent()?;
        if handle == self.base || self.is_standing_furniture(handle) {
            return None;
        }
        let body = &self.world.bodies[handle];
        let way = body.velocity_at_point(nearest.point);
        let out = if nearest.is_inside { -away } else { away };
        let towards = way.dot(out.normalize_or(-Vector::Y));
        (body.mass() > HEAVY && towards > FAST).then_some(way)
    }

    /// Everything that a limp body between two corners can touch, but not the ground.
    pub fn obstacles(&self, (low, high): (Vector, Vector), found: &mut Vec<Obstacle>) {
        let around = Vector::splat(ROOM);
        let bounds = Aabb::new(low - around, high + around);
        self.ask_for_person(|all| {
            for (_, collider) in all.intersect_aabb_conservative(bounds) {
                let Some(shape) = collider.shape().as_cuboid() else {
                    continue;
                };
                let body = collider.parent().filter(|&handle| handle != self.base);
                let body = body.filter(|&handle| !self.is_standing_furniture(handle));
                let moves = body.map(|handle| &self.world.bodies[handle]);
                found.push(Obstacle {
                    pose: *collider.position(),
                    half: shape.half_extents,
                    edge: 0.0,
                    velocity: moves.map_or(Vector::ZERO, |body| {
                        if body.is_fixed() {
                            return Vector::ZERO;
                        }
                        body.velocity_at_point(collider.position().translation)
                    }),
                    gives: body.filter(|&handle| self.world.bodies[handle].mass() < LIGHT),
                });
            }
        });
    }

    /// Light rubble gives way to a body that falls on it. It gets no faster than `most`.
    pub fn shove(&mut self, shove: &Shove, most: f32) {
        let body = &mut self.world.bodies[shove.body];
        loosen(body);
        let room = (most - body.linvel().length()).max(0.0) * body.mass();
        body.apply_impulse_at_point(shove.push.clamp_length_max(room), shove.at, true);
    }

    /// Height of the floor or rubble that a ray down from `from` meets first.
    pub fn floor_below(&self, from: Vector, reach: f32) -> Option<f32> {
        let ray = Ray::new(from, -Vector::Y);
        let hit = self.ask(|pieces| pieces.cast_ray(&ray, reach, true));
        hit.map(|(_, way)| from.y - way)
    }

    /// The same for the feet of a person, who can also stand on furniture.
    pub fn floor_for_person(&self, from: Vector, reach: f32) -> Option<f32> {
        let ray = Ray::new(from, -Vector::Y);
        let hit = self.ask_for_person(|all| all.cast_ray(&ray, reach, true));
        hit.map(|(_, way)| from.y - way)
    }

    /// Whether anything is less than `reach` above a point.
    pub fn ceiling_above(&self, from: Vector, reach: f32) -> bool {
        let ray = Ray::new(from, Vector::Y);
        self.ask_for_person(|all| all.cast_ray(&ray, reach, true))
            .is_some()
    }

    /// The piece closest to a place.
    pub fn piece_close_to(&self, at: Vector, reach: f32) -> Option<usize> {
        let (collider, _) = self.ask(|pieces| pieces.project_point(at, reach, true))?;
        let piece = self.world.colliders[collider].user_data;
        (piece != NOT_A_PIECE).then_some(piece as usize)
    }

    /// The first piece that a ball meets on its way. It flies over low rubble.
    pub fn sweep(&self, from: Vector, way: Vector, radius: f32) -> Option<Wall> {
        self.sweep_about(|piece| !self.crumbled(piece), from, way, radius)
    }

    /// The first piece that still stands where it was built. Rubble does not count.
    pub fn sweep_standing(&self, from: Vector, way: Vector, radius: f32) -> Option<Wall> {
        self.sweep_about(|piece| self.standing(piece), from, way, radius)
    }

    fn sweep_about(
        &self,
        wanted: impl Fn(usize) -> bool,
        from: Vector,
        way: Vector,
        radius: f32,
    ) -> Option<Wall> {
        let options = ShapeCastOptions {
            compute_impact_geometry_on_penetration: true,
            stop_at_penetration: false,
            ..ShapeCastOptions::with_max_time_of_impact(1.0)
        };
        let start = Pose::from_translation(from);
        let hit = self.ask_about(wanted, |pieces| {
            pieces.cast_shape(&start, way, &Ball::new(radius), options)
        });
        let (collider, hit) = hit?;
        let piece = self.world.colliders[collider].user_data;
        (piece != NOT_A_PIECE).then(|| Wall {
            piece: piece as usize,
            share: hit.time_of_impact,
            normal: hit.normal1.normalize_or(-way.normalize_or(-Vector::Y)),
        })
    }

    /// The piece closest to a place that something steers into. Low rubble does not count.
    pub fn touching(&self, at: Vector, reach: f32) -> Option<usize> {
        self.touching_about(|piece| !self.crumbled(piece), at, reach)
    }

    /// The closest piece that has fallen, whole or crumbled.
    pub fn touching_rubble(&self, at: Vector, reach: f32) -> Option<usize> {
        self.touching_about(|piece| !self.standing(piece), at, reach)
    }

    fn touching_about(
        &self,
        wanted: impl Fn(usize) -> bool,
        at: Vector,
        reach: f32,
    ) -> Option<usize> {
        let (collider, nearest) =
            self.ask_about(wanted, |pieces| pieces.project_point(at, reach, true))?;
        let piece = self.world.colliders[collider].user_data;
        let near = nearest.is_inside || nearest.point.distance(at) < reach;
        (near && piece != NOT_A_PIECE).then_some(piece as usize)
    }

    /// The first piece on a straight line, how far away it is, and the direction out of it.
    /// Bodies are a little smaller than the pieces they stand for. So the line has some thickness,
    /// or it would slip through the cracks between them.
    pub fn look_at(
        &self,
        from: Vector,
        direction: Vector,
        reach: f32,
    ) -> Option<(usize, f32, Vector)> {
        let wall = self.sweep(from, direction * reach, SIGHT)?;
        // The ball stops before the wall.
        let far = (wall.share * reach + SIGHT).min(reach);
        Some((wall.piece, far, wall.normal))
    }
}
