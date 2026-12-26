//! The skin of one hand: a coarse cage around the bones, smoothed once.
//!
//! Everything here is the right hand, palm down. The wrist is the origin, fingers run along -Z, the
//! back of the hand is +Y and the thumb is on -X. At rest the fingers are half bent, because skin
//! that follows two bones keeps its thickness best when it never bends far from there.

use super::super::v;
use crate::mesh::{Mesh, Surface};
use crate::palette::{self, Rgb};
use glam::{Quat, Vec3};
use rustc_hash::FxHashMap;

/// Deeper than the faces of others, because the sun shines on it right before the eye.
/// Low sun makes a darker tan look orange.
const TONE: Rgb = palette::SKIN_SAND;

/// Joints of one hand.
pub const ARM: usize = 0;
pub const PALM: usize = 1;
/// The first of three joints of the thumb.
pub const THUMB: usize = 2;
/// The first of three joints of each finger, from the pointer outwards.
pub const FINGER: [usize; 4] = [5, 8, 11, 14];
pub const JOINTS: usize = 17;

/// Bones of a finger or of the thumb at rest.
#[derive(Clone, Copy, Debug)]
pub struct Bones {
    /// Knuckle, middle joint, last joint, and the end of the bone in the tip.
    pub at: [Vec3; 4],
    /// Each joint bends about this axis; a positive bend closes the hand.
    pub axis: Vec3,
    /// How the first bone lies: -Z is ahead and +Y is the back.
    root: Quat,
    /// Bend of the joints at rest.
    pub rest: [f32; 3],
    /// Half the thickness at the root, the middle joint, the last joint and the tip.
    thick: [f32; 4],
}

impl Bones {
    #[inline(never)]
    fn new(root: Vec3, turn: Quat, long: [f32; 3], rest: [f32; 3], thick: [f32; 4]) -> Self {
        let mut at = [root; 4];
        let mut bend = 0.0;
        for i in 0..3 {
            if i > 0 {
                bend += rest[i];
            }
            at[i + 1] = at[i] + turn * Quat::from_rotation_x(-bend) * v(0.0, 0.0, -long[i]);
        }
        Self {
            at,
            axis: turn * Vec3::NEG_X,
            root: turn,
            rest,
            thick,
        }
    }

    /// The way bone `i` lies.
    pub fn turn(&self, i: usize) -> Quat {
        let bend: f32 = self.rest[1..=i].iter().sum();
        self.root * Quat::from_rotation_x(-bend)
    }
}

/// Place of the knuckle, turn to the side, lengths, thickness.
const FINGERS: [(Vec3, f32, [f32; 3], f32); 4] = [
    (
        v(-0.0345, 0.0020, -0.1050),
        0.075,
        [0.0500, 0.0310, 0.0265],
        0.0126,
    ),
    (
        v(-0.0115, 0.0050, -0.1090),
        0.012,
        [0.0550, 0.0350, 0.0275],
        0.0128,
    ),
    (
        v(0.0115, 0.0035, -0.1040),
        -0.050,
        [0.0510, 0.0325, 0.0270],
        0.0122,
    ),
    (
        v(0.0325, -0.0015, -0.0950),
        -0.130,
        [0.0410, 0.0250, 0.0245],
        0.0108,
    ),
];

pub fn finger(i: usize) -> Bones {
    let (root, side, long, r) = FINGERS[i];
    let rest = [0.35, 0.60, 0.40];
    let turn = Quat::from_rotation_y(side) * Quat::from_rotation_x(-rest[0]);
    Bones::new(root, turn, long, rest, [r, r * 0.97, r * 0.88, r * 0.80])
}

pub fn thumb() -> Bones {
    let ahead = v(-0.60, -0.30, -0.74).normalize();
    // The nail looks up and outwards.
    let up = v(-0.62, 0.78, 0.0);
    let up = (up - ahead * up.dot(ahead)).normalize();
    let turn = Quat::from_mat3(&glam::Mat3::from_cols(ahead.cross(up), up, -ahead));
    Bones::new(
        v(-0.0230, -0.0100, -0.0260),
        turn,
        [0.0500, 0.0370, 0.0300],
        [0.0, 0.20, 0.25],
        [0.0185, 0.0138, 0.0128, 0.0112],
    )
}

/// Place, blush, and the share of each joint.
const WIDTH: usize = 4 + JOINTS;
type Point = [f32; WIDTH];
const BLUSH: usize = 3;

fn point(at: Vec3, blush: f32, shares: &[(usize, f32)]) -> Point {
    let mut p = [0.0; WIDTH];
    p[..3].copy_from_slice(&at.to_array());
    p[BLUSH] = blush;
    for &(joint, share) in shares {
        p[4 + joint] += share;
    }
    p
}

fn add(sum: &mut Point, p: &Point, k: f32) {
    for (s, p) in sum.iter_mut().zip(p) {
        *s += p * k;
    }
}

/// Corners and four-sided faces, counter-clockwise from outside.
#[derive(Default)]
struct Cage {
    points: Vec<Point>,
    faces: Vec<[usize; 4]>,
}

/// Points across the back of the hand, and as many below: two for each finger and one more.
const ACROSS: usize = 9;
const ROUND: usize = 2 * ACROSS;
/// Points around a finger: left, middle and right on top, then right, middle and left below.
const SIX: usize = 6;

impl Cage {
    fn point(&mut self, p: Point) -> usize {
        self.points.push(p);
        self.points.len() - 1
    }

    fn sleeve<const N: usize>(&mut self, from: &[usize; N], to: &[usize; N]) {
        for k in 0..N {
            let next = (k + 1) % N;
            self.faces.push([from[k], from[next], to[next], to[k]]);
        }
    }

    /// Six points around `at`. The smoothing pulls them in, so they start farther out.
    fn ring(
        &mut self,
        at: Vec3,
        turn: Quat,
        wide: f32,
        (over, under): (f32, f32),
        blush: (f32, f32),
        shares: &[(usize, f32)],
    ) -> [usize; SIX] {
        const OUT: f32 = 1.2;
        let side = 0.87 * wide * OUT;
        let (high, low) = (over * OUT, under * OUT);
        [
            (-side, 0.52 * high),
            (0.0, high),
            (side, 0.52 * high),
            (side, -0.52 * low),
            (0.0, -low),
            (-side, -0.52 * low),
        ]
        .map(|(x, y)| {
            let red = if y > 0.0 { blush.0 } else { blush.1 };
            self.point(point(at + turn * v(x, y, 0.0), red, shares))
        })
    }

    fn close(&mut self, r: [usize; SIX]) {
        self.faces.push([r[0], r[1], r[4], r[5]]);
        self.faces.push([r[1], r[2], r[3], r[4]]);
    }

    /// A finger that grows out of the ring `from`.
    #[inline(never)]
    fn finger(&mut self, from: [usize; SIX], b: &Bones, joint: usize) {
        let [_, middle, last, end] = b.at;
        let [r0, r1, r2, r3] = b.thick;
        let (t0, t1, t2) = (b.turn(0), b.turn(1), b.turn(2));
        let (j0, j1, j2) = (joint, joint + 1, joint + 2);
        let along = |i: usize, t: f32| b.at[i].lerp(b.at[i + 1], t);
        let r = r0 * 0.96;
        let rings = [
            self.ring(
                along(0, 0.62),
                t0,
                r,
                (r * 0.98, r * 1.06),
                (0.05, 0.2),
                &[(j0, 1.0)],
            ),
            self.ring(
                along(0, 0.86),
                t0,
                r1,
                (r1, r1),
                (0.3, 0.2),
                &[(j0, 0.86), (j1, 0.14)],
            ),
            self.ring(
                middle,
                t0.slerp(t1, 0.5),
                r1 * 1.04,
                (r1 * 1.08, r1 * 0.88),
                (0.5, 0.35),
                &[(j0, 0.5), (j1, 0.5)],
            ),
            self.ring(
                along(1, 0.30),
                t1,
                r1 * 0.98,
                (r1 * 0.96, r1),
                (0.15, 0.2),
                &[(j0, 0.06), (j1, 0.94)],
            ),
            self.ring(
                last,
                t1.slerp(t2, 0.5),
                r2 * 1.02,
                (r2 * 1.0, r2 * 0.92),
                (0.3, 0.35),
                &[(j1, 0.5), (j2, 0.5)],
            ),
            self.ring(
                last.lerp(end, 0.46),
                t2,
                r2 * 0.99,
                (r2 * 0.86, r2 * 1.04),
                (0.4, 0.6),
                &[(j2, 1.0)],
            ),
            self.ring(
                end,
                t2,
                r3 * 0.74,
                (r3 * 0.50, r3 * 0.72),
                (0.6, 0.8),
                &[(j2, 1.0)],
            ),
        ];
        let mut before = from;
        for ring in rings {
            self.sleeve(&before, &ring);
            before = ring;
        }
        self.close(before);
    }

    #[inline(never)]
    fn thumb(&mut self, from: [usize; SIX], b: &Bones) {
        let [_, middle, last, end] = b.at;
        let [r0, r1, r2, r3] = b.thick;
        let (t0, t1, t2) = (b.turn(0), b.turn(1), b.turn(2));
        let along = |i: usize, t: f32| b.at[i].lerp(b.at[i + 1], t);
        let (j0, j1, j2) = (THUMB, THUMB + 1, THUMB + 2);
        let rings = [
            self.ring(
                along(0, 0.66),
                t0,
                r0 * 0.88,
                (r0 * 0.80, r0 * 0.95),
                (0.05, 0.25),
                &[(PALM, 0.10), (j0, 0.90)],
            ),
            self.ring(
                middle,
                t0.slerp(t1, 0.5),
                r1 * 1.04,
                (r1 * 1.04, r1),
                (0.35, 0.3),
                &[(j0, 0.5), (j1, 0.5)],
            ),
            self.ring(
                along(1, 0.52),
                t1,
                r1 * 0.92,
                (r1 * 0.90, r1 * 0.96),
                (0.1, 0.2),
                &[(j1, 1.0)],
            ),
            self.ring(
                last,
                t1.slerp(t2, 0.5),
                r2 * 1.04,
                (r2 * 1.02, r2 * 0.94),
                (0.45, 0.35),
                &[(j1, 0.5), (j2, 0.5)],
            ),
            self.ring(
                last.lerp(end, 0.46),
                t2,
                r2 * 1.08,
                (r2 * 0.84, r2 * 1.02),
                (0.4, 0.6),
                &[(j2, 1.0)],
            ),
            self.ring(
                end,
                t2,
                r3 * 0.80,
                (r3 * 0.46, r3 * 0.66),
                (0.6, 0.8),
                &[(j2, 1.0)],
            ),
        ];
        let mut before = from;
        for ring in rings {
            self.sleeve(&before, &ring);
            before = ring;
        }
        self.close(before);
    }

    /// Splits each face into four and rounds the corners (Catmull and Clark).
    #[inline(never)]
    fn smooth(&self) -> Self {
        let n = self.points.len();
        let mut centres = Vec::with_capacity(self.faces.len());
        // For each edge: its number, its ends, and the sum of its faces' middles.
        let mut edges: FxHashMap<(usize, usize), usize> = FxHashMap::default();
        let mut sides: Vec<([usize; 2], Point, u32)> = Vec::new();
        let mut round = vec![([0.0; WIDTH], [0.0; WIDTH], 0u32, false); n];
        let mut of_face = Vec::with_capacity(self.faces.len());
        for face in &self.faces {
            let mut middle = [0.0; WIDTH];
            for &p in face {
                add(&mut middle, &self.points[p], 0.25);
            }
            of_face.push([0, 1, 2, 3].map(|k| {
                let (a, b) = (face[k], face[(k + 1) % 4]);
                let id = *edges.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    sides.push(([a, b], [0.0; WIDTH], 0));
                    sides.len() - 1
                });
                add(&mut sides[id].1, &middle, 1.0);
                sides[id].2 += 1;
                id
            }));
            for &p in face {
                add(&mut round[p].0, &middle, 1.0);
                round[p].2 += 1;
            }
            centres.push(middle);
        }
        for ([a, b], _, faces) in &sides {
            for (p, other) in [(*a, *b), (*b, *a)] {
                add(&mut round[p].1, &self.points[other], 1.0);
                round[p].3 |= *faces == 1;
            }
        }
        let mut out = Self::default();
        for (p, (faces, ends, count, open)) in self.points.iter().zip(&round) {
            let k = *count as f32;
            let mut to = [0.0; WIDTH];
            if *open {
                // The end in the sleeve stays where it is.
                to = *p;
            } else {
                add(&mut to, p, (k - 2.0) / k);
                add(&mut to, ends, 1.0 / (k * k));
                add(&mut to, faces, 1.0 / (k * k));
            }
            out.points.push(to);
        }
        for ([a, b], faces, count) in &sides {
            let mut to = [0.0; WIDTH];
            let share = if *count == 2 { 0.25 } else { 0.5 };
            add(&mut to, &self.points[*a], share);
            add(&mut to, &self.points[*b], share);
            if *count == 2 {
                add(&mut to, faces, 0.25);
            }
            out.points.push(to);
        }
        let first = out.points.len();
        out.points.extend(centres);
        for (i, (face, side)) in self.faces.iter().zip(&of_face).enumerate() {
            for k in 0..4 {
                let before = side[(k + 3) % 4];
                out.faces
                    .push([face[k], n + side[k], first + i, n + before]);
            }
        }
        out
    }
}

/// Height of the back and depth of the palm at a place across, from -1 at the thumb to 1.
fn outline(u: f32) -> f32 {
    (1.0 - 0.72 * u * u * u * u).sqrt()
}

/// The cage around all bones.
#[inline(never)]
fn cage() -> Cage {
    let mut c = Cage::default();
    let bones: [Bones; 4] = std::array::from_fn(finger);
    let index = |k: usize| if k < ACROSS { k } else { ROUND - 1 - k };
    // Along the arm, the edge at the thumb and the other one, middle, back and palm.
    let slices: [(f32, f32, f32, f32, f32, f32); 5] = [
        (0.140, -0.0400, 0.0400, 0.000, 0.0340, 0.0340),
        (0.004, -0.0315, 0.0305, 0.001, 0.0215, 0.0215),
        (-0.030, -0.0375, 0.0390, 0.000, 0.0195, 0.0225),
        (-0.056, -0.0430, 0.0430, 0.000, 0.0180, 0.0200),
        (-0.081, -0.0460, 0.0440, 0.001, 0.0165, 0.0165),
    ];
    let mut rows: Vec<[usize; ROUND]> = Vec::new();
    for (n, (z, left, right, y, over, under)) in slices.into_iter().enumerate() {
        rows.push(std::array::from_fn(|k| {
            let (i, top) = (index(k), k < ACROSS);
            let u = i as f32 / 4.0 - 1.0;
            let x = left + (right - left) * i as f32 / 8.0;
            let h = outline(u);
            let mut at = v(x, y + if top { over * h } else { -under * h }, z);
            let mut shares = match n {
                0 => vec![(ARM, 1.0)],
                1 => vec![(ARM, 0.5), (PALM, 0.5)],
                _ => vec![(PALM, 1.0)],
            };
            if !top && (2..=4).contains(&n) {
                // The pads of the thumb and of the little finger, and the hollow between them.
                let near = |c: f32, w: f32| (1.0 - ((i as f32 - c) / w).powi(2)).max(0.0);
                let full = [0.9, 1.0, 0.35][n - 2];
                let pad = near(1.6, 2.6) * full;
                at.y -= 0.0095 * pad + 0.0055 * near(6.8, 2.2) * [1.0, 0.9, 0.3][n - 2];
                at.y += 0.0050 * near(4.4, 1.6);
                let share = 0.45 * pad;
                shares = vec![(PALM, 1.0 - share), (THUMB, share)];
            }
            c.point(point(at, if top { 0.0 } else { 0.22 }, &shares))
        }));
    }
    // The knuckles, and then the webs, from where the fingers go on alone.
    for front in [false, true] {
        rows.push(std::array::from_fn(|k| {
            let (i, top) = (index(k), k < ACROSS);
            let f = (i / 2).min(3);
            let on = i % 2 == 1;
            let far = |b: &Bones, t: f32| b.at[0].lerp(b.at[1], t);
            // The middle of a finger, or a place between two of them.
            let spot = |t: f32| match i {
                _ if on => far(&bones[f], t),
                0 => far(&bones[0], t) + bones[0].axis * (bones[0].thick[0] * 1.06),
                8 => far(&bones[3], t) - bones[3].axis * (bones[3].thick[0] * 1.06),
                _ => (far(&bones[i / 2 - 1], t) + far(&bones[i / 2], t)) * 0.5,
            };
            let edge = i == 0 || i == 8;
            let r = bones[f].thick[0];
            let joint = FINGER[f];
            let (at, red, shares) = match (front, top) {
                (false, true) if on => (
                    spot(-0.02) + v(0.0, r * 1.38, 0.0),
                    0.55,
                    vec![(PALM, 0.62), (joint, 0.38)],
                ),
                (false, true) => (
                    spot(-0.10) + v(0.0, if edge { r * 0.55 } else { r * 0.80 }, 0.0),
                    0.05,
                    vec![(PALM, 1.0)],
                ),
                (false, false) => (
                    spot(0.02) - v(0.0, if edge { r * 0.95 } else { r * 1.75 }, 0.0),
                    0.35,
                    vec![(PALM, 1.0)],
                ),
                (true, true) if on => (
                    spot(0.30) + bones[f].turn(0) * v(0.0, r * 1.14, 0.0),
                    0.05,
                    vec![(joint, 1.0)],
                ),
                (true, true) => (
                    spot(if edge { 0.30 } else { 0.40 }) + v(0.0, r * 0.42, 0.0),
                    0.25,
                    vec![(PALM, 0.5), (joint, 0.5)],
                ),
                (true, false) if on => (
                    spot(0.42) - bones[f].turn(0) * v(0.0, r * 1.25, 0.0),
                    0.30,
                    vec![(PALM, 0.3), (joint, 0.7)],
                ),
                (true, false) => (
                    spot(if edge { 0.34 } else { 0.42 }) - v(0.0, r * 0.75, 0.0),
                    0.30,
                    vec![(PALM, 0.5), (joint, 0.5)],
                ),
            };
            // A web belongs to both of its fingers.
            let mut p = point(at, red, &shares);
            if front && !on && !edge {
                p[4 + FINGER[f]] = 0.0;
                p[4 + PALM] = 0.5;
                p[4 + FINGER[i / 2 - 1]] = 0.25;
                p[4 + FINGER[i / 2]] = 0.25;
            }
            c.point(p)
        }));
    }
    for (n, pair) in rows.windows(2).enumerate() {
        let hole = n == 2 || n == 3;
        for k in 0..ROUND {
            // The thumb grows out of the side.
            if hole && k == ROUND - 1 {
                continue;
            }
            let next = (k + 1) % ROUND;
            c.faces
                .push([pair[0][k], pair[0][next], pair[1][next], pair[1][k]]);
        }
    }
    let front = rows[rows.len() - 1];
    let below = |i: usize| front[ROUND - 1 - i];
    for (f, b) in bones.iter().enumerate() {
        let i = 2 * f;
        let from = [
            front[i],
            front[i + 1],
            front[i + 2],
            below(i + 2),
            below(i + 1),
            below(i),
        ];
        c.finger(from, b, FINGER[f]);
    }
    let [a, b, d] = [rows[2], rows[3], rows[4]];
    let low = ROUND - 1;
    c.thumb([a[0], b[0], d[0], d[low], b[low], a[low]], &thumb());
    c
}

/// Adds the skin and the nails to an empty mesh.
#[inline(never)]
pub fn build(m: &mut Mesh) {
    let fine = cage().smooth();
    let place = |p: &Point| v(p[0], p[1], p[2]);
    let mut normals = vec![Vec3::ZERO; fine.points.len()];
    for f in &fine.faces {
        let p = f.map(|i| place(&fine.points[i]));
        let n = (p[2] - p[0]).cross(p[3] - p[1]);
        for &i in f {
            normals[i] += n;
        }
    }
    for (p, n) in fine.points.iter().zip(&normals) {
        let color = TONE.mix(palette::BLUSH, 0.45 * p[BLUSH]);
        let id = m.vertex(place(p), *n, Surface::paint(color)) as usize;
        // The two joints with the largest shares.
        let mut order: Vec<usize> = (0..JOINTS).collect();
        order.sort_by(|a, b| p[4 + b].total_cmp(&p[4 + a]));
        let (a, b) = (order[0], order[1]);
        m.vertices[id].follow(a, b, p[4 + b] / (p[4 + a] + p[4 + b]));
    }
    for f in &fine.faces {
        let [a, b, c, d] = f.map(|i| i as u32);
        m.quad(a, b, c, d);
    }
    for (i, joint) in FINGER.into_iter().enumerate() {
        let b = finger(i);
        nail(m, &b, joint + 2, b.thick[2] * 0.70);
    }
    let b = thumb();
    nail(m, &b, THUMB + 2, b.thick[2] * 0.78);
}

/// A nail lies on the skin of the tip and is bent like it.
#[inline(never)]
fn nail(m: &mut Mesh, b: &Bones, joint: usize, wide: f32) {
    let turn = b.turn(2);
    let long = b.at[2].distance(b.at[3]);
    let up = turn * Vec3::Y;
    let s = Surface::paint(TONE.mix(palette::EYE_WHITE, 0.30).mix(palette::BLUSH, 0.10))
        .joint(joint as u8);
    // How the edge runs, from the root of the nail to its end.
    const ROWS: [(f32, f32); 4] = [(0.52, 0.72), (0.62, 1.0), (0.76, 1.0), (0.93, 0.80)];
    const COLUMNS: usize = 4;
    let skin: Vec<[Vec3; 3]> = m
        .indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]].map(|i| m.vertices[i as usize].position()))
        .filter(|t| t[0].distance(b.at[3]) < 2.0 * long)
        .collect();
    let first = m.vertices.len() as u32;
    for (i, (t, share)) in ROWS.into_iter().enumerate() {
        for k in 0..=COLUMNS {
            let u = k as f32 / COLUMNS as f32 * 2.0 - 1.0;
            let round = [0.05, 0.0, 0.0, -0.04][i] * u * u;
            let over = b.at[2] + turn * v(u * wide * share, 0.05, -long * (t + round));
            let (down, normal) = skin
                .iter()
                .filter_map(|t| fall(over, -up, t))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or((0.05, up));
            let rim = u.abs() > 0.9 || i == 0 || i == 3;
            let lift = if rim { 0.0010 } else { 0.0019 };
            // Flatter than the skin, so that light runs along it.
            m.vertex(over - up * (down - lift), normal + up, s);
        }
    }
    let w = COLUMNS as u32 + 1;
    for i in 0..ROWS.len() as u32 - 1 {
        for k in 0..COLUMNS as u32 {
            let a = first + i * w + k;
            m.quad(a, a + 1, a + w + 1, a + w);
        }
    }
}

/// How far it is from `from` along `dir` to a triangle, and which way that looks.
fn fall(from: Vec3, dir: Vec3, t: &[Vec3; 3]) -> Option<(f32, Vec3)> {
    let (ab, ac, to) = (t[1] - t[0], t[2] - t[0], from - t[0]);
    let normal = ab.cross(ac);
    let steep = -dir.dot(normal);
    if steep <= 0.0 {
        return None;
    }
    let side = to.cross(dir);
    let (x, y) = (ac.dot(side) / steep, -ab.dot(side) / steep);
    let inside = x >= -1e-3 && y >= -1e-3 && x + y <= 1.001;
    let far = to.dot(normal) / steep;
    (inside && far > 0.0).then(|| (far, normal.normalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A gap between two faces would show the grass through the hand.
    #[test]
    fn the_skin_is_open_only_in_the_sleeve() {
        let skin = cage().smooth();
        let mut edges = HashMap::new();
        for f in &skin.faces {
            for k in 0..4 {
                *edges.entry((f[k], f[(k + 1) % 4])).or_insert(0) += 1;
            }
        }
        let open = edges.keys().filter(|(a, b)| !edges.contains_key(&(*b, *a)));
        assert!(
            edges.values().all(|n| *n == 1),
            "two faces lie on each other"
        );
        assert_eq!(open.count(), 2 * ROUND);
    }
}
