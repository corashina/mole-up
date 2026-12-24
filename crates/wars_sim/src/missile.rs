//! Things that fly over the fence.

use std::f32::consts::TAU;

use rapier3d::math::{Rotation, Vector};
use wars_core::{GRAVITY, Owner, Parcel, Who};

use crate::{
    Blow, Board, Event, STEP, Soil,
    collapse::Collapse,
    people::{Target, thrown_by},
    random::random,
};

/// A thing that lies still disappears after this many seconds.
const LIES: f32 = 2.5;
/// Slower things come to rest, and hits below the second speed do nothing, in metres per second.
const RESTS: f32 = 0.9;
const HARMLESS: f32 = 3.0;
/// Nothing flies for longer, in seconds.
const LONGEST: f32 = 12.0;
/// It cannot hit the person who threw it for this long.
const LEAVES_HAND: f32 = 0.3;
/// Speed that is left after going through something, and after bouncing off.
const THROUGH: f32 = 0.55;
const SLIDES: f32 = 0.65;
const BOUNCES: f32 = 0.3;
/// The same for a shield, which is soft.
const OFF_BOARD: f32 = 0.2;
/// Things heavier than this plough through a shield, in kilograms.
const PLOUGHS: f32 = 80.0;

/// Share of the speed that the shards of a gnome keep.
const SHATTERED: f32 = 0.8;
/// Things that a leaf blower turns around fly at least this fast, in metres per second.
const BLOWN: f32 = 13.0;

/// Furniture that flies against a wall or the lawn loses this share of its own energy.
const WALL_HURTS: f32 = 0.45;
const LAWN_HURTS: f32 = 0.2;

mod roll;

/// Everything that can fly. A new one needs its numbers here and a model.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum MissileKind {
    Rock,
    /// From the catapult.
    Stone,
    Piano,
    Bathtub,
    /// From the cannon.
    Potato,
    /// Thrown by hand. It breaks into [`MissileKind::Shard`]s.
    Gnome,
    Shard,
    /// Rolls on where other things come to rest.
    BowlingBall,
    /// From the giant slingshot.
    FlowerPot,
    /// These three steer themselves, so they only come as [`crate::Strike`]s.
    FryingPan,
    Rocket,
    Mower,
    TennisBall,
    /// A piece of furniture from one of the houses. See [`crate::Sim::furniture`].
    Furniture(Parcel),
}

impl MissileKind {
    /// Metres. The hole it fits through is twice as wide.
    #[must_use]
    pub fn radius(self) -> f32 {
        match self {
            Self::Rock => 0.11,
            Self::Stone => 0.26,
            Self::Piano => 0.7,
            Self::Bathtub => 0.55,
            Self::Potato => 0.09,
            Self::Gnome => 0.14,
            Self::Shard => 0.06,
            Self::BowlingBall => 0.12,
            Self::FlowerPot => 0.2,
            Self::FryingPan => 0.16,
            Self::Rocket => 0.08,
            Self::Mower => 0.3,
            Self::TennisBall => 0.05,
            Self::Furniture(parcel) => f32::from(parcel.radius) / 100.0,
        }
    }

    /// Kilograms. With the speed, it says how hard it hits.
    #[must_use]
    pub fn mass(self) -> f32 {
        match self {
            Self::Rock => 3.0,
            Self::Stone => 50.0,
            Self::Piano => 220.0,
            Self::Bathtub => 90.0,
            Self::Potato => 1.4,
            Self::Gnome => 4.0,
            Self::Shard => 1.6,
            Self::BowlingBall => 28.0,
            Self::FlowerPot => 13.0,
            Self::FryingPan => 7.0,
            Self::Rocket => 1.5,
            Self::Mower => 100.0,
            Self::TennisBall => 0.06,
            Self::Furniture(parcel) => f32::from(parcel.kilograms),
        }
    }

    /// How far around the place where it lands it throws people into the air, in metres, and how
    /// hard. None for things that only hit what they touch.
    #[must_use]
    pub(crate) fn shock(self) -> Option<(f32, f32)> {
        match self {
            Self::Piano | Self::Bathtub => Some((3.0, 1.0)),
            Self::Stone => Some((1.8, 0.6)),
            Self::Rocket => Some((1.5, 0.5)),
            Self::Furniture(parcel) if parcel.kilograms >= 60 => Some((1.8, 0.6)),
            _ => None,
        }
    }

    /// Whether a leaf blower can turn it around.
    #[must_use]
    pub fn is_light(self) -> bool {
        self.mass() < 5.0
    }
}

/// How something starts to fly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Missile {
    pub kind: MissileKind,
    /// Who sent it.
    pub owner: Owner,
    pub at: Vector,
    pub velocity: Vector,
}

/// A blow of something that finds its own way, such as a lawnmower. The caller moves it, and the
/// simulation only breaks what it runs into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub kind: MissileKind,
    pub owner: Owner,
    /// Where it touches the wall, or the lawn.
    pub at: Vector,
    /// Which way it goes and how fast.
    pub velocity: Vector,
}

/// A missile on its way, or lying where it ended.
#[derive(Clone, Copy, Debug)]
pub struct Flying {
    /// Differs for each one in a fight, for example to choose a shape for a rock.
    pub id: u32,
    pub missile: Missile,
    /// Seconds until it disappears, once it lies still.
    pub lies: Option<f32>,
    /// Lies on the lawn or on a floor and goes on along it.
    rolls: bool,
    /// Broke into shards in the last step. They fly on along this way.
    shatters: Option<Vector>,
    age: f32,
    /// Turn to the right of whoever sent it.
    facing: f32,
    before: Vector,
    /// The shield that it went through last.
    passed: Option<u32>,
}

impl Flying {
    pub(crate) fn new(id: u32, missile: Missile) -> Self {
        Self {
            id,
            missile,
            lies: None,
            rolls: false,
            shatters: None,
            age: 0.0,
            facing: libm::atan2f(missile.velocity.x, -missile.velocity.z),
            before: missile.at,
            passed: None,
        }
    }

    /// Where it is, `blend` of the way from the step before to the last one.
    #[must_use]
    pub fn at_between(&self, blend: f32) -> Vector {
        self.before.lerp(self.missile.at, blend)
    }

    /// How it is turned, for drawing.
    #[must_use]
    pub fn rotation(&self) -> Rotation {
        let flown = self.age.min(LONGEST);
        // Big things turn slowly.
        let speed = 0.9 / self.missile.kind.radius().sqrt();
        let axis = Vector::new(1.0, 0.3, libm::sinf(self.id as f32)).normalize();
        // Furniture leaves the way somebody held it.
        if matches!(self.missile.kind, MissileKind::Furniture(_)) {
            let yaw = Rotation::from_rotation_y(-self.facing);
            return Rotation::from_axis_angle(axis, flown * speed) * yaw;
        }
        Rotation::from_axis_angle(axis, self.id as f32 + flown * speed)
    }

    pub(crate) fn is_over(&self) -> bool {
        let rests = self.lies.is_some_and(|left| left <= 0.0);
        rests || self.shatters.is_some() || self.age > LONGEST
    }

    /// Pieces of a thing that broke in the last step.
    pub(crate) fn shards(&self) -> impl Iterator<Item = Missile> + '_ {
        const SHARDS: i32 = 6;
        let out = self.shatters.into_iter();
        out.flat_map(move |way| {
            (0..SHARDS).map(move |i| {
                // Around the way it flew, so that they land beside each other.
                let turn = (i as f32 + random(self.id as i32, i, 0)) * TAU / SHARDS as f32;
                let (sin, cos) = libm::sincosf(turn);
                let side = way.cross(Vector::Y).normalize_or(Vector::X);
                let up = side.cross(way).normalize_or(Vector::Y);
                let wide = way.length() * (0.25 + 0.35 * random(self.id as i32, i, 1));
                Missile {
                    kind: MissileKind::Shard,
                    owner: self.missile.owner,
                    at: self.missile.at,
                    velocity: way + (side * cos + up * sin) * wide,
                }
            })
        })
    }

    /// The leaf blower of `owner` sends it along `direction`.
    pub(crate) fn blow(&mut self, owner: Owner, direction: Vector) {
        let speed = self.missile.velocity.length().max(BLOWN);
        self.missile.velocity = (direction + Vector::Y * 0.35).normalize() * speed;
        self.missile.owner = owner;
        self.age = 0.0;
    }

    /// Flies for one step. Returns which of these people it hit, and how.
    pub(crate) fn step(
        &mut self,
        people: &[Target],
        boards: &[Board],
        soil: &Soil,
        house: &mut Collapse,
        events: &mut Vec<Event>,
    ) -> Option<(Who, Blow)> {
        self.before = self.missile.at;
        if let Some(left) = &mut self.lies {
            *left -= STEP;
            return None;
        }
        self.age += STEP;
        if self.rolls {
            return self.roll(people, soil, house, events);
        }
        let Missile {
            kind,
            owner,
            at,
            velocity,
        } = self.missile;
        let way = velocity * STEP - Vector::Y * (GRAVITY * STEP * STEP / 2.0);
        let velocity = velocity - Vector::Y * (GRAVITY * STEP);
        self.missile.velocity = velocity;

        let hit = self.meets(people, at + way, velocity);
        if hit.is_some() && velocity.length() > HARMLESS {
            self.missile.velocity = -velocity * 0.15;
            if kind == MissileKind::Gnome {
                self.shatters = Some(velocity * 0.5);
            }
            return hit;
        }

        let wall = house.sweep(at, way, kind.radius());
        let board = boards
            .iter()
            .filter(|board| board.owner != owner && self.passed != Some(board.id))
            .filter_map(|board| Some((board.id, board.meet(at, way, kind.radius())?)))
            .min_by(|a, b| a.1.0.total_cmp(&b.1.0))
            .filter(|(_, (share, _))| wall.is_none_or(|wall| *share < wall.share));
        if let Some((board, (share, out))) = board {
            self.meet_board(board, at + way * share, out, events);
            return None;
        }
        let end = at + way * wall.map_or(1.0, |wall| wall.share);
        let lowest = end - Vector::Y * kind.radius();
        let (normal, piece) = if soil.sample(lowest) > 0.0 {
            (soil.normal(lowest), None)
        } else if let Some(wall) = wall {
            (wall.normal, Some(wall.piece))
        } else {
            self.missile.at = end;
            return None;
        };
        self.missile.at = end;
        if piece.is_none() {
            // Out of the lawn, so that the next step starts in the air.
            let floor = soil.floor_below(end + Vector::Y);
            self.missile.at.y = end.y.max(floor + kind.radius());
        }
        let speed = velocity.length();
        if kind == MissileKind::BowlingBall && normal.y > 0.7 {
            self.land(velocity, piece, house, events);
            return None;
        }
        let mut gave_way = false;
        if speed > HARMLESS {
            let blow = Strike {
                kind,
                owner,
                // Skin of the thing, where it touches.
                at: end - normal * kind.radius(),
                velocity,
            };
            gave_way = strike(&blow, piece, house, events);
            if kind == MissileKind::Gnome {
                // Shards leave the lawn upwards, and follow the gnome into a wall.
                let into = velocity.dot(normal).min(0.0);
                let back = if piece.is_some() { 0.0 } else { 1.6 };
                self.shatters = Some((velocity - normal * into * back) * SHATTERED);
                return None;
            }
        }
        if gave_way {
            self.missile.velocity = velocity * THROUGH;
        } else {
            let into = velocity.dot(normal).min(0.0);
            let along = velocity - normal * into;
            self.missile.velocity = along * SLIDES - normal * into * BOUNCES;
            if matches!(kind, MissileKind::Furniture(_)) {
                // From here on it tumbles like everything else in the house.
                self.lies = Some(0.0);
            } else if self.missile.velocity.length() < RESTS && normal.y > 0.5 {
                self.lies = Some(LIES);
            }
        }
        None
    }

    /// Bounces off a shield at `at`, or ploughs through it. `out` points out of the shield.
    fn meet_board(&mut self, board: u32, at: Vector, out: Vector, events: &mut Vec<Event>) {
        let Missile {
            kind,
            owner,
            velocity,
            ..
        } = self.missile;
        if velocity.length() > HARMLESS {
            events.push(Event::Stopped {
                board,
                kind,
                owner,
                at,
                energy: kind.mass() * velocity.length_squared() / 2.0,
            });
        }
        self.missile.at = at;
        self.missile.velocity = if kind.mass() > PLOUGHS {
            self.passed = Some(board);
            velocity * THROUGH
        } else {
            let into = velocity.dot(out).min(0.0);
            (velocity - out * into * 2.0) * OFF_BOARD
        };
    }
}

impl Flying {
    /// Who is in its way at `at`, and how it throws them.
    fn meets(&self, people: &[Target], at: Vector, velocity: Vector) -> Option<(Who, Blow)> {
        let kind = self.missile.kind;
        people.iter().find_map(|target| {
            let own = target.who.side() == self.missile.owner && self.age < LEAVES_HAND;
            let middle = target.shape.touched(at, kind.radius()).filter(|_| !own)?;
            Some((target.who, thrown_by(kind.mass(), velocity, at, middle)))
        })
    }
}

/// Breaks a house where something runs into it, and reports it. `piece` is what it touches, if that
/// is not the lawn. Returns whether the piece gave way.
pub(crate) fn strike(
    blow: &Strike,
    piece: Option<usize>,
    house: &mut Collapse,
    events: &mut Vec<Event>,
) -> bool {
    let speed = blow.velocity.length();
    let direction = blow.velocity.normalize_or(-Vector::Y);
    let energy = blow.kind.mass() * speed * speed / 2.0;
    events.push(Event::Hit {
        kind: blow.kind,
        owner: blow.owner,
        at: blow.at,
        direction,
        energy,
        material: piece.map(|piece| house.structure.pieces[piece].material),
    });
    if let MissileKind::Furniture(parcel) = blow.kind {
        let share = if piece.is_some() {
            WALL_HURTS
        } else {
            LAWN_HURTS
        };
        house.wear_furniture(parcel.object.into(), energy * share, events);
    }
    piece.is_some() && house.hit(blow.at, direction, energy, events)
}
