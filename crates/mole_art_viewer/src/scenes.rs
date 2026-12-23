//! Where the camera stands, and what the hands do in front of it.

use glam::Vec3;
use mole_render::Hold;

/// A place to look from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    pub name: &'static str,
    /// The middle of the picture, or the eye if `inside`.
    pub at: Vec3,
    /// Turn to the left and downwards, in radians.
    pub yaw: f32,
    pub pitch: f32,
    /// From the eye to `at`.
    pub distance: f32,
    /// The camera turns on the spot.
    pub inside: bool,
}

const fn around(name: &'static str, at: Vec3, yaw: f32, pitch: f32, distance: f32) -> Scene {
    Scene {
        name,
        at,
        yaw,
        pitch,
        distance,
        inside: false,
    }
}

const fn eye(name: &'static str, at: Vec3, yaw: f32) -> Scene {
    Scene {
        name,
        at,
        yaw,
        pitch: 0.0,
        distance: 1.0,
        inside: true,
    }
}

/// The middle of the row in which the newer machines stand.
pub const ARMS: Vec3 = Vec3::new(5.5, 0.0, 4.5);

/// Your house is on +Z, the neighbour's on -Z, and the fence at `z = 0`.
pub const SCENES: [Scene; 8] = [
    around("fight", Vec3::new(0.0, 2.0, 0.0), 1.05, 0.30, 27.0),
    around("tools", Vec3::new(-0.7, 0.8, 5.0), -2.95, 0.24, 4.4),
    around("arms", Vec3::new(ARMS.x, 0.9, ARMS.z), -2.9, 0.2, 5.0),
    around("animals", Vec3::new(ARMS.x, 0.6, ARMS.z), -2.7, 0.22, 4.6),
    around("neighbour", Vec3::new(0.8, 0.95, -3.6), 0.35, 0.08, 2.6),
    eye("hands", Vec3::new(2.5, 1.6, 5.0), 0.0),
    eye("garden", Vec3::new(2.5, 1.6, 6.5), 0.0),
    eye("room", Vec3::new(1.0, 1.6, 8.0), 2.6),
];

/// The scene of that name, or the first.
pub fn find(name: &str) -> Scene {
    *SCENES.iter().find(|s| s.name == name).unwrap_or(&SCENES[0])
}

/// Every way to hold something, four seconds each.
pub fn hold(clock: f32) -> Hold {
    let s = clock % 4.0;
    match (clock / 4.0) as u32 % 6 {
        0 => Hold::Empty,
        1 if s < 1.6 => Hold::Rock { pull: 0.0 },
        1 if s < 2.8 => Hold::Rock {
            pull: ((s - 1.6) / 0.6).min(1.0),
        },
        1 => Hold::Thrown { since: s - 2.8 },
        2 => Hold::Phone,
        3 => Hold::Plank,
        4 => Hold::Hammer { beat: s },
        _ => Hold::Machine,
    }
}
