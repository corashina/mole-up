//! What each viewer button shows.

use crate::terrain::carve;
use glam::{Affine3A, Mat4, Quat, Vec3};
use mole_art::characters::{self, Action, Character, Kind};
use mole_art::effects::Burst;
use mole_art::house::{self, House};
use mole_art::mesh::{Material, Mesh, Surface};
use mole_art::shader::{MAX_JOINTS, Mood};
use mole_art::soil::{self, Service, Soil};
use mole_art::tools::{catapult, drops, fence, hands, phone, plane, repair, rock};
use mole_art::{ao, garden, palette};
use std::f32::consts::PI;

pub struct Actor {
    pub character: Character,
    pub action: Action,
    pub place: Mat4,
    /// Seconds added to the clock so that neighbours do not move in step.
    pub offset: f32,
}

/// A house part that can be knocked loose in the preview.
pub struct Loose {
    pub center: Vec3,
    /// Corner to corner, in metres.
    pub size: f32,
    /// Seconds after the collapse starts before this part goes.
    pub delay: f32,
}

pub struct Emitter {
    pub burst: Burst,
    pub pos: Vec3,
    pub dir: Vec3,
    pub every: f32,
}

/// A tool that moves by itself.
pub struct Gadget {
    pub mesh: Mesh,
    /// From the clock and the matrix of the eye.
    pub pose: fn(f32, Mat4) -> [Mat4; MAX_JOINTS],
    /// Drawn over everything else, as the hands are.
    pub near: bool,
}

pub struct Scene {
    pub mood: Mood,
    pub gadgets: Vec<Gadget>,
    pub fixed: Mesh,
    pub loose: Vec<Loose>,
    /// The loose parts, [`MAX_JOINTS`] to a mesh, so a house takes few draw calls.
    /// Part `i` is joint `i % MAX_JOINTS` of batch `i / MAX_JOINTS`.
    pub batches: Vec<Mesh>,
    pub actors: Vec<Actor>,
    pub emitters: Vec<Emitter>,
    /// Where the sonar pulse starts, if the scene has one.
    pub sonar: Option<Vec3>,
    /// Starting camera: target, yaw, pitch, distance.
    pub camera: (Vec3, f32, f32, f32),
    /// First person: the camera stands at the target and looks around.
    pub inside: bool,
}

pub const NAMES: [&str; 7] = [
    "cottage", "shed", "tunnel", "cast", "soils", "tools", "hands",
];

pub fn build(name: &str) -> Scene {
    match name {
        "shed" => outdoors(
            house::shed(),
            9.0,
            (Vec3::new(0.0, 1.2, 0.0), 0.55, 0.16, 7.5),
        ),
        "tunnel" => tunnel(),
        "cast" => cast(),
        "soils" => soils(),
        "tools" => tools(),
        "hands" => hands(),
        _ => outdoors(
            house::cottage(),
            15.0,
            (Vec3::new(0.0, 2.6, 0.0), 0.6, 0.14, 17.0),
        ),
    }
}

/// What to show `since` seconds after somebody chose an action. A blow repeats, each time after a
/// second of warning.
pub fn show_off(action: Action, since: f32) -> (Action, f32) {
    let t = since % 3.0;
    match action {
        Action::Strike if t < 1.0 => (Action::WindUp, t),
        Action::Strike => (Action::Strike, t - 1.0),
        Action::WindUp => (Action::WindUp, t),
        other => (other, since),
    }
}

fn actor(kind: Kind, action: Action, at: Vec3, yaw: f32) -> Actor {
    Actor {
        character: characters::build(kind),
        action,
        place: Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), at),
        offset: at.x * 0.7 + at.z * 0.3,
    }
}

fn outdoors(h: House, half: f32, camera: (Vec3, f32, f32, f32)) -> Scene {
    let (w, d) = h.size;
    let mut fixed = garden::garden(half, h.size);
    let hill = Vec3::new(w * 0.5 + 1.3, 0.0, d * 0.5 + 1.4);
    fixed.append_at(&soil::molehill(0.6, 3), Affine3A::from_translation(hill));
    // Shade everything together so the house darkens the lawn beneath it, then
    // hand each part its own share back.
    let mut all = fixed.clone();
    all.append(&h.merged());
    ao::bake(&mut all, 0.2, 1.4, 0.85);
    let mut from = fixed.vertices.len();
    fixed.vertices.copy_from_slice(&all.vertices[..from]);
    let top = h
        .parts
        .iter()
        .filter_map(|p| p.mesh.bounds())
        .fold(1.0f32, |t, b| t.max(b.1.y));
    let mut batches: Vec<Mesh> = vec![];
    let loose = h.parts.iter().enumerate().map(|(i, p)| {
        let center = House::center(p);
        let mut mesh = p.mesh.clone();
        let n = mesh.vertices.len();
        mesh.vertices.copy_from_slice(&all.vertices[from..from + n]);
        for v in &mut mesh.vertices {
            v.info[1] = (i % MAX_JOINTS) as u8;
        }
        from += n;
        let delay = match p.kind {
            house::PartKind::Trim => 0.0,
            house::PartKind::Chimney => 0.5,
            _ => 0.7,
        } + 0.9 * (1.0 - center.y / top).abs()
            + (i * 37 % 17) as f32 * 0.03;
        if i % MAX_JOINTS == 0 {
            batches.push(Mesh::new());
        }
        batches[i / MAX_JOINTS].append(&mesh);
        let size = p.mesh.bounds().map_or(0.0, |(a, b)| (b - a).length());
        Loose {
            center,
            size,
            delay,
        }
    });
    let loose = loose.collect();
    let front = d * 0.5 + 1.6;
    let small = w < 5.0;
    // The first level has no guards.
    let mut actors = vec![];
    if !small {
        actors.push(actor(
            Kind::Homeowner,
            Action::Work,
            hill + Vec3::new(-1.5, 0.0, 0.5),
            1.2,
        ));
        actors.push(actor(
            Kind::Dog,
            Action::Alert,
            hill + Vec3::new(0.2, 0.0, 1.5),
            3.4,
        ));
        actors.push(actor(
            Kind::Gardener,
            Action::Idle,
            Vec3::new(-w * 0.42, 0.0, front + 0.8),
            0.5,
        ));
        actors.push(actor(
            Kind::ResidentSmall,
            Action::Panic,
            Vec3::new(-0.6, 0.0, front + 1.8),
            0.4,
        ));
    }
    Scene {
        gadgets: vec![],
        mood: Mood::garden(),
        fixed,
        loose,
        batches,
        actors,
        emitters: vec![Emitter {
            burst: Burst::Dig(Soil::Topsoil),
            pos: hill + Vec3::Y * 0.35,
            dir: Vec3::Y,
            every: 0.9,
        }],
        sonar: None,
        camera,
        inside: false,
    }
}

fn tunnel() -> Scene {
    // Tunnels as fat lines through the soil: a run, a chamber and two branches.
    let lines = [
        (Vec3::new(0.0, 0.0, 3.0), Vec3::new(0.2, 0.0, -2.0), 0.95),
        (Vec3::new(0.2, 0.0, -2.0), Vec3::new(1.2, -0.3, -6.0), 1.15),
        (Vec3::new(1.2, -0.3, -6.0), Vec3::new(5.0, 0.7, -9.5), 0.9),
        (
            Vec3::new(1.0, -0.2, -5.5),
            Vec3::new(-3.5, -1.1, -8.5),
            0.85,
        ),
    ];
    let solid = move |p: Vec3| {
        let dug = lines.iter().fold(f32::MAX, |m, (a, b, r)| {
            let t = ((p - *a).dot(*b - *a) / (*b - *a).length_squared()).clamp(0.0, 1.0);
            m.min((p - a.lerp(*b, t)).length() - r)
        });
        let claw = 0.07 * ((p.x * 5.1).sin() * (p.y * 4.7 + 1.0).sin() * (p.z * 5.6).sin());
        dug + claw + 0.05 * (p.z * 2.3 + p.x * 3.1 + p.y * 1.9).sin()
    };
    let kind = |p: Vec3| {
        let wave = 0.35 * (p.x * 0.8).sin() + 0.25 * (p.z * 0.6).cos();
        match p.y + wave {
            y if p.x > 2.6 && y < 1.4 => Soil::Rock,
            y if y > 0.55 => Soil::Topsoil,
            y if y > -0.55 => Soil::Clay,
            _ => Soil::Sand,
        }
    };
    let mut m = carve(
        Vec3::new(-6.0, -3.0, -12.0),
        Vec3::new(8.0, 3.0, 4.5),
        0.16,
        solid,
        |p| soil::surface(kind(p), p),
    );
    let v = Vec3::new;
    let turn = |x: f32, y: f32, z: f32| Quat::from_euler(glam::EulerRot::XYZ, x, y, z);
    m.append(&soil::service(
        Service::Water,
        &[v(-3.0, 0.75, -4.6), v(0.4, 0.72, -4.4), v(4.0, 0.95, -4.0)],
        false,
    ));
    m.append(&soil::service(
        Service::PowerCable,
        &[
            v(-2.2, 0.2, -1.6),
            v(-0.7, 0.32, -2.1),
            v(-0.45, 0.15, -2.25),
        ],
        true,
    ));
    m.append(&soil::service(
        Service::Copper,
        &[v(1.9, -1.8, -3.6), v(1.75, -0.2, -3.7), v(1.85, 1.6, -3.6)],
        false,
    ));
    for (i, (a, b)) in [
        (v(-0.6, 1.5, -1.0), v(-0.35, 0.25, -1.3)),
        (v(0.9, 1.5, -2.8), v(0.65, 0.35, -2.6)),
        (v(-0.2, 1.6, -3.5), v(0.05, 0.5, -3.7)),
        (v(1.6, 1.6, -6.6), v(1.3, 0.2, -6.9)),
    ]
    .into_iter()
    .enumerate()
    {
        m.append(&soil::root(a, b, 0.07, i as u32 + 5));
    }
    m.append_at(
        &soil::bone(0.55),
        Affine3A::from_rotation_translation(turn(0.4, 0.8, 0.5), v(-0.55, -0.72, -3.1)),
    );
    m.append_at(
        &soil::worm(0.5),
        Affine3A::from_rotation_translation(turn(0.0, 0.5, 0.0), v(0.5, -0.83, -1.6)),
    );
    m.append_at(
        &soil::shell(0.3),
        Affine3A::from_rotation_translation(turn(0.5, 0.3, 0.9), v(-0.6, -1.0, -5.2)),
    );
    m.append_at(
        &soil::crystals(0.6, 4),
        Affine3A::from_rotation_translation(turn(0.2, 0.0, 0.7), v(3.0, -0.75, -7.4)),
    );
    for (i, p) in [
        v(0.75, -0.85, -4.4),
        v(-0.6, -0.8, -4.0),
        v(2.2, -0.9, -6.4),
    ]
    .into_iter()
    .enumerate()
    {
        m.append_at(
            &soil::rock(0.22 + 0.06 * i as f32, i as u32 + 20),
            Affine3A::from_translation(p),
        );
    }
    ao::bake(&mut m, 0.16, 0.9, 0.7);
    let mut paws = actor(Kind::MolePaws, Action::Work, Vec3::ZERO, 0.0);
    paws.offset = 0.0;
    Scene {
        gadgets: vec![],
        mood: Mood::tunnel(),
        fixed: m,
        loose: vec![],
        batches: vec![],
        actors: vec![paws],
        emitters: vec![
            Emitter {
                burst: Burst::Trickle,
                pos: v(0.6, 0.85, -3.2),
                dir: Vec3::NEG_Y,
                every: 0.5,
            },
            Emitter {
                burst: Burst::Sparks,
                pos: v(-0.4, 0.15, -2.27),
                dir: Vec3::X,
                every: 1.3,
            },
        ],
        sonar: Some(v(0.0, 0.0, 1.0)),
        camera: (v(0.0, 0.1, 1.0), 0.0, 0.0, 0.0),
        inside: true,
    }
}

fn cast() -> Scene {
    use Action::*;
    let line = [
        (Kind::ResidentTall, Panic),
        (Kind::ResidentSmall, Panic),
        (Kind::Homeowner, Work),
        (Kind::Dog, Work),
        (Kind::Gardener, Work),
        (Kind::PestController, Work),
    ];
    let mut fixed = garden::garden(8.0, (0.0, 0.0));
    ao::bake(&mut fixed, 0.2, 1.4, 0.85);
    let actors = line.iter().enumerate().map(|(i, (k, a))| {
        actor(
            *k,
            *a,
            Vec3::new(i as f32 * 1.5 - 3.75, 0.0, 2.0),
            0.1 * (2.5 - i as f32),
        )
    });
    Scene {
        gadgets: vec![],
        mood: Mood::garden(),
        fixed,
        loose: vec![],
        batches: vec![],
        actors: actors.collect(),
        emitters: vec![],
        sonar: None,
        camera: (Vec3::new(0.0, 0.95, 2.0), 0.0, 0.06, 7.2),
        inside: false,
    }
}

/// Seconds between two shots of the catapult.
const RELOAD: f32 = 6.0;
const CATAPULT: Vec3 = Vec3::new(-1.6, 0.0, 0.6);

fn machine() -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_y(-0.75), CATAPULT)
}

/// Circles over the garden.
fn flight(t: f32) -> Mat4 {
    let a = t * 0.45;
    let at = Vec3::new(9.0 * a.cos(), 6.2, 9.0 * a.sin() - 5.0);
    Mat4::from_translation(at) * Mat4::from_rotation_y(PI - a) * Mat4::from_rotation_z(-0.22)
}

/// What the first fight needs.
fn tools() -> Scene {
    let mut fixed = garden::garden(9.0, (0.0, 0.0));
    let mut put = |mesh: Mesh, x: f32, y: f32, z: f32, yaw: f32| {
        let turn = Quat::from_rotation_y(yaw);
        let at = Affine3A::from_rotation_translation(turn, Vec3::new(x, y, z));
        fixed.append_at(&mesh, at);
    };
    put(fence::build(14.0), 0.0, 0.0, -2.2, 0.0);
    put(drops::piano(), 0.75, drops::PIANO.y * 0.5, 0.3, -0.35);
    put(drops::bathtub(), 2.7, drops::BATHTUB.y * 0.5, 0.4, 0.45);
    put(repair::pile(), -3.6, 0.0, 1.0, 0.5);
    put(repair::support(), 4.1, 0.0, -0.4, 0.3);
    let mut wall = Mesh::new();
    let boards = Surface::new(palette::WALL_TEAL, Material::Boards);
    wall.block(Vec3::Y * 0.9, Vec3::new(1.9, 1.8, 0.12), 0.02, boards);
    let patch = Affine3A::from_translation(Vec3::new(0.0, 0.95, 0.06));
    wall.append_at(&repair::patch(1.0, 0.9, 2), patch);
    put(wall, -4.4, 0.0, -0.9, 0.5);
    for (i, (x, z)) in [(0.1, 1.7), (0.4, 1.9), (-0.15, 1.95)]
        .into_iter()
        .enumerate()
    {
        put(rock::build(i as u32), x, rock::ROCK * 0.8, z, i as f32);
    }
    put(rock::boulder(), -0.75, rock::BOULDER * 0.8, 1.6, 0.4);
    ao::bake(&mut fixed, 0.2, 1.4, 0.85);
    let baked = |mut mesh: Mesh| {
        ao::bake(&mut mesh, 0.1, 0.8, 0.7);
        mesh
    };
    let gadget = |mesh, pose| Gadget {
        mesh: baked(mesh),
        pose,
        near: false,
    };
    Scene {
        gadgets: vec![
            gadget(catapult::build(), |t, _| {
                let wound = catapult::wound(t % RELOAD, RELOAD - 0.8);
                catapult::pose(wound, 0.0, 0.0, machine())
            }),
            gadget(rock::boulder(), |t, _| {
                // Flies for as long as the arm is empty.
                let since = t % RELOAD - 0.1;
                let from = catapult::stone(0.0, machine());
                let at = if !(0.0..RELOAD * 0.6).contains(&since) {
                    catapult::stone(catapult::wound(t % RELOAD, RELOAD - 0.8), machine())
                } else {
                    let away = machine().transform_vector3(Vec3::new(0.0, 9.0, -9.0));
                    from + away * since - Vec3::Y * 5.5 * since * since
                };
                [Mat4::from_translation(at); MAX_JOINTS]
            }),
            gadget(plane::build(), |t, _| {
                plane::pose(t, 0.12 * (t * 1.3).sin(), flight(t))
            }),
            gadget(drops::piano(), |t, _| {
                let place = flight(t);
                let hook = plane::hook(place * Mat4::from_rotation_z(0.03));
                let turn = Quat::from_mat4(&place) * Quat::from_rotation_z(0.12 * (t * 1.3).sin());
                let under = Vec3::NEG_Y * drops::PIANO.y * 0.5;
                [Mat4::from_rotation_translation(turn, hook + under); MAX_JOINTS]
            }),
        ],
        mood: Mood::garden(),
        fixed,
        loose: vec![],
        batches: vec![],
        actors: vec![],
        emitters: vec![],
        sonar: None,
        camera: (Vec3::new(-0.2, 1.1, 0.0), 0.15, 0.10, 8.6),
        inside: false,
    }
}

/// Every way to hold something, four seconds each.
fn holding(t: f32) -> [hands::Hand; 2] {
    use hands::{Hand, Hold};
    let (i, s) = ((t / 4.0) as usize % 6, t % 4.0);
    let hold = match i {
        0 => Hold::Empty,
        1 if s < 1.6 => Hold::Rock { pull: 0.0 },
        1 if s < 2.8 => Hold::Rock {
            pull: (s - 1.6) / 1.0,
        },
        1 => Hold::Thrown { since: s - 2.8 },
        2 => Hold::Phone,
        3 => Hold::Plank,
        4 => Hold::Hammer { beat: s },
        _ => Hold::Machine,
    };
    let walk = if i == 0 { 1.0 } else { 0.0 };
    [0, 1].map(|side| Hand::of(hold, side, t, t * 0.9, walk))
}

fn hidden() -> [Mat4; MAX_JOINTS] {
    [Mat4::from_scale(Vec3::ZERO); MAX_JOINTS]
}

fn hands() -> Scene {
    let mut scene = outdoors(
        house::shed(),
        9.0,
        (Vec3::new(0.6, 1.6, 5.5), 0.0, 0.0, 7.0),
    );
    let gadget = |mesh, pose| Gadget {
        mesh,
        pose,
        near: true,
    };
    scene.inside = true;
    scene.gadgets = vec![
        gadget(hands::build(), |t, eye| hands::pose(&holding(t), eye)),
        gadget(rock::build(1), |t, eye| {
            if (4.0..6.8).contains(&(t % 24.0)) {
                [hands::held_rock(&holding(t), eye); MAX_JOINTS]
            } else {
                hidden()
            }
        }),
        gadget(phone::build(), |t, eye| {
            if (8.0..12.0).contains(&(t % 24.0)) {
                [hands::held(&holding(t), 0, eye) * phone::IN_HAND; MAX_JOINTS]
            } else {
                hidden()
            }
        }),
        gadget(repair::plank(), |t, eye| {
            if (12.0..16.0).contains(&(t % 24.0)) {
                let [l, r] = [0, 1].map(|i| hands::held(&holding(t), i, eye).w_axis.truncate());
                let turn = Quat::from_mat4(&eye) * Quat::from_rotation_x(-0.5);
                [Mat4::from_rotation_translation(turn, (l + r) * 0.5); MAX_JOINTS]
            } else {
                hidden()
            }
        }),
        gadget(repair::hammer(), |t, eye| {
            if (16.0..20.0).contains(&(t % 24.0)) {
                [hands::held(&holding(t), 1, eye); MAX_JOINTS]
            } else {
                hidden()
            }
        }),
    ];
    scene
}

fn soils() -> Scene {
    let mut m = Mesh::new();
    let half = 0.95;
    for (i, s) in Soil::ALL.into_iter().enumerate() {
        let c = Vec3::new(i as f32 * 2.3 - 5.75, 0.0, 0.0);
        let solid = |p: Vec3| {
            let q = (p - Vec3::Y * 0.95).abs();
            let slab = half - q.x.max(q.y).max(q.z);
            let bite = (p - Vec3::new(0.35, 1.45, 0.95)).length() - 0.75;
            slab.min(bite + 0.05 * (p.x * 9.0).sin() * (p.y * 8.0).sin())
        };
        let block = carve(
            Vec3::new(-1.2, -0.3, -1.2),
            Vec3::new(1.2, 2.2, 1.2),
            0.1,
            solid,
            |p| soil::surface(s, p + c),
        );
        m.append_at(&block, Affine3A::from_translation(c));
        let prop = match s {
            Soil::Topsoil => {
                soil::root(Vec3::new(0.0, 1.5, 0.4), Vec3::new(0.3, 0.9, 0.95), 0.06, 3)
            }
            Soil::Clay => soil::bone(0.5),
            Soil::Sand => soil::shell(0.32),
            Soil::Mud => soil::worm(0.2),
            Soil::Gravel => soil::rock(0.3, 9),
            Soil::Rock => soil::crystals(0.5, 2),
        };
        let at = if s == Soil::Topsoil {
            c
        } else {
            c + Vec3::new(0.3, 0.86, 0.5)
        };
        m.append_at(
            &prop,
            Affine3A::from_rotation_translation(Quat::from_rotation_y(0.5), at),
        );
    }
    m.append_at(
        &soil::worm(1.0),
        Affine3A::from_scale_rotation_translation(
            Vec3::splat(1.6),
            Quat::from_rotation_y(0.4),
            Vec3::new(-5.0, 0.0, 1.5),
        ),
    );
    let lawn = mole_art::mesh::Surface::new(palette::GRASS, mole_art::Material::Soft);
    let h = 14.0;
    m.panel(
        [
            Vec3::new(-h, 0.0, h),
            Vec3::new(h, 0.0, h),
            Vec3::new(h, 0.0, -h),
            Vec3::new(-h, 0.0, -h),
        ],
        lawn,
    );
    ao::bake(&mut m, 0.12, 0.9, 0.8);
    Scene {
        gadgets: vec![],
        mood: Mood::garden(),
        fixed: m,
        loose: vec![],
        batches: vec![],
        actors: vec![],
        emitters: vec![],
        sonar: None,
        camera: (Vec3::new(0.0, 0.9, 0.0), 0.2, 0.2, 13.0),
        inside: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The limits in ART_DIRECTION.md, checked on every scene.
    #[test]
    fn scenes_stay_inside_the_budget() {
        for name in NAMES {
            let s = build(name);
            let tris = s.fixed.triangle_count()
                + s.batches.iter().map(Mesh::triangle_count).sum::<usize>()
                + s.actors
                    .iter()
                    .map(|a| a.character.mesh.triangle_count())
                    .sum::<usize>();
            println!("{name}: {tris} triangles, {} loose parts", s.loose.len());
            assert!(tris < 150_000, "{name} has {tris} triangles");
            for a in &s.actors {
                let n = a.character.mesh.triangle_count();
                assert!(n <= 4_000, "{:?} has {n} triangles", a.character.kind);
            }
        }
    }
}
