//! Furniture, lamps and pictures. Each object is one box that stays in its place until its floor, wall
//! or ceiling goes, and then falls by itself. It takes a lot to break it, and what is left then is of no
//! use to anybody. It is not part of the house: it holds nothing up and does not count as damage.

use std::f32::consts::FRAC_PI_2;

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
/// Joules until an object breaks, for the smallest one and more for each kilogram. A fridge stands one
/// stone of a catapult, and not two.
const HEALTH: f32 = 800.0;
const TOUGH: f32 = 120.0;
/// Things in a room lose this share of the energy of a hit beside them, and of their own when they
/// land. Hits count with no more than this many joules, as they do for walls.
const HURTS: f32 = 0.8;
const LANDS: f32 = 0.4;
const MOST: f32 = 12_000.0;
/// A broken object keeps this share of its size, and takes so many seconds to get there.
const WRECK: f32 = 0.45;
const SHRINKS: f32 = 0.5;
/// Pieces that fly out of a broken object, for the dust.
const SPLINTERS: u32 = 4;
/// Half of the least thickness that things have for somebody who looks at them, in metres.
const THIN: f32 = 0.12;
/// Things taller than this lie on their side in somebody's arms, in metres.
const TALL: f32 = 1.0;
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
    /// What people call it, such as "fridge".
    pub name: &'static str,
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
            name: "thing",
        }
    }

    /// How it is turned while somebody holds it who looks along -Z. The long side goes from left to
    /// right, and tall things lie on their side with the thinnest side up, so that people can look
    /// over them.
    #[must_use]
    pub fn in_arms(&self) -> Rotation {
        let half = self.half;
        if half.y * 2.0 <= TALL {
            let turn = if half.z > half.x { FRAC_PI_2 } else { 0.0 };
            return Rotation::from_rotation_y(turn);
        }
        let mut axes = [Vector::X, Vector::Y, Vector::Z];
        axes.sort_by(|a, b| b.dot(half).total_cmp(&a.dot(half)));
        let [long, _, thin] = axes;
        // The rows say which side of the object points right, up and back.
        Rotation::from_mat3(&Matrix::from_cols(long, thin, long.cross(thin)).transpose())
    }

    /// Half its height in somebody's arms.
    #[must_use]
    pub fn flat(&self) -> f32 {
        (self.in_arms() * self.half).y.abs()
    }
}

pub(super) struct Object {
    pub(super) furniture: Furniture,
    pub(super) body: RigidBodyHandle,
    /// Pieces of floor below it, or the piece that it hangs on.
    holders: Vec<usize>,
    pub(super) stands: bool,
    /// Joules until it breaks. It is a wreck at 0.
    health: f32,
    /// Share of its full size that it shows.
    size: f32,
}

impl Object {
    fn wreck(&self) -> bool {
        self.health <= 0.0
    }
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
                health: HEALTH + TOUGH * furniture.mass,
                size: 1.0,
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

    /// Pushes the furniture near a hit, and breaks it if that was too much.
    pub(super) fn shove_furniture(
        &mut self,
        at: Vector,
        direction: Vector,
        energy: f32,
        events: &mut Vec<Event>,
    ) {
        let reach = SHOVED * libm::cbrtf(energy);
        let useful = energy / (1.0 + energy / MOST);
        let mut hurt = Vec::new();
        for (i, object) in self.objects.iter_mut().enumerate() {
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
            hurt.push((i, HURTS * near * useful));
        }
        for (object, joules) in hurt {
            self.wear_furniture(object, joules, events);
        }
    }

    /// Takes `joules` off what an object can stand. When nothing is left, it becomes a small wreck
    /// that nobody can use.
    pub(crate) fn wear_furniture(&mut self, object: usize, joules: f32, events: &mut Vec<Event>) {
        let object = &mut self.objects[object];
        if object.wreck() {
            return;
        }
        object.health -= joules;
        if !object.wreck() {
            return;
        }
        object.stands = false;
        let body = &mut self.world.bodies[object.body];
        events.push(Event::Crumbled {
            at: (body.position() * object.furniture.pose).translation,
            material: self.furniture_material.unwrap_or_default(),
            count: SPLINTERS,
        });
        let collider = body.colliders()[0];
        if body.is_enabled() {
            loosen(body);
        }
        let half = object.furniture.half * WRECK;
        let mass = object.furniture.mass * WRECK;
        let collider = &mut self.world.colliders[collider];
        collider.set_shape(SharedShape::cuboid(half.x, half.y, half.z));
        collider.set_mass(mass);
        collider.set_contact_force_event_threshold(6.0 * mass);
    }

    /// Lets the wrecks of furniture shrink for the eye.
    pub(super) fn shrink_wrecks(&mut self) {
        for object in &mut self.objects {
            if object.wreck() && object.size > WRECK {
                let step = (1.0 - WRECK) * STEP / SHRINKS;
                object.size = (object.size - step).max(WRECK);
            }
        }
    }

    /// Whether an object is broken, so that nobody can use it.
    pub(crate) fn furniture_broken(&self, object: usize) -> bool {
        self.objects[object].wreck()
    }

    /// How large an object looks, as a share of its full size.
    pub(crate) fn furniture_size(&self, object: usize) -> f32 {
        self.objects[object].size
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
        let number = object;
        let object = &mut self.objects[object];
        let mass = object.furniture.mass;
        let push = impulse - 2.0 * mass * GRAVITY * STEP;
        if by_moving && push > mass * LOOSEN {
            object.stands = false;
            loosen(&mut self.world.bodies[object.body]);
        }
        let speed = self.before[index(object.body)].speed;
        if push > mass * 0.3 && speed > LANDING_SPEED {
            let energy = (push * push / (2.0 * mass)).min(mass * speed * speed / 2.0);
            events.push(Event::Impact {
                at,
                material: self.furniture_material.unwrap_or_default(),
                energy,
            });
            self.wear_furniture(number, energy * LANDS, events);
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

    /// Takes an object out of the house and puts it anywhere. `turn` is how the arms that hold it
    /// are turned. It touches nothing until [`Self::drop_furniture`].
    pub(crate) fn hold_furniture(&mut self, object: usize, at: Vector, turn: Rotation) {
        let object = &mut self.objects[object];
        let pose = Pose::from_parts(at, turn * object.furniture.in_arms());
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
    /// or broke does not count, and neither do lamps and pictures in their place.
    pub(crate) fn furniture_near(&self, at: Vector, reach: f32) -> Option<usize> {
        let free = |i: &usize| self.usable(*i) && !self.hangs_still(*i);
        let free = (0..self.objects.len()).filter(free);
        let far = free.map(|i| (i, self.furniture_pose(i).translation.distance(at)));
        far.filter(|(_, far)| *far <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Whether somebody could take an object: it is whole, and nobody else has it.
    pub(crate) fn usable(&self, object: usize) -> bool {
        !self.holds_furniture(object) && !self.furniture_broken(object)
    }

    /// The first usable object that a straight look meets, and how far away it is. `direction` has
    /// length 1. Thin things count as a little thicker. Walls do not matter.
    pub(crate) fn furniture_ahead(
        &self,
        from: Vector,
        direction: Vector,
        reach: f32,
    ) -> Option<(usize, f32)> {
        let usable = (0..self.objects.len()).filter(|&i| self.usable(i));
        let far = usable.filter_map(|i| {
            let pose = self.furniture_pose(i);
            let half = self.objects[i].furniture.half.max(Vector::splat(THIN));
            let from = pose.inverse_transform_point(from);
            let far = into_box(from, pose.rotation.inverse() * direction, half)?;
            (far <= reach).then_some((i, far))
        });
        far.min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The furniture as it stood at the start.
    pub fn furniture(&self) -> impl ExactSizeIterator<Item = Furniture> + '_ {
        self.objects.iter().map(|o| o.furniture)
    }
}

/// How far a straight way goes until it meets a box around the origin. 0 from inside.
fn into_box(from: Vector, direction: Vector, half: Vector) -> Option<f32> {
    // Divides by zero on purpose: a way along a side meets it nowhere.
    let ends = [(-half - from) / direction, (half - from) / direction];
    let near = ends[0].min(ends[1]).max_element().max(0.0);
    let far = ends[0].max(ends[1]).min_element();
    (near <= far).then_some(near)
}
