//! How you walk in your garden and your house.

use rapier3d::math::Vector;
use wars_core::GRAVITY;

use crate::{STEP, Soil, collapse::Collapse};

/// Radius and height of a person in metres. Doors must be wider and higher.
pub const RADIUS: f32 = 0.28;
pub const HEIGHT: f32 = 1.75;
const EYE_HEIGHT: f32 = 1.6;
/// Height of the eyes after being knocked over.
const SITTING: f32 = 0.7;
const WALK_SPEED: f32 = 4.4;
/// Speed at the start of a jump. It reaches 0.9 m.
const JUMP: f32 = 4.45;
/// People walk up anything lower than this without a jump.
const STEP_UP: f32 = 0.45;
/// How fast they go up and down steps, in metres per second.
const CLIMB: f32 = 4.0;
/// Share of the wanted speed gained in each step, on the ground and in the air.
const GRIP: f32 = 0.22;
const AIR_GRIP: f32 = 0.06;
/// How close to the fence they can come.
const FENCE: f32 = 0.4;
/// The same for the fences at the sides and behind the house, which stand 0.35 m from the edge of the
/// plot.
const EDGE: f32 = 0.35 + FENCE;
/// Somebody who is held back for this many seconds, in this many of four directions, and stays within
/// this many metres is stuck.
const STUCK_SECONDS: f32 = 3.0;
const STUCK_WAYS: usize = 3;
const STUCK_REACH: f32 = 0.7;
/// Whoever gets less far than this share of the way they want to go is held back.
const HELD_BACK: f32 = 0.5;
/// The body is three balls. The lowest one starts above the highest step.
const BODY: [f32; 3] = [STEP_UP + RADIUS, 1.1, HEIGHT - RADIUS];

/// What you want to do in one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// -1 to 1.
    pub forward: f32,
    /// -1 to 1.
    pub right: f32,
    /// Turn to the right, in radians. At 0 you look along -Z, at the other house.
    pub yaw: f32,
    /// Look up, in radians.
    pub pitch: f32,
    pub jump: bool,
}

impl Intent {
    /// Direction of the look.
    #[must_use]
    pub fn look(&self) -> Vector {
        let (sin, cos) = libm::sincosf(self.yaw);
        Vector::new(
            sin * libm::cosf(self.pitch),
            libm::sinf(self.pitch),
            -cos * libm::cosf(self.pitch),
        )
    }
}

/// Whether a straight line from one point to another touches somebody who stands at `feet`.
pub(crate) fn on_line(feet: Vector, from: Vector, to: Vector) -> bool {
    let way = (to - from).with_y(0.0);
    let share = (feet - from).dot(way) / way.length_squared().max(1e-6);
    let near = from.lerp(to, share.clamp(0.0, 1.0));
    let beside = (near - feet).with_y(0.0).length();
    beside < RADIUS && (feet.y..feet.y + HEIGHT).contains(&near.y)
}

/// Steps that led nowhere.
#[derive(Clone, Copy, Debug)]
struct Tries {
    /// Where the feet were when they began.
    from: Vector,
    /// Where they were in the step before.
    last: Vector,
    seconds: f32,
    /// Left, right, to the fence and away from it.
    ways: [bool; 4],
}

impl Tries {
    fn new(from: Vector) -> Self {
        Self {
            from,
            last: from,
            seconds: 0.0,
            ways: [false; 4],
        }
    }

    fn step(&mut self, feet: Vector, wanted: Vector) {
        // Only the way across the ground counts, because a trapped person also jumps.
        if (feet - self.from).with_y(0.0).length() > STUCK_REACH {
            *self = Self::new(feet);
        }
        let got = feet - self.last;
        self.last = feet;
        // Small steps on a free lawn also stay near one place, but they get as far as they should.
        if got.dot(wanted) < wanted.length_squared() * STEP * HELD_BACK {
            self.seconds += STEP;
            let aside = wanted.x.abs() > wanted.z.abs();
            let way = if aside {
                usize::from(wanted.x > 0.0)
            } else {
                2 + usize::from(wanted.z > 0.0)
            };
            self.ways[way] = true;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Person {
    /// Between the soles of the shoes.
    pub feet: Vector,
    pub velocity: Vector,
    pub grounded: bool,
    eye: f32,
    /// Feet and height of the eyes in the step before.
    before: (Vector, f32),
    tries: Tries,
}

impl Person {
    pub(crate) fn new(feet: Vector) -> Self {
        Self {
            feet,
            velocity: Vector::ZERO,
            grounded: true,
            eye: EYE_HEIGHT,
            before: (feet, EYE_HEIGHT),
            tries: Tries::new(feet),
        }
    }

    /// Whether you have tried to walk away in several directions and could not. Rubble can do that.
    #[must_use]
    pub fn stuck(&self) -> bool {
        let ways = self.tries.ways.iter().filter(|tried| **tried).count();
        self.tries.seconds > STUCK_SECONDS && ways >= STUCK_WAYS
    }

    /// Where you look from.
    #[must_use]
    pub fn eye(&self) -> Vector {
        self.feet + Vector::Y * self.eye
    }

    /// Like [`Person::eye`], but `blend` of the way from the step before to the last one.
    #[must_use]
    pub fn eye_between(&self, blend: f32) -> Vector {
        let (feet, eye) = self.before;
        let before = feet + Vector::Y * eye;
        before.lerp(self.eye(), blend)
    }

    /// Moves on by one step. Returns whether something heavy fell on this person.
    pub(crate) fn walk(
        &mut self,
        intent: &Intent,
        down: bool,
        soil: &Soil,
        house: &mut Collapse,
    ) -> bool {
        self.before = (self.feet, self.eye);
        let height = if down { SITTING } else { EYE_HEIGHT };
        self.eye += (height - self.eye) * 0.12;

        let (sin, cos) = libm::sincosf(intent.yaw);
        let wanted = Vector::new(sin, 0.0, -cos) * intent.forward
            + Vector::new(cos, 0.0, sin) * intent.right;
        let wanted = if down {
            Vector::ZERO
        } else {
            wanted.clamp_length_max(1.0) * WALK_SPEED
        };
        let grip = if self.grounded { GRIP } else { AIR_GRIP };
        self.velocity.x += (wanted.x - self.velocity.x) * grip;
        self.velocity.z += (wanted.z - self.velocity.z) * grip;
        self.velocity.y -= GRAVITY * STEP;
        let jumps = intent.jump && self.grounded && !down;
        if jumps {
            self.velocity.y = JUMP;
        }
        self.feet += self.velocity * STEP;

        let hit = self.leave_walls(house);
        let (low, high) = soil.bounds();
        self.feet.x = self.feet.x.clamp(low.x + EDGE, high.x - EDGE);
        self.feet.z = self.feet.z.clamp(FENCE, high.z - EDGE);
        self.find_ground(jumps, soil, house);
        self.tries.step(self.feet, wanted);
        hit
    }

    fn leave_walls(&mut self, house: &mut Collapse) -> bool {
        let mut hit = false;
        for _ in 0..3 {
            let mut moved = false;
            for height in BODY {
                let touch = house.push_person(self.feet + Vector::Y * height, RADIUS);
                hit |= touch.fell_on;
                // Feet stand on what is below. The body only gives way sideways.
                let push = Vector::new(touch.push.x, 0.0, touch.push.z);
                if push.length() < 1e-4 || touch.push.y > push.length() * 2.0 {
                    continue;
                }
                self.feet += push;
                let away = push.normalize();
                self.velocity -= away * self.velocity.dot(away).min(0.0);
                moved = true;
            }
            if !moved {
                break;
            }
        }
        if self.velocity.y > 0.0 && house.ceiling_above(self.feet + Vector::Y, HEIGHT - 1.0) {
            self.velocity.y = 0.0;
        }
        hit
    }

    fn find_ground(&mut self, jumps: bool, soil: &Soil, house: &Collapse) {
        // Looks from above the lawn, so that nobody gets stuck in a hole: they climb out of it.
        let mut ground = soil.floor_below(Vector::new(self.feet.x, 0.2, self.feet.z));
        let near = RADIUS * 0.6;
        for (x, z) in [
            (0.0, 0.0),
            (near, 0.0),
            (-near, 0.0),
            (0.0, near),
            (0.0, -near),
        ] {
            let from = self.feet + Vector::new(x, STEP_UP, z);
            if let Some(floor) = house.floor_below(from, STEP_UP * 2.0) {
                ground = ground.max(floor);
            }
        }
        let above = self.feet.y - ground;
        // Going down stairs, the feet stay on the steps.
        let on_steps = self.grounded && !jumps && above < STEP_UP * 0.7;
        self.grounded = !jumps && (above <= 0.0 || on_steps);
        if self.grounded {
            let way = (-above).clamp(-CLIMB * STEP, CLIMB * STEP);
            self.feet.y += way;
            self.velocity.y = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tries to walk each of these ways for some seconds, and gets `speed` metres far in each.
    fn tries(ways: &[Vector], seconds: f32, speed: f32) -> Person {
        let mut person = Person::new(Vector::ZERO);
        for way in ways {
            for _ in 0..(seconds / STEP) as usize {
                person.feet += *way * speed * STEP;
                person.tries.step(person.feet, *way);
            }
        }
        person
    }

    #[test]
    fn whoever_gets_nowhere_in_any_direction_is_stuck() {
        let round = [Vector::X, Vector::Z, -Vector::X, -Vector::Z];
        assert!(tries(&round, 1.0, 0.1).stuck());
        assert!(!tries(&round, 1.0, 4.0).stuck(), "they walk in a circle");
        assert!(!tries(&round, 0.3, 0.1).stuck(), "they only just began");
        let wall = [Vector::X];
        assert!(!tries(&wall, 9.0, 0.0).stuck(), "they only push a wall");
    }

    #[test]
    fn small_steps_on_a_free_lawn_are_no_reason_for_help() {
        let round = [Vector::X, Vector::Z, -Vector::X, -Vector::Z].repeat(6);
        assert!(!tries(&round, 0.3, 1.0).stuck());
    }

    #[test]
    fn jumping_on_the_spot_is_not_getting_away() {
        let mut person = Person::new(Vector::ZERO);
        for step in 0..(6.0 / STEP) as usize {
            let way = [Vector::X, Vector::Z, -Vector::X][step / 20 % 3];
            let height = (step % 40) as f32 / 40.0;
            person.tries.step(Vector::Y * height, way);
        }
        assert!(person.stuck());
    }

    #[test]
    fn getting_away_ends_it() {
        let round = [Vector::X, Vector::Z, -Vector::X, -Vector::Z];
        let mut person = tries(&round, 1.0, 0.1);
        person.tries.step(Vector::X * 2.0, Vector::X);
        assert!(!person.stuck());
    }
}
