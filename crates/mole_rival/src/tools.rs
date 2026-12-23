//! Stand-in for `mole_tools`, with the names agreed with the thread that builds it.

use crate::Vec3;

pub const GRAVITY: f32 = 11.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tool {
    #[default]
    Rocks,
    Phone,
}

/// What a shot leaves from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weapon {
    Rocks,
    Catapult,
    Phone,
}

/// What one person wants in one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    pub yaw: f32,
    pub pitch: f32,
    pub tool: Tool,
    /// Held to gain power, let go to shoot. The phone calls as soon as it is pressed.
    pub fire: bool,
    /// The use key: takes hold of the catapult and lets go of it, picks up planks, and repairs
    /// while it is held.
    pub act: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    pub yaw: f32,
    pub pitch: f32,
    /// Seconds to hold the button.
    pub hold: f32,
}

/// Slowest and fastest throw, and the seconds of holding between them.
const ROCK: (f32, f32, f32) = (6.0, 18.0, 1.0);
const CATAPULT: (f32, f32, f32) = (8.0, 20.0, 2.0);
const ROCK_ANGLE: f32 = 0.7;
pub const CATAPULT_ANGLE: f32 = 0.96;

fn power(weapon: Weapon) -> (f32, f32, f32) {
    if weapon == Weapon::Catapult {
        CATAPULT
    } else {
        ROCK
    }
}

/// Speed at which something leaves after the button was held this long.
pub fn speed(weapon: Weapon, held: f32) -> f32 {
    let (slow, fast, full) = power(weapon);
    slow + (fast - slow) * (held / full).clamp(0.0, 1.0)
}

/// How to reach `target` from `from`, or `None` when it is too far or too near.
pub fn aim(weapon: Weapon, from: Vec3, target: Vec3) -> Option<Aim> {
    let d = target - from;
    let yaw = d.x.atan2(-d.z);
    let distance = d.on_ground().length();
    if weapon == Weapon::Phone {
        let pitch = d.y.atan2(distance);
        return Some(Aim {
            yaw,
            pitch,
            hold: 0.0,
        });
    }
    let pitch = if weapon == Weapon::Catapult {
        CATAPULT_ANGLE
    } else {
        ROCK_ANGLE
    };
    let clearance = distance * pitch.tan() - d.y;
    if clearance <= 0.01 {
        return None;
    }
    let speed = (GRAVITY / (2.0 * clearance)).sqrt() * distance / pitch.cos();
    let (slow, fast, full) = power(weapon);
    (slow..=fast).contains(&speed).then(|| Aim {
        yaw,
        pitch,
        hold: (speed - slow) / (fast - slow) * full,
    })
}
