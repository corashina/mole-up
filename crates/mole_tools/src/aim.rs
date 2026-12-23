//! How things fly, and how to hit a place with them. Nothing here is random.

use glam::Vec3;
use mole_core::GRAVITY;

use crate::{
    Cannon, Item, catapult, garden,
    intent::direction,
    tools::{Rock, World},
};

/// Targets higher than this above the hand are not for things that run over the lawn, in metres.
const LOW: f32 = 1.5;
/// How long the water stays on one place, in seconds.
const WATERS: f32 = 1.5;

/// Something to aim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Rocks,
    Catapult,
    Phone,
    Gnomes,
    /// It rolls into the wall below the target.
    BowlingBall,
    FryingPan,
    Slingshot,
    Fireworks,
    /// It drives into the wall below the target.
    Lawnmower,
    Hose,
    /// It shoots where its owner looks, so aim from the eye.
    Cannon,
    /// The same.
    Laser,
    /// It finds the other person by itself.
    TennisMachine,
    /// It hops the way that its owner looks.
    Washer,
    /// It pulls at the place that its owner looks at.
    Magnet,
}

impl Weapon {
    /// The item that it is. `None` for rocks, which are always there.
    #[must_use]
    pub fn item(self) -> Option<Item> {
        match self {
            Self::Rocks => None,
            Self::Catapult => Some(Item::Catapult),
            Self::Phone => Some(Item::Plane),
            Self::Gnomes => Some(Item::Gnomes),
            Self::BowlingBall => Some(Item::BowlingBall),
            Self::FryingPan => Some(Item::FryingPan),
            Self::Slingshot => Some(Item::Slingshot),
            Self::Fireworks => Some(Item::Fireworks),
            Self::Lawnmower => Some(Item::Lawnmower),
            Self::Hose => Some(Item::Hose),
            Self::Cannon => Some(Item::Cannon),
            Self::Laser => Some(Item::Laser),
            Self::TennisMachine => Some(Item::TennisMachine),
            Self::Washer => Some(Item::Washer),
            Self::Magnet => Some(Item::Magnet),
        }
    }

    /// Where its shots leave, above the place of a machine or in the eye of a person.
    #[must_use]
    pub fn muzzle(self, machine: Vec3) -> Vec3 {
        let up = match self {
            Self::Slingshot => garden::SLINGSHOT_MUZZLE,
            Self::Fireworks => garden::FIREWORKS_MUZZLE,
            Self::Lawnmower => 0.3,
            Self::Catapult => 1.6,
            _ => 0.0,
        };
        machine + Vec3::Y * up
    }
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
    let straight = |hold| Aim {
        yaw,
        pitch: libm::atan2f(way.y, far),
        hold,
    };
    let thrown = |speed, hold| flat_throw(from, target, speed).map(|aim| Aim { hold, ..aim });
    match weapon {
        Weapon::Gnomes => thrown(garden::GNOMES.speed[1], garden::GNOMES.fill),
        Weapon::Slingshot => thrown(garden::SLINGSHOT_SPEED[1], garden::SLINGSHOT_FILL),
        Weapon::Hose => thrown(garden::WATER_SPEED, WATERS),
        Weapon::BowlingBall => (way.y < LOW).then_some(Aim {
            yaw,
            // A little up, so that it clears the fence, and then it rolls.
            pitch: 0.15,
            hold: garden::BALL.fill,
        }),
        Weapon::FryingPan => {
            let [near, most] = garden::PAN_RANGE;
            let share = (way.length() + 1.0 - near) / (most - near);
            (share <= 1.0).then(|| straight(share.max(0.0) * garden::PAN_FILL))
        }
        Weapon::Fireworks => {
            let reach = garden::ROCKET_SPEED * garden::ROCKET_LASTS;
            (way.length() < reach).then(|| straight(0.0))
        }
        Weapon::Lawnmower => (way.y < LOW).then_some(Aim {
            yaw,
            pitch: 0.0,
            hold: 0.0,
        }),
        Weapon::Phone
        | Weapon::Laser
        | Weapon::Cannon
        | Weapon::TennisMachine
        | Weapon::Washer
        | Weapon::Magnet => Some(Aim {
            yaw,
            pitch: libm::atan2f(way.y, far),
            hold: if weapon == Weapon::Cannon {
                Cannon::burst()
            } else {
                0.0
            },
        }),
        Weapon::Rocks => thrown(Rock::SPEED[1], Rock::FILL),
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

/// The flat way to throw something, which gets there first. `None` if it is too far.
pub(crate) fn flat_throw(from: Vec3, target: Vec3, speed: f32) -> Option<Aim> {
    let way = target - from;
    let far = libm::hypotf(way.x, way.z);
    let v2 = speed * speed;
    let gx = GRAVITY * far;
    let root = v2 * v2 - GRAVITY * (gx * far + 2.0 * way.y * v2);
    if root < 0.0 || far < 0.01 {
        return None;
    }
    Some(Aim {
        yaw: libm::atan2f(way.x, -way.z),
        pitch: libm::atanf((v2 - libm::sqrtf(root)) / gx),
        hold: 0.0,
    })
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
