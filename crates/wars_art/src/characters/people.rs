//! The two-legged cast. Each character is measured by a [`Rig`] and modelled
//! around it with arms and legs hanging straight down.

mod camper;
mod dog_owner;
mod farmer;
mod gardener;
mod grandpa;
mod homeowner;
mod millionaire;
mod pensioner;
mod pest;
mod player;
mod son;
mod surfer;
mod tv_fan;

pub use camper::{CAMPER, camper};
pub use dog_owner::{DOG_OWNER, dog_owner};
pub use farmer::{FARMER, farmer};
pub use gardener::{GARDENER, gardener};
pub use grandpa::{GRANDPA, grandpa};
pub use homeowner::{HOMEOWNER, homeowner};
pub use millionaire::{MILLIONAIRE, millionaire};
pub use pensioner::{PENSIONER, pensioner};
pub use pest::{PEST, pest_controller};
pub use player::{PLAYER, player};
pub use son::{SON, son};
pub use surfer::{SURFER, surfer};
pub use tv_fan::{TV_FAN, tv_fan};

use super::rig::*;
use super::shape::{HALF, Ring, Sculpt, refine, toward};
use crate::ao;
use crate::mesh::{Material, Mesh, Surface};
use crate::palette::{self as pal, Rgb};
use glam::{Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

const fn cloth(c: Rgb) -> Surface {
    Surface::new(c, Material::Cloth)
}
const fn fur(c: Rgb) -> Surface {
    Surface::new(c, Material::Fur)
}
const fn shiny(c: Rgb) -> Surface {
    Surface::new(c, Material::Shiny)
}
const fn glow(c: Rgb) -> Surface {
    Surface::new(c, Material::Glow)
}
const fn paint(c: Rgb) -> Surface {
    Surface::paint(c)
}

/// Soft contact shade on the trunk and head, before the limbs are added.
#[inline(never)]
fn contact(m: &mut Mesh, strength: f32) {
    ao::bake(m, 0.045, 0.3, strength);
}

/// A closed band of angle around +Z, for coats open at the front.
fn open_front(gap: f32) -> (f32, f32) {
    (0.25 * TAU + gap, 1.25 * TAU - gap)
}

/// A ball bent into a head: fuller at the jowls and a little lopsided.
#[inline(never)]
fn skull(c: Vec3, r: Vec3, jowl: f32, skew: f32, detail: u32, s: Surface) -> Mesh {
    let mut m = Mesh::new();
    m.ball(c, r, Quat::IDENTITY, detail, s);
    m.bend_from(0, |p| {
        let q = (p - c) / r;
        let low = (0.35 - q.y).clamp(0.0, 1.35) / 1.35;
        let low = low * low * (3.0 - 2.0 * low);
        let k = 1.0 + jowl * low;
        c + vec3(q.x * k + skew * q.y, q.y, q.z * (1.0 + 0.45 * jowl * low)) * r
    });
    m
}

/// Soft patch of colour painted into the face itself.
#[inline(never)]
fn flush(m: &mut Mesh, at: Vec3, r: Vec3, c: Rgb, k: f32) {
    m.tint_from(0, |p, c0| {
        let d = ((p - at) / r).length();
        c0.mix(c, k * (1.4 * (1.0 - d)).clamp(0.0, 1.0))
    });
}

struct Eyes {
    /// Left and right radius; unequal eyes are funnier.
    r: [f32; 2],
    /// Pupil size compared with the eye.
    pupil: f32,
    /// Where the pupils look, and how far they turn towards the nose.
    look: Vec2,
    cross: f32,
    lid: Rgb,
    /// How far the lids stand open, in radians above the middle.
    open: f32,
    bags: bool,
}

#[inline(never)]
fn eyes(m: &mut Mesh, rig: &Rig, e: Eyes) {
    for i in 0..2 {
        let (c, r) = (sided(rig.eyes, i), e.r[i]);
        let ball = Vec3::splat(r);
        m.dome(
            c,
            ball,
            toward(vec3(0.12 * side(i), 0.0, 1.0)),
            1.75,
            (3, 11),
            shiny(pal::EYE_WHITE).joint(HEAD),
        );
        let d = vec3(e.look.x - e.cross * side(i), e.look.y, 1.0).normalize();
        let p = r * e.pupil;
        m.dome(
            c + d * r * 0.92,
            vec3(p, r * 0.10, p),
            toward(d),
            HALF,
            (2, 10),
            shiny(pal::EYE_DARK).joint(HEAD),
        );
        let glint = (d + vec3(-0.17, 0.2, 0.0)).normalize();
        m.dome(
            c + glint * r * 0.985,
            vec3(p, r * 0.2, p) * 0.32,
            toward(glint),
            HALF,
            (1, 6),
            glow(pal::EYE_WHITE).joint(HEAD),
        );
        let up = Quat::from_rotation_x(-e.open);
        let from = m.vertices.len();
        m.dome(c, ball * 1.15, up, 1.62, (3, 11), paint(e.lid).joint(LIDS));
        // A darker lash line at the rim.
        let edge = 0.14 * r;
        m.tint_from(from, |p, c0| {
            if (up.inverse() * (p - c)).y < edge {
                c0.shade(0.62)
            } else {
                c0
            }
        });
        if e.bags {
            m.dome(
                c,
                ball * 1.07,
                Quat::from_rotation_x(PI + 0.55),
                1.5,
                (2, 11),
                paint(e.lid.shade(0.95)).joint(HEAD),
            );
        }
    }
}

/// A chunky hand. `curl` 1 is a fist round a handle through `grip` running
/// along Z; 0 is an open mitt. `k` scales it; 1 is already large.
#[inline(never)]
fn hand(m: &mut Mesh, grip: Vec3, i: usize, k: f32, curl: f32, s: Surface) {
    let at = |x: f32, y: f32, z: f32| grip + vec3(x * side(i), y, z) * k;
    m.ball(
        at(0.05, 0.035, 0.0),
        vec3(0.048, 0.082, 0.088) * k,
        Quat::IDENTITY,
        5,
        s,
    );
    for (n, z) in [0.062f32, 0.0, -0.062].into_iter().enumerate() {
        let long = [0.96, 1.08, 0.9][n];
        let open = [(0.05, -0.01), (0.05, -0.085), (0.035, -0.15 * long)];
        let shut = [(0.055, -0.01), (0.012, -0.068), (-0.048, -0.028)];
        let p: [Vec3; 3] = std::array::from_fn(|j| {
            let (a, b) = (open[j], shut[j]);
            at(
                a.0 + (b.0 - a.0) * curl,
                a.1 + (b.1 - a.1) * curl,
                z * (1.0 + 0.25 * (1.0 - curl) * j as f32 * 0.5),
            )
        });
        let r = 0.034 * k;
        m.limb(&[(p[0], r), (p[1], r * 1.06), (p[2], r * 0.94)], 5, s);
    }
    let r = 0.034 * k;
    let tip = if curl > 0.5 {
        at(-0.062, 0.035, 0.03)
    } else {
        at(-0.045, -0.02, 0.135)
    };
    m.limb(
        &[
            (at(0.03, 0.075, 0.05), r),
            (at(-0.028, 0.055, 0.088), r * 1.1),
            (tip, r * 0.95),
        ],
        5,
        s,
    );
}

/// Upper arm with a shoulder ball, and a sleeve reaching down the forearm.
struct Sleeve {
    r: (f32, f32, f32),
    /// Share of the forearm that is covered.
    long: f32,
    cloth: Surface,
    cuff: Rgb,
    skin: Surface,
    wrist: f32,
}

#[inline(never)]
fn arm(m: &mut Mesh, rig: &Rig, i: usize, v: &Sleeve, stripes: &dyn Fn(usize) -> Rgb) {
    let (a, e, g) = (sided(rig.shoulder, i), rig.elbow(i), rig.grip(i));
    let up = v.cloth.joint(ARM[i]);
    // Plain sleeves need fewer slices than striped ones.
    let n = if stripes(0) == stripes(1) { 2 } else { 5 };
    let round = (a + Vec3::Y * v.r.0 * 0.6, v.r.0 * 0.76);
    let path: Vec<_> = std::iter::once(round)
        .chain((0..n).map(|j| {
            let t = j as f32 / (n - 1) as f32;
            (a.lerp(e, t), v.r.0 + (v.r.1 - v.r.0) * t)
        }))
        .collect();
    m.limb_painted(&path, 8, up, &|r| stripes(r.max(1)));
    let fore = |t: f32| e.lerp(g, t);
    let low = v.cloth.joint(FORE[i]);
    let end = v.long;
    let bend = (fore(end * 0.5), (v.r.1 + v.r.2) * 0.5);
    if n == 2 {
        m.limb(&[(e, v.r.1), (fore(end), v.r.2)], 8, low);
    } else {
        m.limb_painted(&[(e, v.r.1), bend, (fore(end), v.r.2)], 8, low, &stripes);
    }
    let y = fore(end).y;
    let (x, z) = (e.x, e.z);
    let ring = |dy: f32, r: f32| -> Ring { [y + dy, r, r, x, z] };
    let c = v.r.2;
    m.loft(
        &[
            ring(-0.03, c * 0.6),
            ring(-0.04, c * 1.15),
            ring(0.004, c * 1.2),
            ring(0.012, c * 0.9),
        ],
        9,
        low,
        &|_, _| v.cuff,
    );
    m.limb(
        &[(fore(end * 0.9), v.wrist), (fore(0.72), v.wrist * 1.02)],
        5,
        v.skin.joint(FORE[i]),
    );
}

/// A straight leg from hip to cuff.
#[inline(never)]
fn leg(
    m: &mut Mesh,
    rig: &Rig,
    i: usize,
    r: (f32, f32),
    s: Surface,
    stripes: &dyn Fn(usize) -> Rgb,
) {
    let (a, b) = (sided(rig.hip, i), rig.foot(i).with_y(rig.cuff));
    let plain = stripes(0) == stripes(1) && stripes(1) == stripes(2);
    // Plain legs only need slices on both sides of the knee, where they bend.
    let knee = (a.y - rig.knee(i).y) / (a.y - b.y);
    let slices: &[f32] = if plain {
        &[0.0, knee - 0.08, knee + 0.08, 1.0]
    } else {
        &[0.0, 0.25, 0.5, 0.75, 1.0]
    };
    let path: Vec<_> = slices
        .iter()
        .map(|&t| (a.lerp(b, t), r.0 + (r.1 - r.0) * t))
        .collect();
    m.limb_painted(&path, 8, s.joint(LEG[i]), stripes);
}

/// One heavy brow across an eye, thick in the middle.
#[inline(never)]
fn brow(m: &mut Mesh, c: Vec3, half: f32, thick: f32, tilt: f32, arch: f32, s: Surface) {
    let at = |x: f32, y: f32, z: f32| c + Quat::from_rotation_z(tilt) * vec3(x * half, y, z);
    m.limb(
        &[
            (at(-1.0, -arch * 0.6, -half * 0.35), thick * 0.62),
            (at(-0.35, arch * 0.6, 0.0), thick),
            (at(0.35, arch * 0.6, 0.0), thick),
            (at(1.0, -arch * 0.6, -half * 0.35), thick * 0.62),
        ],
        5,
        s,
    );
}

/// Mouth laid on the face: dark inside, optional teeth, a lower lip. `smile`
/// lifts the corners (metres), `half` is half the width.
struct Mouth {
    half: f32,
    tall: f32,
    smile: f32,
    lip: Rgb,
    /// Teeth as `(x, width, height, from the top)`.
    teeth: &'static [(f32, f32, f32, bool)],
}

#[inline(never)]
fn mouth(m: &mut Mesh, face: &Mesh, rig: &Rig, v: Mouth) {
    let at = rig.mouth;
    let bow = |p: Vec2| {
        vec2(
            p.x * v.half,
            p.y * v.tall * (1.0 - 0.45 * p.x * p.x) + v.smile * (p.x * p.x - 0.4),
        )
    };
    let dir = Vec3::NEG_Z;
    m.patch(
        face,
        at,
        dir,
        (2, 14),
        (0.006, 0.004),
        paint(pal::EYE_DARK).joint(MOUTH),
        &bow,
    );
    let probe = |x: f32, y: f32| {
        // Reuse the patch to find where the face is.
        let mut t = Mesh::new();
        t.patch(
            face,
            at + vec3(x, y, 0.0),
            dir,
            (1, 3),
            (0.0, 0.0),
            paint(v.lip),
            &|p| p * 1e-3,
        );
        t.vertices[0].position()
    };
    let lip: Vec<_> = [-1.0f32, -0.5, 0.0, 0.5, 1.0]
        .into_iter()
        .map(|x| {
            let p = bow(vec2(x, -(1.0 - x * x).max(0.0).sqrt()));
            (
                probe(p.x, p.y - v.tall * 0.1) + Vec3::Z * 0.004,
                v.half * if x.abs() > 0.9 { 0.07 } else { 0.13 },
            )
        })
        .collect();
    m.limb(&lip, 5, paint(v.lip).joint(MOUTH));
    for &(x, w, h, top) in v.teeth {
        let edge = bow(vec2(x, if top { 0.92 } else { -0.92 }));
        let y = edge.y + if top { -h * 0.45 } else { h * 0.45 };
        let c = probe(edge.x, y) + Vec3::Z * 0.009;
        m.chip(
            c + Vec3::Z * 0.004,
            vec3(w, h, 0.02),
            paint(pal::BONE).joint(MOUTH),
        );
    }
}

/// Round spots pressed onto a body.
#[inline(never)]
fn spots(m: &mut Mesh, body: &Mesh, at: &[(f32, f32, f32)], s: Surface) {
    for &(angle, y, r) in at {
        let d = -vec3(angle.sin(), 0.0, angle.cos());
        m.patch(
            body,
            vec3(0.0, y, 0.0),
            d,
            (1, 9),
            (0.005, 0.003),
            s,
            &|p| p * r,
        );
    }
}

const fn disc(y: f32, r: f32, x: f32, z: f32) -> Ring {
    [y, r, r, x, z]
}

/// A head with nose, ears and mouth. Eyes, brows and hair come on top.
struct Face<'a> {
    middle: Vec3,
    r: Vec3,
    /// See [`skull`].
    jowl: f32,
    skew: f32,
    skin: Rgb,
    /// How red cheeks, nose and ears are.
    blush: f32,
    nose: &'a [(Vec3, f32)],
    mouth: Mouth,
}

#[inline(never)]
fn face(m: &mut Mesh, rig: &Rig, v: Face) {
    let skin = paint(v.skin).joint(HEAD);
    let red = |k: f32| paint(v.skin.mix(pal::BLUSH, k * v.blush)).joint(HEAD);
    let mut head = skull(v.middle, v.r, v.jowl, v.skew, 8, skin);
    for i in 0..2 {
        flush(
            &mut head,
            v.middle + v.r * vec3(0.75 * side(i), -0.36, 0.72),
            Vec3::splat(0.095),
            red(1.0).color,
            0.8,
        );
        m.ball(
            sided(rig.ear - Vec3::X * 0.025, i),
            vec3(0.030, 0.058, 0.042),
            Quat::from_rotation_y(-0.5 * side(i)),
            3,
            red(0.4),
        );
    }
    m.append(&head);
    m.limb(v.nose, 7, red(0.8));
    mouth(m, &head, rig, v.mouth);
}

/// Both brows, the left one first.
#[inline(never)]
fn brows(m: &mut Mesh, at: Vec3, half: f32, thick: f32, tilt: [f32; 2], s: Surface) {
    for (i, tilt) in tilt.into_iter().enumerate() {
        brow(m, sided(at, i), half, thick, tilt, thick * 0.6, s);
    }
}

/// Frames of glasses with `n` corners around both eyes, and the arms back to the ears.
#[inline(never)]
fn frames(m: &mut Mesh, rig: &Rig, r: [f32; 2], n: usize, thick: f32, s: Surface) {
    let s = s.joint(HEAD);
    let z = rig.eyes.z + 0.035;
    for (i, r) in r.into_iter().enumerate() {
        let e = sided(rig.eyes, i).with_z(z);
        let ring: Vec<Vec3> = (0..n)
            .map(|j| {
                let (sn, cs) = (TAU * (j as f32 + 0.5) / n as f32).sin_cos();
                e + vec3(cs * r, sn * r, -0.25 * cs * side(i) * r)
            })
            .collect();
        m.hoop(&ring, thick, 4, s);
        m.limb(
            &[
                (e + vec3(r * 0.95 * side(i), 0.02, -0.03), thick),
                (
                    sided(rig.ear.with_x(rig.ear.x.min(0.20)), i) + Vec3::Y * 0.03,
                    thick,
                ),
            ],
            4,
            s,
        );
    }
    m.limb(
        &[
            (vec3(rig.eyes.x - r[0] * 0.9, rig.eyes.y, z), thick),
            (vec3(r[1] * 0.9 - rig.eyes.x, rig.eyes.y, z), thick),
        ],
        4,
        s,
    );
}

/// Arms, legs and feet of everybody who has two equal sides.
struct Limbs<'a> {
    sleeve: Sleeve,
    /// The other colour of the sleeves.
    stripe: Rgb,
    hand: f32,
    /// Radius at the hip and at the ankle.
    leg: (f32, f32),
    trousers: Surface,
    /// Colours of the leg from the hip down.
    bands: [Rgb; 4],
    shoe: Surface,
    sole: &'a [(f32, f32, f32)],
}

#[inline(never)]
fn limbs(m: &mut Mesh, rig: &Rig, v: &Limbs) {
    for i in 0..2 {
        arm(m, rig, i, &v.sleeve, &|q| {
            if q.is_multiple_of(2) {
                v.sleeve.cloth.color
            } else {
                v.stripe
            }
        });
        let curl = if i == 0 { 0.65 } else { 1.0 };
        let skin = v.sleeve.skin.joint(FORE[i]);
        hand(m, rig.grip(i), i, v.hand, curl, skin);
        leg(m, rig, i, v.leg, v.trousers, &|r| v.bands[r.min(3)]);
        let at = rig.foot(i).with_y(0.0);
        m.foot(at, v.sole, 9, v.shoe.joint(FOOT[i]), &|_, _| v.shoe.color);
    }
}

/// Two tubes that hang from the hips: legs of shorts, or the shafts of boots.
#[inline(never)]
fn tubes(m: &mut Mesh, rig: &Rig, joints: [u8; 2], rows: &[(f32, f32)], s: Surface, edge: Rgb) {
    for (i, joint) in joints.into_iter().enumerate() {
        let x = rig.hip.x * side(i);
        let rings: Vec<Ring> = rows
            .iter()
            .map(|&(y, r)| disc(y, r, x, rig.hip.z))
            .collect();
        m.loft(&rings, 10, s.joint(joint), &|r, _| {
            if r == 1 { edge } else { s.color }
        });
    }
}

/// A roll of cloth around a body: hems, collars, belts and hat bands.
#[inline(never)]
fn band(m: &mut Mesh, [y, rx, rz, x, z]: Ring, tall: f32, s: Surface) {
    let ring = |dy: f32, k: f32| [y + dy * tall, rx + k, rz + k, x, z];
    m.loft(
        &[
            ring(-0.45, -0.05),
            ring(-0.5, 0.0),
            ring(0.5, 0.0),
            ring(0.45, -0.05),
        ],
        14,
        s,
        &|_, _| s.color,
    );
}

/// Three toes at the front of a bare foot.
#[inline(never)]
fn toes(m: &mut Mesh, rig: &Rig, i: usize, z: f32, skin: Rgb) {
    let f = rig.foot(i).with_y(0.0);
    for (x, dz, r) in [
        (-0.045f32, 0.0, 0.034),
        (0.008, 0.012, 0.026),
        (0.050, -0.012, 0.024),
    ] {
        m.dome(
            f + vec3(x * side(i), r * 0.9, z + dz),
            vec3(r, r * 1.4, r),
            toward(vec3(x * 1.5 * side(i), 0.12, 1.0)),
            1.9,
            (2, 6),
            paint(skin.mix(pal::BLUSH, 0.22)).joint(FOOT[i]),
        );
    }
}

/// The checked shirt of your family: the same teal as your own sleeves. `r` and `q` count the
/// patches of a body.
fn shirt(r: usize, q: usize) -> Rgb {
    if (r + q).is_multiple_of(2) {
        pal::WALL_TEAL
    } else {
        pal::WALL_TEAL.shade(1.12)
    }
}

/// The scarf that all of your family wear and no neighbour does. One ring goes around the neck,
/// and the rows of `tail`, from the lower end up, hang down the back, where you see it.
#[inline(never)]
fn scarf(m: &mut Mesh, [y, rx, rz, x, z]: Ring, thick: f32, tail: &[Ring]) {
    let wool = cloth(pal::MONEY);
    let knit = |r: usize| {
        if r % 3 == 1 {
            pal::WALL_TEAL
        } else {
            pal::MONEY
        }
    };
    const N: usize = 12;
    const ROUND: usize = 6;
    let rows: Vec<Vec<Vec3>> = (0..=N)
        .map(|j| {
            let (s, c) = (TAU * (j % N) as f32 / N as f32).sin_cos();
            (0..ROUND)
                .map(|q| {
                    let (down, out) = (TAU * q as f32 / ROUND as f32).sin_cos();
                    // It lies lower in front than at the nape.
                    let middle = vec3(x + rx * c, y - 0.03 * s, z + rz * s);
                    middle + (vec3(c, 0.0, s) * out - Vec3::Y * down * 1.25) * thick
                })
                .collect()
        })
        .collect();
    m.grid(&rows, true, wool.joint(BODY), &|r, _| knit(r));
    m.loft(tail, 6, wool.joint(SWAY), &|r, _| knit(r));
}
