//! How things fly, and how to hit a place with them. Nothing here is random.

use glam::Vec3;
use mole_core::GRAVITY;

use crate::{
    catapult,
    intent::direction,
    tools::{Rock, World},
};

/// Something to aim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Rocks,
    Catapult,
    Phone,
}

/// How to point a weapon, and for how long to keep the fire button down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    pub yaw: f32,
    pub pitch: f32,
    /// Seconds, so `hold / STEP` steps, but at least one.
    pub hold: f32,
}

/// How to reach `target`, or `None` when it is too far or too near. `from` is the eye, or
/// [`crate::Catapult::muzzle`]. What stands in the way does not count: ask [`landing`].
#[must_use]
pub fn aim(weapon: Weapon, from: Vec3, target: Vec3) -> Option<Aim> {
    let way = target - from;
    let far = libm::hypotf(way.x, way.z);
    let yaw = libm::atan2f(way.x, -way.z);
    match weapon {
        Weapon::Phone => Some(Aim {
            yaw,
            pitch: libm::atan2f(way.y, far),
            hold: 0.0,
        }),
        Weapon::Rocks => {
            let pitch = flat_pitch(way, Rock::SPEED[1])?;
            Some(Aim {
                yaw,
                pitch,
                hold: Rock::FILL,
            })
        }
        Weapon::Catapult => {
            let (sin, cos) = libm::sincosf(catapult::ANGLE);
            let below = far * sin / cos - way.y;
            if below <= 0.0 {
                return None;
            }
            let speed = libm::sqrtf(GRAVITY * far * far / (2.0 * cos * cos * below));
            let [slow, fast] = catapult::SPEED;
            // Half of what one step of the button adds.
            let slack = 0.1;
            (slow - slack..=fast + slack).contains(&speed).then(|| Aim {
                yaw,
                pitch: catapult::ANGLE,
                hold: ((speed - slow) / (fast - slow)).clamp(0.0, 1.0) * catapult::FILL,
            })
        }
    }
}

/// How far up something must start at `speed` to go `way`. Of the two answers this is the flat one,
/// which gets there first.
pub(crate) fn flat_pitch(way: Vec3, speed: f32) -> Option<f32> {
    let far = libm::hypotf(way.x, way.z);
    let v2 = speed * speed;
    let gx = GRAVITY * far;
    let root = v2 * v2 - GRAVITY * (gx * far + 2.0 * way.y * v2);
    if root < 0.0 || far < 0.01 {
        return None;
    }
    Some(libm::atanf((v2 - libm::sqrtf(root)) / gx))
}

/// Where something will land, and after how many seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub at: Vec3,
    pub seconds: f32,
}

/// Follows a flight until it meets something. Without a hit it ends on the lawn.
pub fn landing(world: &(impl World + ?Sized), from: Vec3, velocity: Vec3) -> Landing {
    landing_of(world, from, velocity, 0.0)
}

/// The same for something that is `radius` thick, so it can't slip through a small hole.
pub(crate) fn landing_of(
    world: &(impl World + ?Sized),
    from: Vec3,
    velocity: Vec3,
    radius: f32,
) -> Landing {
    const STRIDE: f32 = 0.05;
    let place = |t: f32| from + velocity * t - Vec3::Y * GRAVITY * t * t / 2.0;
    let mut here = from;
    let mut seconds = 0.0;
    loop {
        let next = place(seconds + STRIDE);
        let way = next - here;
        if let Some(share) = first_touch(world, here, way, radius) {
            return Landing {
                at: here + way * share,
                seconds: seconds + STRIDE * share,
            };
        }
        seconds += STRIDE;
        here = next;
        if here.y <= 0.0 {
            return Landing {
                at: here.with_y(0.0),
                seconds,
            };
        }
    }
}

/// How much of a short way is free, felt with a ray through the middle and four at the rim.
pub(crate) fn first_touch(
    world: &(impl World + ?Sized),
    from: Vec3,
    way: Vec3,
    radius: f32,
) -> Option<f32> {
    let side = way.cross(Vec3::Y).normalize_or(Vec3::X) * radius;
    let up = side.cross(way).normalize_or(Vec3::Z) * radius;
    let rays = if radius > 0.0 { 5 } else { 1 };
    [Vec3::ZERO, side, -side, up, -up][..rays]
        .iter()
        .filter_map(|aside| {
            let start = from + *aside;
            let at = world.ray(start, start + way)?;
            Some(start.distance(at) / way.length().max(1e-6))
        })
        .reduce(f32::min)
}

/// Velocity of something that starts at `speed` in a direction.
pub(crate) fn launch(yaw: f32, pitch: f32, speed: f32) -> Vec3 {
    direction(yaw, pitch) * speed
}
