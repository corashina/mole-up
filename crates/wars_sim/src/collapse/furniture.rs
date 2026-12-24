//! Furniture, lamps and pictures. Each object is one box that stays in its place until its floor, wall
//! or ceiling goes, and then falls by itself. Nothing breaks it. It is not part of the house: it holds
//! nothing up and does not count as damage.

use rapier3d::prelude::*;
use wars_core::GRAVITY;

use super::{Before, Collapse, KICK, LANDING_SPEED, LOOSEN, MOST_SPEED, index, loosen};
use crate::{Event, STEP};

/// A floor this close below an object carries it, in metres.
const NEAR: f32 = 0.25;
/// A hit moves furniture within this distance, in metres for each cube root of a joule.
const SHOVED: f32 = 0.1;
/// Share of the energy of a hit that pushes each object, and its fastest speed in metres per second.
const PUSH: f32 = 0.1;
const FASTEST: f32 = 6.0;
/// The material that furniture sounds like when it lands.
const FURNITURE: &str = "wood";

/// One object in the finished house.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Furniture {
    /// The middle of its box.
    pub pose: Pose,
    pub half: Vector,
    /// Kilograms.
    pub mass: f32,
    /// The point in a wall or ceiling where it hangs. Other things stand on the floor.
    pub hangs: Option<Vector>,
}

impl Furniture {
    /// An upright box around `middle`, turned to the left by `yaw`.
    #[must_use]
    pub fn new(middle: [f32; 3], yaw: f32, half: [f32; 3], mass: f32) -> Self {
        let turn = Rotation::from_rotation_y(yaw);
        Self {
            pose: Pose::from_parts(middle.into(), turn),
            half: half.into(),
            mass,
            hangs: None,
        }
    }
}

pub(super) struct Object {
    pub(super) furniture: Furniture,
    pub(super) body: RigidBodyHandle,
    /// Pieces of floor below it, or the piece that it hangs on.
    holders: Vec<usize>,
    pub(super) stands: bool,
}

impl Collapse {
    /// Puts furniture into the finished houses. Objects that have no floor below them stay out, and
    /// stand still for ever.
    pub fn furnish(&mut self, all: &[Furniture]) {
        let materials = &self.structure.materials;
        self.furniture_material = materials.iter().position(|m| m.name == FURNITURE);
        for &furniture in all {
            let number = self.structure.pieces.len() + self.objects.len();
            let body = self.world.bodies.insert(
                RigidBodyBuilder::fixed()
                    .linear_damping(0.05)
                    .angular_damping(0.4),
            );
            let half = furniture.half;
            let shape = ColliderBuilder::cuboid(half.x, half.y, half.z)
                .position(furniture.pose)
                .mass(furniture.mass)
                .friction(0.6)
                .restitution(0.05)
                .user_data(number as u128)
                .active_events(ActiveEvents::CONTACT_FORCE_EVENTS)
                .contact_force_event_threshold(6.0 * furniture.mass);
            let bodies = &mut self.world.bodies;
            self.world.colliders.insert_with_parent(shape, body, bodies);
            self.before.push(Before {
                pose: Pose::IDENTITY,
                speed: 0.0,
                resting_place: Vector::ZERO,
                still: 0,
                age: 0,
                kick: KICK,
            });
            self.objects.push(Object {
                holders: furniture.hangs.map_or_else(
                    || self.floor_of(&furniture),
                    |at| self.standing_at(at).into_iter().collect(),
                ),
                furniture,
                body,
                stands: true,
            });
        }
    }

    /// The piece that a point in a wall or ceiling is in or closest to.
    fn standing_at(&self, at: Vector) -> Option<usize> {
        let gap = |i: usize| {
            let piece = &self.structure.pieces[i];
            let inside = piece.slab.pose.inverse_transform_point(at).abs();
            (inside - piece.half).max(Vector::ZERO).length()
        };
        (0..self.structure.pieces.len()).min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
    }

    fn floor_of(&self, object: &Furniture) -> Vec<usize> {
        let (at, half) = (object.pose.translation, object.half);
        let bottom = at.y - half.y;
        let reach = half.x.max(half.z);
        let below = |i: &usize| {
            let piece = &self.structure.pieces[*i];
            let way = piece.centre() - at;
            let top = piece.centre().y + piece.slab.thickness / 2.0;
            // Floors lie flat, so their thickness is their height.
            let flat = (piece.slab.pose.rotation * Vector::Z).y.abs() > 0.9;
            let wide = reach + piece.half.x.min(piece.half.y);
            flat && (top - bottom).abs() < NEAR && libm::hypotf(way.x, way.z) < wide
        };
        (0..self.structure.pieces.len()).filter(below).collect()
    }

    /// Lets furniture go when a part of what holds it has gone. It stays if the rest is enough.
    pub(super) fn tip_furniture(&mut self) {
        for object in &mut self.objects {
            let gone = |&i: &usize| self.pieces[i].body != self.base;
            if object.stands && object.holders.iter().any(gone) {
                object.stands = false;
                self.world.bodies[object.body].set_body_type(RigidBodyType::Dynamic, true);
            }
        }
    }

    /// Pushes the furniture near a hit.
    pub(super) fn shove_furniture(&mut self, at: Vector, direction: Vector, energy: f32) {
        let reach = SHOVED * libm::cbrtf(energy);
        for object in &mut self.objects {
            let body = &mut self.world.bodies[object.body];
            if !body.is_enabled() {
                continue;
            }
            let middle = body.position() * object.furniture.pose;
            let inside = middle.inverse_transform_point(at);
            let gap = (inside.abs() - object.furniture.half).max(Vector::ZERO);
            let near = 1.0 - gap.length() / reach;
            if near <= 0.0 {
                continue;
            }
            object.stands = false;
            loosen(body);
            let speed = (2.0 * PUSH * near * energy / object.furniture.mass)
                .sqrt()
                .min(FASTEST);
            let velocity = body.linvel() + direction * speed;
            body.set_linvel(velocity.clamp_length_max(MOST_SPEED), true);
            let before = &mut self.before[index(object.body)];
            before.kick = before.kick.max(KICK + speed);
            before.still = 0;
        }
    }

    /// Reports an object that lands. What falls on a standing one sets it free.
    pub(super) fn land_furniture(
        &mut self,
        object: usize,
        at: Vector,
        impulse: f32,
        by_moving: bool,
        events: &mut Vec<Event>,
    ) {
        let object = &mut self.objects[object];
        let mass = object.furniture.mass;
        let push = impulse - 2.0 * mass * GRAVITY * STEP;
        if by_moving && push > mass * LOOSEN {
            object.stands = false;
            loosen(&mut self.world.bodies[object.body]);
        }
        let speed = self.before[index(object.body)].speed;
        if push > mass * 0.3 && speed > LANDING_SPEED {
            events.push(Event::Impact {
                at,
                material: self.furniture_material.unwrap_or_default(),
                energy: (push * push / (2.0 * mass)).min(mass * speed * speed / 2.0),
            });
        }
    }

    /// Where the middle of an object is.
    pub fn furniture_pose(&self, object: usize) -> Pose {
        let object = &self.objects[object];
        *self.world.bodies[object.body].position() * object.furniture.pose
    }

    /// The same on the way from the step before (0) to the last step (1).
    pub fn furniture_pose_between(&self, object: usize, blend: f32) -> Pose {
        let Object {
            furniture, body, ..
        } = &self.objects[object];
        self.body_between(*body, blend) * furniture.pose
    }

    pub(super) fn is_standing_furniture(&self, body: RigidBodyHandle) -> bool {
        // All of it came into the world at once, so the bodies are numbered in a row.
        let first = self.objects.first().map_or(0, |o| index(o.body));
        let object = index(body).checked_sub(first);
        let object = object.and_then(|i| self.objects.get(i));
        object.is_some_and(|o| o.stands && o.body == body)
    }

    /// Takes an object out of the house and puts it anywhere. It touches nothing until
    /// [`Self::drop_furniture`].
    pub(crate) fn hold_furniture(&mut self, object: usize, pose: Pose) {
        let object = &mut self.objects[object];
        object.stands = false;
        let body = &mut self.world.bodies[object.body];
        if body.is_enabled() {
            body.set_body_type(RigidBodyType::KinematicPositionBased, false);
            body.set_enabled(false);
        }
        body.set_position(pose * object.furniture.pose.inverse(), false);
    }

    /// Lets go of an object, which falls or slides on by itself.
    pub(crate) fn drop_furniture(&mut self, object: usize, velocity: Vector) {
        let handle = self.objects[object].body;
        let body = &mut self.world.bodies[handle];
        body.set_enabled(true);
        body.set_body_type(RigidBodyType::Dynamic, true);
        body.set_linvel(velocity.clamp_length_max(MOST_SPEED), true);
        body.set_angvel(Vector::ZERO, true);
        let before = &mut self.before[index(handle)];
        before.kick = KICK + velocity.length();
        before.still = 0;
    }

    pub(crate) fn holds_furniture(&self, object: usize) -> bool {
        !self.world.bodies[self.objects[object].body].is_enabled()
    }

    /// Whether an object is a lamp or a picture that still hangs in its place.
    pub(super) fn hangs_still(&self, object: usize) -> bool {
        let object = &self.objects[object];
        object.stands && object.furniture.hangs.is_some()
    }

    /// The object whose middle is closest to a place, up to `reach` metres away. What somebody holds
    /// does not count, and neither do lamps and pictures in their place.
    pub(crate) fn furniture_near(&self, at: Vector, reach: f32) -> Option<usize> {
        let free = |i: &usize| !self.holds_furniture(*i) && !self.hangs_still(*i);
        let free = (0..self.objects.len()).filter(free);
        let far = free.map(|i| (i, self.furniture_pose(i).translation.distance(at)));
        far.filter(|(_, far)| *far <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// The furniture as it stood at the start.
    pub fn furniture(&self) -> impl ExactSizeIterator<Item = Furniture> + '_ {
        self.objects.iter().map(|o| o.furniture)
    }
}
