//! Things that fly over the fence.

use mole_core::{GRAVITY, Owner, Parcel};
use rapier3d::math::{Rotation, Vector};

use crate::{Board, Event, STEP, Soil, collapse::Collapse, person};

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
            Self::Potato => 1.0,
            Self::TennisBall => 0.06,
            Self::Furniture(parcel) => f32::from(parcel.kilograms),
        }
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

/// A missile on its way, or lying where it ended.
#[derive(Clone, Copy, Debug)]
pub struct Flying {
    /// Differs for each one in a fight, for example to choose a shape for a rock.
    pub id: u32,
    pub missile: Missile,
    /// Seconds until it disappears, once it lies still.
    pub lies: Option<f32>,
    age: f32,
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
            age: 0.0,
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
        // Furniture leaves upright, the way somebody held it.
        let begin = match self.missile.kind {
            MissileKind::Furniture(_) => 0.0,
            _ => self.id as f32,
        };
        Rotation::from_axis_angle(axis, begin + flown * speed)
    }

    pub(crate) fn is_over(&self) -> bool {
        self.lies.is_some_and(|left| left <= 0.0) || self.age > LONGEST
    }

    /// Flies for one step. `people` are the feet of you and the neighbour. Returns who was hit.
    pub(crate) fn step(
        &mut self,
        people: [Option<Vector>; 2],
        boards: &[Board],
        soil: &Soil,
        house: &mut Collapse,
        events: &mut Vec<Event>,
    ) -> Option<Owner> {
        self.before = self.missile.at;
        if let Some(left) = &mut self.lies {
            *left -= STEP;
            return None;
        }
        self.age += STEP;
        let Missile {
            kind,
            owner,
            at,
            velocity,
        } = self.missile;
        let way = velocity * STEP - Vector::Y * (GRAVITY * STEP * STEP / 2.0);
        let velocity = velocity - Vector::Y * (GRAVITY * STEP);
        self.missile.velocity = velocity;

        let person = Owner::BOTH.into_iter().find(|who| {
            let own = *who == owner && self.age < LEAVES_HAND;
            let feet = people[who.index()].filter(|_| !own);
            feet.is_some_and(|feet| reaches(feet, at + way, kind.radius()))
        });
        if person.is_some() && velocity.length() > HARMLESS {
            self.missile.velocity = -velocity * 0.15;
            return person;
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
        let mut gave_way = false;
        if speed > HARMLESS {
            let direction = velocity / speed;
            let energy = kind.mass() * speed * speed / 2.0;
            // Skin of the thing, where it touches.
            let touch = end - normal * kind.radius();
            events.push(Event::Hit {
                kind,
                owner,
                at: touch,
                direction,
                energy,
                material: piece.map(|piece| house.structure.pieces[piece].material),
            });
            if piece.is_some() {
                gave_way = house.hit(touch, direction, energy, events);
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

/// Whether a ball touches somebody who stands at `feet`.
fn reaches(feet: Vector, ball: Vector, radius: f32) -> bool {
    let height = (ball.y - feet.y).clamp(person::RADIUS, person::HEIGHT - person::RADIUS);
    (feet + Vector::Y * height).distance(ball) < person::RADIUS + radius
}
