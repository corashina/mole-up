//! Tools in a row on the lawn, for a close look.

use crate::scenes::{ARMS, hop};
use glam::{Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};
use wars_art::tools::{arms, garden};
use wars_render::{Carried, GRILL_SIDE, Kind, Thing, ThingKind, held_at};

fn thing(kind: ThingKind, x: f32, y: f32, z: f32, turn: Quat) -> Thing {
    Thing {
        kind,
        position: (ARMS + Vec3::new(x, y, z)).to_array(),
        rotation: turn.to_array(),
        stretch: 1.0,
    }
}

/// Something that reaches from one place to another, measured from [`ARMS`].
fn between(kind: ThingKind, from: Vec3, to: Vec3) -> Thing {
    let way = to - from;
    let turn = Quat::from_rotation_arc(Vec3::Y, way.normalize_or(Vec3::Y));
    Thing {
        stretch: way.length(),
        ..thing(kind, from.x, from.y, from.z, turn)
    }
}

/// The cannon, the laser and the shields in a row, with the machines turning.
pub fn arms(clock: f32) -> Vec<Thing> {
    let still = Quat::IDENTITY;
    let yaw = Quat::from_rotation_y(0.5 * (clock * 0.7).sin());
    let turn = yaw * Quat::from_rotation_x(0.25 + 0.25 * (clock * 0.9).sin());
    let mut all = vec![
        thing(ThingKind::Cannon, 1.6, 0.0, 0.0, yaw),
        thing(ThingKind::CannonBarrel, 1.6, arms::PIVOT, 0.0, turn),
        thing(ThingKind::Laser, 0.2, 0.0, 0.0, still),
        thing(ThingKind::LaserHead, 0.2, arms::EYE, 0.0, turn),
        thing(ThingKind::Mattress, -1.4, 0.0, -0.2, still),
        thing(ThingKind::Mirror, -3.1, 0.0, 0.0, still),
        thing(ThingKind::MattressTorn, -1.4, 0.0, 1.3, still),
        thing(ThingKind::MirrorBroken, -3.1, 0.0, 2.0, still),
        thing(ThingKind::Potato, 1.0, 1.3, -1.0, turn),
    ];
    // It warms up, burns and cools.
    let phase = clock % 6.0;
    if phase < 4.0 {
        let kind = if phase < 1.5 {
            ThingKind::BeamLine
        } else {
            ThingKind::Beam
        };
        let from = Vec3::new(0.2, arms::EYE, 0.0) + turn * Vec3::NEG_Z * arms::LENS;
        let to = from + turn * Vec3::NEG_Z * 3.0;
        let along = turn * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        all.push(Thing {
            stretch: 3.0,
            ..thing(kind, from.x, from.y, from.z, along)
        });
        if kind == ThingKind::Beam {
            all.push(thing(
                ThingKind::Glare,
                to.x,
                to.y,
                to.z,
                Quat::from_rotation_z(clock * 9.0),
            ));
        }
    }
    all
}

/// What the garden has to offer, and a jet of water in the middle.
pub fn yard(clock: f32) -> Vec<Thing> {
    let still = Quat::IDENTITY;
    let turn = |a: f32| Quat::from_rotation_y(a);
    let spin = turn(clock * 1.2);
    let pull = 0.5 - 0.5 * (clock * 1.1).cos();
    let mut all = vec![
        thing(ThingKind::Slingshot, 1.9, 0.0, 0.9, still),
        thing(ThingKind::FireworkBox, 0.4, 0.0, 0.3, turn(-0.3)),
        thing(ThingKind::Lawnmower, -1.1, 0.0, -0.3, turn(0.5)),
        thing(ThingKind::Gnome, 0.75, 0.175, -0.9, turn(-0.2)),
        thing(ThingKind::Gnome, -2.3, 0.175, 0.2, turn(0.3)),
        thing(ThingKind::BowlingBall, 0.2, 0.11, -0.95, spin),
        thing(ThingKind::FlowerPot, 1.3, 0.2, -0.5, turn(0.8)),
        thing(ThingKind::Rocket, 0.4, 1.35, 0.1, turn(0.9)),
        thing(ThingKind::Hailstone, -0.75, 0.17, -0.95, spin),
        thing(ThingKind::Shard, -0.2, 0.1, -1.1, spin),
        thing(ThingKind::Shard, -0.35, 0.1, -1.0, turn(2.0)),
        thing(
            ThingKind::FryingPan,
            -0.4,
            1.0,
            0.0,
            Quat::from_rotation_x(0.9) * spin,
        ),
    ];
    let pouch = Vec3::new(1.9, 1.5 - 0.35 * pull, 0.9 + 0.95 * pull);
    all.push(thing(
        ThingKind::FlowerPot,
        pouch.x,
        pouch.y,
        pouch.z,
        still,
    ));
    for prong in garden::PRONGS {
        let side = Vec3::X * prong.x.signum() * 0.16;
        let from = prong + Vec3::new(1.9, 0.0, 0.9);
        all.push(between(ThingKind::Band, from, pouch + side));
    }
    // From a hose on the left.
    let jet = |t: f32| Vec3::new(-3.4 + 4.6 * t, 1.1 + 3.2 * t - 4.3 * t * t, 1.6);
    const PARTS: usize = 7;
    let moved = (clock * 2.5).fract() / PARTS as f32;
    for i in 0..PARTS {
        let t = i as f32 / PARTS as f32 + moved;
        all.push(between(
            ThingKind::Jet,
            jet(t),
            jet((t + 0.9 / PARTS as f32).min(1.0)),
        ));
    }
    let end = jet(1.0);
    all.push(thing(ThingKind::Splash, end.x, end.y, end.z, spin));
    let blows = Vec3::new(-3.4, 0.9, 0.7);
    all.push(between(
        ThingKind::Gust,
        blows,
        blows + Vec3::new(1.2, 0.1, 0.4),
    ));
    all
}

/// Whoever comes when somebody phones.
pub fn calls(clock: f32) -> Vec<Thing> {
    let turn = |a: f32| Quat::from_rotation_y(a);
    let sway = 0.35 * (clock * 1.4).sin();
    let mut all = vec![
        thing(ThingKind::WaterTruck, -4.0, 0.0, -0.4, turn(0.5)),
        thing(ThingKind::Crane, 3.6, 0.0, 1.0, turn(-0.4)),
        thing(ThingKind::Courier, -0.6, 0.0, -1.2, turn(0.7)),
    ];
    let foot = Vec3::new(3.6, 2.4, 1.0);
    let top = foot + Vec3::new(-2.6, 7.6, -5.2);
    let ball = top + Vec3::new(sway * 3.0, -7.8, 0.0);
    all.push(Thing {
        stretch: foot.distance(top) / wars_art::tools::calls::ARM,
        ..between(ThingKind::CraneArm, foot, top)
    });
    all.push(between(ThingKind::Cable, ball, top));
    all.push(thing(
        ThingKind::WreckingBall,
        ball.x,
        ball.y,
        ball.z,
        turn(0.3),
    ));
    all
}

/// Things from the house that became weapons.
pub fn home(clock: f32) -> Vec<Thing> {
    let turn = |a: f32| Quat::from_rotation_y(a);
    let yaw = 0.3 * (clock * 0.6).sin();
    let hop = (clock * 4.0).sin().max(0.0);
    let barrel = turn(yaw) * Quat::from_rotation_x(0.25 + 0.2 * (clock * 0.9).sin());
    let muzzle = Vec3::new(1.7, 1.15, 0.0);
    let mut all = vec![
        thing(ThingKind::TennisMachine, 1.7, 0.0, 0.0, turn(yaw)),
        thing(ThingKind::TennisBarrel, 1.7, 1.15, 0.0, barrel),
        thing(
            ThingKind::Washer,
            0.0,
            0.25 * hop,
            0.0,
            turn(-0.15) * Quat::from_rotation_z(0.10 * (clock * 2.0).sin()),
        ),
        thing(ThingKind::Magnet, -1.8, 0.0, 0.3, turn(0.25)),
        // Its origin is the eye of whoever carries it.
        thing(ThingKind::Vacuum, -3.6, 1.45, 0.6, turn(-0.6)),
        thing(ThingKind::Washer, 0.1, 0.0, 2.6, turn(2.8)),
        thing(ThingKind::Magnet, -1.9, 0.0, 3.2, turn(3.0)),
        thing(ThingKind::TennisMachine, 1.9, 0.0, 2.6, turn(3.3)),
        thing(
            ThingKind::TennisBarrel,
            1.9,
            1.15,
            2.6,
            turn(3.3) * Quat::from_rotation_x(0.4),
        ),
    ];
    for i in 0..3 {
        let t = (clock * 0.8 + i as f32 / 3.0).fract();
        let at = muzzle + barrel * Vec3::NEG_Z * (0.6 + 6.0 * t) - Vec3::Y * 2.0 * t * t;
        all.push(thing(
            ThingKind::TennisBall,
            at.x,
            at.y,
            at.z,
            turn(clock * 5.0),
        ));
    }
    all
}

/// A trampoline on the lawn, one that jumps on its springs, and paint on a mattress and in balloons.
pub fn toys(clock: f32) -> Vec<Thing> {
    let still = Quat::IDENTITY;
    let turn = |a: f32| Quat::from_rotation_y(a);
    let up = 0.15 + 2.2 * (clock * 1.3).sin().max(0.0);
    let foot = Vec3::new(-1.5, 0.0, 0.4);
    let hop = 0.25 * (clock * 2.6).sin().abs();
    // It runs down towards the lawn, as on the front of a house.
    let wall = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    vec![
        thing(ThingKind::Trampoline, 0.0, 0.135, -0.4, turn(0.3)),
        between(ThingKind::Spring, foot, foot + Vec3::Y * up),
        thing(ThingKind::Trampoline, foot.x, up, foot.z, still),
        thing(ThingKind::Mattress, 1.5, 0.0, 0.3, still),
        thing(ThingKind::Paint, 1.5, 1.05, 0.18, wall),
        thing(ThingKind::Balloon, 0.75, 0.12, -0.8, turn(0.4)),
        thing(ThingKind::Balloon, 0.0, 0.30 + hop, -0.4, turn(clock)),
        thing(
            ThingKind::Balloon,
            0.6,
            1.4,
            -0.2,
            Quat::from_rotation_z(clock * 2.0),
        ),
    ]
}

/// The cardboard house whole and torn, a rug that rolls out, and a net with something in it.
pub fn guard(clock: f32) -> Vec<Thing> {
    let still = Quat::IDENTITY;
    let turn = |a: f32| Quat::from_rotation_y(a);
    let long = (0.5 + (clock * 1.3).sin()).clamp(0.02, 1.0);
    let hoop = Vec3::new(1.5, 0.95, -1.2);
    let mut all = vec![
        thing(ThingKind::CardboardHouse, -1.1, 0.0, 2.2, turn(0.12)),
        thing(ThingKind::CardboardTorn, 2.6, 0.0, 2.9, turn(-0.15)),
        thing(ThingKind::Rug, -1.0, 0.0, -0.9, turn(0.25)),
        Thing {
            stretch: long,
            ..thing(ThingKind::Rug, 4.2, 0.0, 0.0, turn(-0.4))
        },
        thing(ThingKind::RugRolled, 0.7, 0.14, 0.1, turn(0.5)),
        thing(ThingKind::CardboardFolded, 2.6, 0.48, 0.2, turn(-0.4)),
        thing(ThingKind::ButterflyNet, hoop.x, hoop.y, hoop.z, turn(-1.1)),
        thing(ThingKind::ButterflyNet, 0.1, 0.9, -1.5, turn(0.9)),
        thing(ThingKind::CaughtBees, 0.1, 0.68, -1.5, turn(clock)),
    ];
    for (n, kind) in [ThingKind::Potato, ThingKind::Rock].into_iter().enumerate() {
        let aside = (n as f32 - 0.5) * 0.16;
        all.push(thing(kind, hoop.x + aside, hoop.y - 0.24, hoop.z, still));
    }
    all.push(between(
        ThingKind::Cord,
        Vec3::new(-1.35, 0.03, -2.35),
        Vec3::new(-1.6, 0.8, -3.2),
    ));
    all
}

/// The barbecue with sausages of every kind, a car with its load, and what one carries.
pub fn support(clock: f32) -> Vec<Thing> {
    let turn = |a: f32| Quat::from_rotation_y(a);
    let grate = 0.85;
    let mut all = vec![
        thing(ThingKind::GrillFolded, -2.2, 0.28, 0.5, turn(0.3)),
        // One that fell over, and a car on its back.
        thing(
            ThingKind::Grill,
            3.6,
            GRILL_SIDE,
            0.6,
            turn(0.4) * Quat::from_rotation_z(-FRAC_PI_2),
        ),
        thing(
            ThingKind::ToyCar,
            2.0,
            0.4,
            -0.9,
            turn(0.9) * Quat::from_rotation_z(PI),
        ),
        thing(ThingKind::ToyCar, -0.5, 0.0, -1.0, turn(0.9)),
        thing(ThingKind::Plank, -0.38, 0.42, -0.9, turn(0.9)),
        thing(ThingKind::RemoteControl, -1.5, 0.06, -0.9, turn(-0.4)),
        Thing {
            stretch: hop(clock),
            ..thing(ThingKind::PartySpeaker, 0.7, 0.0, -0.9, turn(-0.2))
        },
    ];
    let kinds = [
        ThingKind::SausagePale,
        ThingKind::SausageGolden,
        ThingKind::SausageBlack,
    ];
    for (n, kind) in kinds.into_iter().enumerate() {
        let x = n as f32 * 1.35 - 1.0;
        all.push(thing(ThingKind::Grill, x, 0.0, 0.6, turn(0.2)));
        all.push(thing(kind, x, grate, 0.6, turn(0.2)));
    }
    all
}

/// What somebody has in both hands who stands at `feet` and looks along +Z.
pub fn carried(kind: Kind, what: Carried, feet: Vec3, since: f32) -> Vec<Thing> {
    let Some((at, turn)) = held_at(kind, what) else {
        return Vec::new();
    };
    let place = |kind, at: Vec3, turn: Quat| Thing {
        kind,
        position: (feet + at).to_array(),
        rotation: turn.to_array(),
        stretch: 1.0,
    };
    match what {
        Carried::Net => vec![place(ThingKind::ButterflyNet, at, turn)],
        Carried::Rug => vec![place(ThingKind::RugRolled, at, turn)],
        Carried::Cardboard => vec![place(ThingKind::CardboardFolded, at, turn)],
        Carried::Grill => vec![place(ThingKind::GrillFolded, at, turn)],
        Carried::Remote => vec![place(ThingKind::RemoteControl, at, turn)],
        Carried::Speaker => vec![Thing {
            stretch: hop(since),
            ..place(ThingKind::PartySpeaker, at, turn)
        }],
        Carried::Cord => {
            let end = Vec3::new(0.0, 0.03, 1.3);
            let way = at - end;
            let turn = Quat::from_rotation_arc(Vec3::Y, way.normalize());
            vec![
                place(ThingKind::Rug, Vec3::Z * 2.8, Quat::IDENTITY),
                Thing {
                    stretch: way.length(),
                    ..place(ThingKind::Cord, end, turn)
                },
            ]
        }
    }
}
