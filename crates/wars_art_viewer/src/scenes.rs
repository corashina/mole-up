//! Where the camera stands, and what the hands do in front of it.

use glam::Vec3;
use std::f32::consts::PI;
use wars_art::characters::BEAT_SECONDS;
use wars_render::{Hold, ThingKind};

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

/// Where your family stands in your garden.
pub const FAMILY: Vec3 = Vec3::new(4.0, 0.0, 2.4);

/// Your house is on +Z, the neighbour's on -Z, and the fence at `z = 0`.
pub const SCENES: [Scene; 17] = [
    around("fight", Vec3::new(0.0, 2.0, 0.0), 1.05, 0.30, 27.0),
    around("tools", Vec3::new(-0.7, 0.8, 5.0), -2.95, 0.24, 4.4),
    around("arms", Vec3::new(ARMS.x - 0.7, 0.9, ARMS.z), -2.9, 0.2, 3.3),
    around(
        "yard",
        Vec3::new(ARMS.x + 0.2, 0.75, ARMS.z),
        -2.95,
        0.2,
        2.9,
    ),
    around(
        "home",
        Vec3::new(ARMS.x - 0.4, 0.8, ARMS.z),
        -2.85,
        0.16,
        3.2,
    ),
    around(
        "toys",
        Vec3::new(ARMS.x - 0.3, 0.95, ARMS.z),
        -2.85,
        0.24,
        3.2,
    ),
    around(
        "guard",
        Vec3::new(ARMS.x + 0.6, 0.95, ARMS.z + 0.6),
        -2.95,
        0.26,
        5.4,
    ),
    around(
        "support",
        Vec3::new(ARMS.x - 0.1, 0.65, ARMS.z),
        -2.85,
        0.26,
        3.4,
    ),
    around(
        "calls",
        Vec3::new(ARMS.x - 0.9, 1.7, ARMS.z),
        -2.75,
        0.14,
        8.2,
    ),
    around(
        "animals",
        Vec3::new(ARMS.x - 0.6, 0.6, ARMS.z),
        -2.75,
        0.2,
        3.1,
    ),
    around("neighbour", Vec3::new(0.8, 0.95, -3.6), 0.35, 0.08, 2.6),
    around("lineup", Vec3::new(3.0, 0.95, 1.2), 0.0, 0.06, 6.1),
    around("family", Vec3::new(FAMILY.x, 0.8, FAMILY.z), 0.3, 0.16, 3.6),
    eye("hands", Vec3::new(2.5, 1.6, 5.0), 0.0),
    eye("garden", Vec3::new(2.5, 1.6, 6.5), 0.0),
    eye("room", Vec3::new(1.0, 1.6, 8.0), 2.6),
    Scene {
        pitch: -0.2,
        ..eye("storm", Vec3::new(-1.5, 1.6, 6.0), -0.08)
    },
];

/// The scene of that name, or the first.
pub fn find(name: &str) -> Scene {
    *SCENES.iter().find(|s| s.name == name).unwrap_or(&SCENES[0])
}

/// Every way to hold something.
pub const HOLDS: [&str; 21] = [
    "empty",
    "rock",
    "gnome",
    "ball",
    "pan",
    "phone",
    "plank",
    "hammer",
    "machine",
    "hose",
    "blower",
    "vacuum",
    "trampoline",
    "balloon",
    "net",
    "rug",
    "cord",
    "cardboard",
    "grill",
    "remote",
    "speaker",
];

/// How high the party speaker is while it plays. It jumps on every beat.
pub fn hop(s: f32) -> f32 {
    let share = (s / BEAT_SECONDS).fract();
    1.0 + 0.12 * ((share * 2.0).min(1.0) * PI).sin()
}

/// What the hands do, `s` seconds after somebody asked for it.
pub fn hold(name: &str, s: f32) -> Hold {
    // Rest, pull and throw, again and again.
    let throw = |kind| match s % 4.0 {
        s if s < 1.6 => Hold::Thing { kind, pull: 0.0 },
        s if s < 2.8 => Hold::Thing {
            kind,
            pull: ((s - 1.6) / 0.6).min(1.0),
        },
        s => Hold::Thrown { since: s - 2.8 },
    };
    let tool = |kind| Hold::Tool {
        kind,
        on: (s * 1.5).sin().max(0.0),
    };
    match name {
        "rock" => throw(ThingKind::Rock),
        "gnome" => throw(ThingKind::Gnome),
        "ball" => throw(ThingKind::BowlingBall),
        "pan" => throw(ThingKind::FryingPan),
        "balloon" => throw(ThingKind::Balloon),
        "phone" => Hold::Phone,
        "plank" => Hold::Plank,
        "hammer" => Hold::Hammer { beat: s },
        "machine" => Hold::Machine,
        "hose" => tool(ThingKind::Nozzle),
        "blower" => tool(ThingKind::LeafBlower),
        "vacuum" => tool(ThingKind::Vacuum),
        // It is away for a third of the time.
        "trampoline" => Hold::Tool {
            kind: ThingKind::Trampoline,
            on: ((s * 1.5).sin() * 2.0 - 1.0).max(0.0),
        },
        // Two swings, one after the other.
        "net" => Hold::Tool {
            kind: ThingKind::ButterflyNet,
            on: ((s * 2.0).sin() * 3.0 - 2.0).max(0.0),
        },
        "rug" => tool(ThingKind::RugRolled),
        "cardboard" => tool(ThingKind::CardboardFolded),
        "grill" => tool(ThingKind::GrillFolded),
        "remote" => tool(ThingKind::RemoteControl),
        "speaker" => Hold::Tool {
            kind: ThingKind::PartySpeaker,
            on: hop(s) - 1.0,
        },
        // To the lawn in front of the eye.
        "cord" => Hold::Cord {
            to: [2.1, 0.03, 3.4],
        },
        _ => Hold::Empty,
    }
}
