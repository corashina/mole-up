//! The guard dog: all chest and nose. Same foot-first solver as the people.

use super::motion::{blink, key, keys, phase, tread, wave};
use super::rig::{Step, euler, moved, side, sided, span};
use super::shape::{HALF, Ring, Sculpt, refine, toward};
use super::{Action, Joint, Turn};
use crate::ao;
use crate::mesh::{Material, Mesh, Surface};
use crate::palette as pal;
use crate::shader::MAX_JOINTS;
use glam::{Affine3A, Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const BODY: u8 = 1;
const HEAD: u8 = 2;
const LIDS: u8 = 3;
const JAW: u8 = 4;
const EAR: [u8; 2] = [5, 6];
const TAIL: u8 = 7;
/// Front left, front right, back left, back right.
const LEG: [u8; 4] = [8, 9, 10, 11];
const PAW: [u8; 4] = [12, 13, 14, 15];

const MIDDLE: Vec3 = vec3(0.0, 0.47, -0.05);
const NECK: Vec3 = vec3(0.0, 0.68, 0.30);
const EYES: Vec3 = vec3(0.088, 0.905, 0.555);
const HINGE: Vec3 = vec3(0.0, 0.70, 0.46);
const EARS: Vec3 = vec3(0.135, 0.935, 0.40);
const RUMP: Vec3 = vec3(0.0, 0.60, -0.36);
const HIPS: [Vec3; 2] = [vec3(0.175, 0.37, 0.17), vec3(0.145, 0.38, -0.27)];
const ANKLE: f32 = 0.07;
const SOLE: (f32, f32) = (0.12, 0.07);

/// Where the joints of a four-legged animal are, standing at rest.
pub(crate) struct Build {
    pub middle: Vec3,
    pub neck: Vec3,
    pub eyes: Vec3,
    pub hinge: Vec3,
    pub ears: Vec3,
    pub rump: Vec3,
    /// Front and back.
    pub hips: [Vec3; 2],
    pub ankle: f32,
    /// How far a paw reaches in front of and behind its joint.
    pub sole: (f32, f32),
}

const DOG: Build = Build {
    middle: MIDDLE,
    neck: NECK,
    eyes: EYES,
    hinge: HINGE,
    ears: EARS,
    rump: RUMP,
    hips: HIPS,
    ankle: ANKLE,
    sole: SOLE,
};

impl Build {
    pub fn hip(&self, i: usize) -> Vec3 {
        sided(self.hips[i / 2], i % 2)
    }
    pub fn paw(&self, i: usize) -> Vec3 {
        self.hip(i).with_y(self.ankle)
    }
}

fn hip(i: usize) -> Vec3 {
    DOG.hip(i)
}
fn paw(i: usize) -> Vec3 {
    DOG.paw(i)
}

pub fn joints() -> Vec<Joint> {
    skeleton(&DOG)
}

/// The joints that [`solve`] moves.
pub(crate) fn skeleton(b: &Build) -> Vec<Joint> {
    let j = |name, parent: u8, pivot| Joint {
        name,
        parent: Some(parent),
        pivot,
    };
    let mut v = vec![
        Joint {
            name: "root",
            parent: None,
            pivot: Vec3::ZERO,
        },
        j("body", 0, b.middle),
        j("head", BODY, b.neck),
        j("eyelids", HEAD, b.eyes.with_x(0.0)),
        j("jaw", HEAD, b.hinge),
        j("ear_left", HEAD, b.ears),
        j("ear_right", HEAD, sided(b.ears, 1)),
        j("tail", BODY, b.rump),
    ];
    for (i, n) in [
        "leg_front_left",
        "leg_front_right",
        "leg_back_left",
        "leg_back_right",
    ]
    .into_iter()
    .enumerate()
    {
        v.push(j(n, 0, b.hip(i)));
    }
    for (i, n) in [
        "paw_front_left",
        "paw_front_right",
        "paw_back_left",
        "paw_back_right",
    ]
    .into_iter()
    .enumerate()
    {
        v.push(j(n, 0, b.paw(i)));
    }
    v
}

pub fn mesh() -> Mesh {
    let fur = pal::WOOD_LIGHT;
    let pale = pal::TRIM_CREAM;
    let coat = |j| Surface::new(fur, Material::Fur).joint(j);
    let paint = |c, j| Surface::paint(c).joint(j);
    let shiny = |c, j| Surface::new(c, Material::Shiny).joint(j);
    let mut m = Mesh::new();

    // Barrel: slices along the body, front to the top of the list.
    let slices: Vec<Ring> = refine(
        &[
            [-0.43, 0.01, 0.01, 0.0, -0.52],
            [-0.39, 0.12, 0.12, 0.0, -0.52],
            [-0.27, 0.175, 0.165, 0.0, -0.50],
            [-0.05, 0.195, 0.185, 0.0, -0.50],
            [0.14, 0.290, 0.285, 0.0, -0.465],
            [0.30, 0.245, 0.255, 0.0, -0.51],
            [0.40, 0.14, 0.15, 0.0, -0.58],
            [0.45, 0.01, 0.01, 0.0, -0.61],
        ],
        12,
    );
    let mut barrel = Mesh::new();
    // The angle starts at +X and runs through the belly after the turn below.
    // A dark saddle sits a little off centre on the back.
    barrel.loft(&slices, 18, coat(BODY), &|r, q| match (r, q) {
        (9.., _) => fur,
        (_, 3..6) | (7.., 2..7) => pale,
        (3, 11..15) | (4, 10..16) | (5, 10..17) | (6, 12..16) => pal::HAIR_DARK,
        _ => fur,
    });
    barrel.transform_from(0, Affine3A::from_rotation_x(FRAC_PI_2));
    m.append(&barrel);
    // Collar with a bone tag.
    let tilt = Quat::from_rotation_x(0.75);
    let collar: Vec<Vec3> = (0..14)
        .map(|j| {
            let (s, c) = (TAU * j as f32 / 14.0).sin_cos();
            vec3(0.0, 0.645, 0.315) + tilt * vec3(0.185 * c, 0.0, 0.185 * s)
        })
        .collect();
    m.hoop(&collar, 0.030, 6, shiny(pal::DOOR_RED, BODY));
    let b = vec3(0.0, 0.485, 0.468);
    let bone = shiny(pal::PIPE_GAS, BODY);
    m.limb(
        &[(b - Vec3::X * 0.035, 0.015), (b + Vec3::X * 0.035, 0.015)],
        6,
        bone,
    );
    for (x, y) in [
        (-0.045f32, 0.014f32),
        (-0.045, -0.014),
        (0.045, 0.014),
        (0.045, -0.014),
    ] {
        m.ball(
            b + vec3(x, y, 0.0),
            vec3(0.019, 0.019, 0.015),
            Quat::IDENTITY,
            3,
            bone,
        );
    }

    // Head: domed skull, long broad muzzle, heavy flews.
    let mut face = Mesh::new();
    face.ball(
        vec3(0.0, 0.845, 0.42),
        vec3(0.165, 0.150, 0.175),
        Quat::IDENTITY,
        7,
        coat(HEAD),
    );
    face.ball(
        vec3(0.0, 0.775, 0.60),
        vec3(0.128, 0.088, 0.15),
        Quat::from_rotation_x(0.08),
        7,
        paint(pale, HEAD),
    );
    m.limb(
        &[
            (vec3(0.0, 0.60, 0.24), 0.155),
            (vec3(0.0, 0.79, 0.37), 0.145),
        ],
        10,
        coat(HEAD),
    );
    m.append(&face);
    for i in 0..2 {
        m.ball(
            vec3(0.082 * side(i), 0.715, 0.615),
            vec3(0.062, 0.085, 0.105),
            Quat::from_rotation_z(0.18 * side(i)),
            5,
            paint(pale, HEAD),
        );
        for (x, y, z) in [
            (0.126f32, 0.74f32, 0.69f32),
            (0.138, 0.715, 0.66),
            (0.134, 0.745, 0.645),
        ] {
            m.dome(
                vec3(x * side(i), y, z - 0.015),
                Vec3::splat(0.009),
                toward(vec3(side(i), 0.0, 0.3)),
                HALF,
                (1, 6),
                paint(pal::HAIR_DARK, HEAD),
            );
        }
    }
    // The nose.
    m.ball(
        vec3(0.0, 0.838, 0.735),
        vec3(0.092, 0.070, 0.062),
        Quat::from_rotation_x(-0.25),
        7,
        shiny(pal::EYE_DARK, HEAD),
    );
    m.dome(
        vec3(-0.03, 0.880, 0.765),
        vec3(0.028, 0.006, 0.014),
        toward(vec3(-0.2, 0.8, 0.6)),
        HALF,
        (1, 8),
        Surface::new(pal::EYE_WHITE, Material::Glow).joint(HEAD),
    );
    // A dark patch round the small eye.
    m.dome(
        vec3(-0.092, 0.895, 0.505),
        vec3(0.074, 0.070, 0.080),
        toward(vec3(-0.45, 0.15, 1.0)),
        1.7,
        (3, 11),
        Surface::new(pal::HAIR_DARK, Material::Fur).joint(HEAD),
    );
    for i in 0..2 {
        let (c, r) = (sided(EYES, i), [0.062, 0.052][i]);
        m.dome(
            c,
            Vec3::splat(r),
            toward(vec3(0.15 * side(i), 0.1, 1.0)),
            1.75,
            (3, 12),
            shiny(pal::EYE_WHITE, HEAD),
        );
        let d = vec3(-0.16 * side(i), -0.02, 1.0).normalize();
        let p = r * 0.46;
        m.dome(
            c + d * r * 0.92,
            vec3(p, r * 0.10, p),
            toward(d),
            HALF,
            (2, 10),
            shiny(pal::EYE_DARK, HEAD),
        );
        let g = (d + vec3(-0.17, 0.2, 0.0)).normalize();
        m.dome(
            c + g * r * 0.985,
            vec3(p, r * 0.2, p) * 0.33,
            toward(g),
            HALF,
            (1, 6),
            Surface::new(pal::EYE_WHITE, Material::Glow).joint(HEAD),
        );
        let lid = if i == 0 {
            fur.shade(0.86)
        } else {
            pal::HAIR_DARK.shade(1.25)
        };
        let turn = Quat::from_rotation_z(-0.22 * side(i)) * Quat::from_rotation_x(-0.42);
        let from = m.vertices.len();
        m.dome(
            c,
            Vec3::splat(r * 1.15),
            turn,
            1.62,
            (3, 12),
            paint(lid, LIDS),
        );
        m.tint_from(from, |p, k| {
            if (turn.inverse() * (p - c)).y < 0.13 * r {
                k.shade(0.62)
            } else {
                k
            }
        });
        // Worried brows are part of the skull.
        m.ball(
            c + vec3(0.0, r * 1.12, -0.01),
            vec3(0.042, 0.018, 0.022),
            Quat::from_rotation_z(-0.35 * side(i)),
            4,
            Surface::new(lid, Material::Fur).joint(HEAD),
        );
    }
    // Jaw stuck out in front, two proud teeth and a tongue.
    m.ball(
        vec3(0.0, 0.668, 0.615),
        vec3(0.098, 0.044, 0.155),
        Quat::from_rotation_x(-0.10),
        6,
        paint(pale.mix(pal::ROOT, 0.35), JAW),
    );
    m.ball(
        vec3(0.0, 0.698, 0.610),
        vec3(0.080, 0.024, 0.125),
        Quat::from_rotation_x(-0.10),
        5,
        paint(pal::ROOF_PLUM, JAW),
    );
    for (x, h) in [(0.055f32, 0.058f32), (-0.058, 0.045)] {
        m.limb(
            &[
                (vec3(x, 0.695, 0.735), 0.017),
                (vec3(x * 1.02, 0.695 + h, 0.745), 0.009),
            ],
            6,
            shiny(pal::BONE, JAW),
        );
    }
    m.limb(
        &[
            (vec3(0.085, 0.705, 0.62), 0.026),
            (vec3(0.145, 0.690, 0.655), 0.030),
            (vec3(0.165, 0.625, 0.665), 0.030),
        ],
        6,
        paint(pal::WORM, JAW),
    );

    // Ears that do not match.
    for i in 0..2 {
        let c = [pal::HAIR_GINGER, pal::HAIR_DARK][i];
        let long = [0.29, 0.25][i];
        let mut ear = Mesh::new();
        let ring =
            |t: f32, w: f32, d: f32| -> Ring { [-long * t, d, w, 0.012 * (t * PI).sin(), 0.0] };
        let r = [
            ring(1.05, 0.0, 0.0),
            ring(1.0, 0.045, 0.014),
            ring(0.82, 0.075, 0.019),
            ring(0.5, 0.070, 0.018),
            ring(0.18, 0.048, 0.018),
            ring(-0.05, 0.030, 0.020),
            ring(-0.14, 0.0, 0.0),
        ];
        ear.loft(
            &r,
            10,
            Surface::new(c, Material::Fur).joint(EAR[i]),
            &|_, _| c,
        );
        let hang = Quat::from_rotation_z(0.32 * side(i)) * Quat::from_rotation_x(0.12);
        m.append_at(
            &ear,
            Affine3A::from_rotation_translation(hang, sided(EARS, i)),
        );
    }
    m.limb(
        &[
            (RUMP + vec3(0.0, -0.02, 0.05), 0.050),
            (RUMP + vec3(0.0, 0.05, -0.055), 0.042),
            (RUMP + vec3(0.0, 0.135, -0.085), 0.026),
        ],
        7,
        coat(TAIL),
    );
    ao::bake(&mut m, 0.045, 0.28, 0.5);

    for i in 0..4 {
        let (h, p) = (hip(i), paw(i));
        let r = if i < 2 {
            (0.088, 0.062)
        } else {
            (0.095, 0.052)
        };
        let haunch = std::iter::once((h + Vec3::Y * r.0 * 0.6, r.0 * 0.78));
        let path: Vec<_> = haunch
            .chain([0.0f32, 0.35, 0.7, 1.0].map(|t| (h.lerp(p, t), r.0 + (r.1 - r.0) * t.sqrt())))
            .collect();
        m.limb_painted(&path, 9, coat(LEG[i]), &|k| if k == 3 { pale } else { fur });
        let at = p.with_y(0.0);
        let s = Surface::new(pale, Material::Fur).joint(PAW[i]);
        m.foot(
            at,
            &[
                (-0.075, 0.0, 0.03),
                (-0.07, 0.052, 0.075),
                (-0.01, 0.075, 0.115),
                (0.06, 0.085, 0.09),
                (0.10, 0.07, 0.06),
                (0.115, 0.0, 0.03),
            ],
            9,
            s,
            &|_, _| pale,
        );
        for x in [-0.052f32, 0.0, 0.052] {
            m.dome(
                at + vec3(x, 0.034, 0.098 - x.abs() * 0.35),
                vec3(0.029, 0.036, 0.033),
                toward(vec3(x * 3.0, 0.15, 1.0)),
                1.9,
                (2, 7),
                s,
            );
        }
    }
    m
}

pub(crate) struct Pose {
    pub shift: Vec3,
    pub lean: Vec3,
    pub stretch: f32,
    pub head: Vec3,
    pub head_shift: Vec3,
    pub jaw: f32,
    /// Each ear: lift outwards, then swing forward.
    pub ears: [(f32, f32); 2],
    pub tail: Vec3,
    pub lids: f32,
    pub feet: [Step; 4],
}

impl Pose {
    /// Stands still and blinks.
    pub fn stand(t: f32) -> Self {
        Self {
            shift: Vec3::ZERO,
            lean: Vec3::ZERO,
            stretch: 1.0,
            head: Vec3::ZERO,
            head_shift: Vec3::ZERO,
            jaw: 0.0,
            ears: [(0.0, 0.0); 2],
            tail: Vec3::ZERO,
            lids: blink(t),
            feet: [Step::default(); 4],
        }
    }
}

pub fn turns(action: Action, t: f32) -> [Turn; MAX_JOINTS] {
    solve(&DOG, &pose(action, t))
}

pub(crate) fn turned(s: &Pose) -> [Turn; MAX_JOINTS] {
    solve(&DOG, s)
}

pub(crate) fn pose(action: Action, t: f32) -> Pose {
    let mut s = Pose::stand(t);
    match action {
        Action::Idle => {
            // Panting, wagging, puzzled head tilts.
            let pant = wave(t, 0.42, 0.0);
            let breath = wave(t, 2.1, 0.0);
            let look = keys(
                phase(t, 5.4),
                &[
                    (0.0, [0.0, 0.0]),
                    (0.25, [0.0, 0.0]),
                    (0.29, [0.15, 0.36]),
                    (0.50, [0.15, 0.32]),
                    (0.55, [-0.40, -0.10]),
                    (0.82, [-0.35, -0.08]),
                    (0.88, [0.0, 0.0]),
                    (1.0, [0.0, 0.0]),
                ],
            );
            s.shift.y = 0.004 * pant;
            s.stretch = 1.0 + 0.012 * breath;
            s.head = vec3(0.03 * pant, look[0], look[1]);
            s.jaw = 0.16 + 0.07 * pant;
            let flick = key(
                phase(t, 2.9),
                &[
                    (0.0, 0.0),
                    (0.6, 0.0),
                    (0.63, 0.5),
                    (0.67, -0.12),
                    (0.72, 0.05),
                    (0.78, 0.0),
                    (1.0, 0.0),
                ],
            );
            s.ears = [
                (0.05 * pant + 0.3 * look[1].abs(), 0.0),
                (0.05 * pant + flick, 0.0),
            ];
            s.tail = vec3(0.0, 0.0, 0.55 * wave(t, 0.38, 0.0));
            s.lean.y = 0.018 * wave(t, 0.38, 0.06);
        }
        Action::Walk => {
            let p = phase(t, 0.62);
            let a = TAU * p;
            for (i, d) in [0.0f32, 0.5, 0.52, 0.02].into_iter().enumerate() {
                s.feet[i] = tread((p + d).fract(), 0.11, 0.07);
                s.feet[i].out = 0.0;
            }
            s.shift.y = -0.018 * (2.0 * a - 0.9).cos();
            s.lean = vec3(0.045 * (2.0 * a).sin(), 0.05 * a.cos(), -0.07 * a.sin());
            s.head = vec3(
                0.06 + 0.08 * (2.0 * a - 1.2).sin(),
                -0.05 * a.cos(),
                0.06 * (a - 0.5).sin(),
            );
            s.jaw = 0.10 + 0.05 * (2.0 * a - 1.0).sin();
            for i in 0..2 {
                s.ears[i] = (
                    0.22 + 0.26 * (2.0 * a - 2.0).sin(),
                    0.10 * (2.0 * a - 1.4).cos(),
                );
            }
            s.tail = vec3(-0.2, 0.0, 0.40 * (a - 0.6).sin());
        }
        Action::Alert => {
            // A pointer's pose: one paw up, ears up, tail stiff.
            let p = phase(t, 3.2);
            let look = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.05, 0.55),
                    (0.08, 0.47),
                    (0.38, 0.47),
                    (0.44, -0.60),
                    (0.47, -0.50),
                    (0.82, -0.50),
                    (0.87, 0.07),
                    (0.91, 0.0),
                    (1.0, 0.0),
                ],
            );
            let growl = 0.004 * wave(t, 0.09, 0.0);
            let hop = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.88, 0.0),
                    (0.92, -0.6),
                    (0.96, 1.0),
                    (0.985, -0.2),
                    (1.0, 0.0),
                ],
            );
            s.lean = vec3(-0.10, 0.0, 0.03 + growl);
            s.shift = vec3(-0.015, 0.02 * hop.max(0.0), 0.02);
            s.stretch = 1.03 + 0.05 * hop;
            s.head = vec3(-0.06, look, 0.30 * look);
            s.head_shift = vec3(0.0, 0.03, 0.0);
            s.jaw = 0.02;
            let late = key(
                (p - 0.02).rem_euclid(1.0),
                &[
                    (0.0, 0.0),
                    (0.05, 0.4),
                    (0.10, 0.0),
                    (0.44, -0.4),
                    (0.49, 0.0),
                    (1.0, 0.0),
                ],
            );
            s.ears = [
                (2.05 + 0.4 * late + 0.10 * hop, 0.15),
                (1.75 - 0.4 * late + 0.10 * hop, 0.15),
            ];
            s.tail = vec3(0.25, 0.0, 0.06 * wave(t, 0.16, 0.0));
            s.lids = -0.5;
            s.feet[0].at = vec3(-0.02, 0.12 + 0.008 * wave(t, 0.8, 0.0), 0.09);
            s.feet[0].pitch = 0.75;
            s.feet[1].at.x = 0.05;
        }
        Action::Work => {
            let p = phase(t, 3.4);
            // 1 while digging, 0 while sniffing.
            let dig = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.42, 0.0),
                    (0.50, 1.0),
                    (0.92, 1.0),
                    (1.0, 0.0),
                ],
            );
            let sniff = 1.0 - dig;
            let d = TAU * phase(t, 0.34);
            let trail = 0.40 * wave(t, 1.36, 0.0) * sniff;
            let snuff = wave(t, 0.17, 0.0) * sniff;
            s.shift = vec3(
                0.05 * trail,
                -0.10 + 0.035 * dig + 0.014 * dig * (2.0 * d).sin(),
                -0.04 * dig,
            );
            s.lean = vec3(0.30 - 0.06 * dig, 0.25 * trail, 0.05 * dig * d.sin());
            s.stretch = 1.0 + 0.02 * dig * (2.0 * d).cos();
            s.head = vec3(
                0.98 - 0.52 * dig + 0.03 * snuff,
                trail,
                0.10 * dig * (d - 0.5).sin(),
            );
            s.jaw = 0.03 + 0.16 * dig;
            let flap = 0.25 * dig * (2.0 * d - 1.2).sin();
            s.ears = [
                (0.15 + flap + 0.10 * snuff, 0.35),
                (0.15 - flap + 0.10 * snuff, 0.35),
            ];
            s.tail = vec3(
                0.0,
                0.0,
                0.5 * wave(t, 0.34 + 0.0, 0.0) * (0.35 + 0.65 * dig),
            );
            s.lids = 0.18;
            for i in 0..2 {
                // Reach forward, claw down and back.
                let a = d + PI * i as f32;
                s.feet[i].at = vec3(
                    -0.05 * side(i) * dig,
                    dig * 0.15 * (0.5 + 0.5 * a.sin()).powi(2),
                    0.03 + dig * (0.12 + 0.13 * a.cos()),
                );
                s.feet[i].pitch = 0.55 * dig * a.sin();
                s.feet[i + 2].at = vec3(0.045 * side(i), 0.0, -0.03);
                s.feet[i + 2].out = 0.25;
            }
            s.feet[0].at.x += 0.03 * sniff;
            s.feet[1].at.x -= 0.03 * sniff;
        }
        Action::Panic => {
            // Tail down, ears flying, legs a blur.
            let p = phase(t, 0.32);
            let a = TAU * p;
            for (i, d) in [0.0f32, 0.12, 0.5, 0.62].into_iter().enumerate() {
                let b = a + TAU * d;
                let up = b.sin().max(0.0);
                s.feet[i].at = vec3(0.0, 0.10 * up * up, 0.13 * b.cos());
                s.feet[i].pitch = 0.5 * up;
            }
            s.shift.y = 0.03 + 0.03 * a.sin();
            s.lean = vec3(
                -0.10 + 0.13 * (a - 0.6).cos(),
                0.08 * wave(t, 0.96, 0.0),
                0.06 * wave(t, 0.64, 0.0),
            );
            s.stretch = 1.0 + 0.05 * a.sin();
            s.head = vec3(
                -0.12 + 0.10 * (a - 1.2).cos(),
                0.35 * wave(t, 1.3, 0.0),
                0.12 * wave(t, 0.64, 0.05),
            );
            s.jaw = 0.42 + 0.08 * a.sin();
            s.ears = [
                (1.0 + 0.45 * (a - 1.4).sin(), -0.5),
                (1.0 + 0.45 * (a - 1.9).sin(), -0.5),
            ];
            s.tail = vec3(-1.5, 0.0, 0.25 * wave(t, 0.16, 0.0));
            s.lids = -0.5;
        }
        Action::WindUp => {
            crouch(
                &mut s,
                key(t.max(0.0), &[(0.0, 0.0), (0.3, 1.0), (1e6, 1.0)]),
                t,
            );
        }
        Action::Strike => {
            // Up and forward with the paws together, a heavy landing, then panting.
            let t = t.max(0.0);
            crouch(&mut s, key(t, &[(0.0, 1.0), (0.12, 0.0), (1e6, 0.0)]), 0.0);
            let air = key(t, &[(0.0, 0.0), (0.16, 1.0), (0.34, 0.0), (1e6, 0.0)]);
            let nose = key(
                t,
                &[
                    (0.0, 0.0),
                    (0.12, -0.45),
                    (0.34, 0.32),
                    (0.5, 0.15),
                    (0.9, 0.0),
                    (1e6, 0.0),
                ],
            );
            let squash = key(
                t,
                &[
                    (0.0, 0.0),
                    (0.14, 0.12),
                    (0.34, -0.05),
                    (0.40, -0.14),
                    (0.65, 0.0),
                    (1e6, 0.0),
                ],
            );
            let tired = key(t, &[(0.0, 0.0), (0.6, 0.0), (0.9, 1.0), (1e6, 1.0)]);
            let pant = wave(t, 0.36, 0.0) * tired;
            s.shift += vec3(0.0, 0.38 * air - 0.05 * tired, 0.10 * air);
            s.lean.x += nose;
            s.stretch += squash + 0.015 * pant;
            s.head += vec3(-0.6 * nose + 0.18 * tired + 0.03 * pant, 0.0, 0.0);
            s.jaw += 0.45 * air + 0.24 * tired + 0.08 * pant;
            for e in &mut s.ears {
                *e = (e.0 + 1.4 * air, e.1 - 0.4 * air);
            }
            for (i, f) in s.feet.iter_mut().enumerate() {
                let front = if i < 2 { 1.0 } else { -1.0 };
                f.at += vec3(0.0, 0.36 * air, air * (0.10 + 0.17 * front));
                f.pitch = if i < 2 { -0.7 } else { 0.9 } * air;
            }
            s.lids += 0.25 * tired;
        }
        Action::Point => {
            // Barking: every bark throws the front up.
            let p = phase(t, 0.42);
            let bark = key(
                p,
                &[
                    (0.0, 0.0),
                    (0.12, 1.0),
                    (0.38, 0.25),
                    (0.6, 0.0),
                    (1.0, 0.0),
                ],
            );
            s.lean = vec3(-0.06 - 0.10 * bark, 0.0, 0.0);
            s.shift = vec3(0.0, 0.025 * bark, 0.03);
            s.stretch = 1.02 + 0.05 * bark;
            s.head = vec3(-0.05 - 0.28 * bark, 0.0, 0.0);
            s.head_shift = vec3(0.0, 0.02, 0.03 * bark);
            s.jaw = 0.05 + 0.55 * bark;
            s.ears = [(1.3 + 0.5 * bark, 0.1); 2];
            s.tail = vec3(0.35, 0.0, 0.25 * wave(t, 0.21, 0.0));
            s.lids = -0.45;
        }
        Action::Dazed => {
            // Sitting down with a head that goes round and round.
            let (a, b) = (wave(t, 1.3, 0.0), wave(t, 1.3, 0.325));
            s.lean = vec3(-0.30, 0.0, 0.05 * a);
            s.shift = vec3(0.02 * a, -0.09, -0.03);
            s.head = vec3(0.30 + 0.20 * b, 0.15 * a, 0.32 * a);
            s.jaw = 0.22 + 0.05 * b;
            s.ears = [(0.15 + 0.2 * b, 0.0), (0.15 - 0.2 * b, 0.0)];
            s.tail = vec3(-0.6, 0.0, 0.1 * a);
            s.lids = 0.6 + 0.1 * wave(t, 0.65, 0.0);
            for i in 0..2 {
                s.feet[i].at.x = 0.05 * side(i);
                s.feet[i + 2].at = vec3(0.05 * side(i), 0.0, 0.10);
                s.feet[i + 2].out = 0.35;
            }
        }
        // `super::turns` gives these moves to others only.
        _ => {}
    }
    s
}

/// Chest on the lawn, rump up and wiggling. `k` runs from 0 to 1.
fn crouch(s: &mut Pose, k: f32, t: f32) {
    let wiggle = k * wave(t, 0.24, 0.0);
    s.shift = vec3(0.02 * wiggle, -0.09, -0.05) * vec3(1.0, k, k);
    s.lean = vec3(0.26 * k, 0.07 * wiggle, 0.03 * wiggle);
    s.head = vec3(-0.30 * k, 0.0, 0.0);
    s.jaw = 0.10 * k;
    s.ears = [(-0.10 * k, -0.45 * k); 2];
    s.tail = vec3(0.45 * k, 0.0, 0.45 * wiggle);
    s.lids = s.lids * (1.0 - k) - 0.30 * k;
    for i in 0..2 {
        s.feet[i].at = vec3(0.03 * side(i), 0.0, 0.13) * k;
        s.feet[i + 2].at = vec3(0.02 * side(i), 0.0, -0.04) * k;
    }
}

pub(crate) fn solve(b: &Build, s: &Pose) -> [Turn; MAX_JOINTS] {
    let mut out = [Turn::default(); MAX_JOINTS];
    let w = s.stretch.powf(-0.5);
    let body = Turn {
        rot: euler(s.lean),
        shift: s.shift,
        scale: vec3(w, s.stretch, w),
    };
    out[BODY as usize] = body;
    out[HEAD as usize] = Turn {
        rot: euler(s.head),
        shift: s.head_shift,
        ..Turn::default()
    };
    out[LIDS as usize].rot = Quat::from_rotation_x(s.lids.clamp(-0.55, 1.0) * 1.15);
    out[JAW as usize].rot = Quat::from_rotation_x(s.jaw);
    for i in 0..2 {
        let (up, fore) = s.ears[i];
        out[EAR[i] as usize].rot =
            Quat::from_rotation_z(up * side(i)) * Quat::from_rotation_x(-fore);
    }
    out[TAIL as usize].rot = euler(s.tail);
    for i in 0..4 {
        let f = s.feet[i];
        let rot = euler(vec3(f.pitch, f.out * side(i % 2), 0.0));
        let tip = f.pitch.sin();
        let lift = (b.sole.0 * tip).max(-b.sole.1 * tip) + b.ankle * (f.pitch.cos() - 1.0);
        let foot = Turn {
            rot,
            shift: f.at + Vec3::Y * lift,
            scale: Vec3::ONE,
        };
        out[PAW[i] as usize] = foot;
        let (a0, b0) = (b.hip(i), b.paw(i));
        out[LEG[i] as usize] = span(
            a0,
            b0,
            moved(&body, b.middle, a0),
            moved(&foot, b0, b0),
            Vec3::Z,
        );
    }
    out
}
