//! The shed: 10 cm voxels grouped into jagged pieces, joined by bonds that carry load.
use crate::terrain::{Vertex, hash, pack_normal};
use rapier3d::math::Vector;
use std::collections::HashMap;

pub const V: f32 = 0.1;
const W: i32 = 54;
const D: i32 = 44;
const PAD: i32 = 4;
const SX: i32 = W + 2 * PAD;
const SY: i32 = 54;
const SZ: i32 = D + 2 * PAD;
/// World position of voxel (0,0,0)'s low corner, without the roof overhang.
const O: [f32; 3] = [-2.7, -0.5, -2.2];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mat {
    Concrete,
    Floor,
    Wall,
    Beam,
    Roof,
    Glass,
    Crate,
}

impl Mat {
    pub fn density(self) -> f32 {
        match self {
            Mat::Concrete => 1800.0,
            Mat::Glass => 700.0,
            Mat::Crate => 350.0,
            _ => 550.0,
        }
    }
    /// Newtons that one voxel face (100 square cm) can carry before it starts to fail.
    pub fn strength(self) -> f32 {
        match self {
            Mat::Concrete => 640.0,
            Mat::Beam => 340.0,
            Mat::Glass => 25.0,
            Mat::Crate => 300.0,
            Mat::Roof => 150.0,
            _ => 175.0,
        }
    }
}

pub struct Piece {
    pub mat: Mat,
    pub center: Vector,
    pub half: Vector,
    pub mass: f32,
    /// Bottom of the piece where it stands on soil: (x, z, bottom y) samples.
    pub feet: Vec<Vector>,
    pub voxels: usize,
}

pub struct Bond {
    pub a: usize,
    pub b: usize,
    pub strength: f32,
    pub stiffness: f32,
    /// +1 if `a` rests on `b`, -1 if `b` rests on `a`, 0 if side by side.
    pub stacked: f32,
    pub damage: f32,
    pub rest: f32,
    /// Within a plank cluster, bonds resist shattering, so impacts leave chunks of mixed size.
    pub tough: f32,
    pub broken: bool,
}

pub struct House {
    pub pieces: Vec<Piece>,
    pub bonds: Vec<Bond>,
    pub verts: Vec<Vertex>,
    pub tris: Vec<u32>,
    pub slots: Vec<(Vector, Vector)>,
}

fn voxel(x: i32, y: i32, z: i32) -> Option<(Mat, u8)> {
    let inside = |a: i32, b: i32| x >= a && x < W - a && z >= b && z < D - b;
    let edge = |t: i32| inside(0, 0) && !inside(t, t);
    // Concrete strip all round, and one across the middle.
    if (0..7).contains(&y) {
        let mid = inside(4, 4) && (25..29).contains(&x);
        return if edge(4) {
            Some((Mat::Concrete, if z < 4 { 0 } else if z >= D - 4 { 1 } else if x < 4 { 2 } else { 3 }))
        } else if mid {
            Some((Mat::Concrete, 4))
        } else {
            None
        };
    }
    if (7..9).contains(&y) {
        return inside(0, 0).then_some((Mat::Floor, 0));
    }
    let eave = 33;
    if (9..eave).contains(&y) {
        let corner = (x < 3 || x >= W - 3) && (z < 3 || z >= D - 3);
        if corner && inside(0, 0) {
            return Some((Mat::Beam, (x > 10) as u8 * 2 + (z > 10) as u8));
        }
        if edge(2) {
            let front = z >= D - 2;
            if front && (22..32).contains(&x) && y < 28 {
                return None; // doorway
            }
            let side = x < 2 || x >= W - 2;
            let u = if side { z } else { x };
            let windows: &[(i32, i32)] = if side { &[(16, 28)] } else if front { &[(6, 16), (38, 48)] } else { &[(20, 34)] };
            for &(a, b) in windows {
                if (a - 1..b + 1).contains(&u) && (17..27).contains(&y) {
                    let frame = u < a || u >= b || y == 17 || y == 26 || (u - a) * 2 == b - a;
                    let outer = x == 0 || z == 0 || x == W - 1 || z == D - 1;
                    return if frame { Some((Mat::Wall, 10 + side as u8 * 2 + (x > 20 && side || front) as u8)) } else { outer.then_some((Mat::Glass, u as u8 / 40)) };
                }
            }
            return Some((Mat::Wall, if z < 2 { 0 } else if front { 1 } else if x < 2 { 2 } else { 3 }));
        }
        // Clutter that goes flying.
        let boxed = |x0: i32, z0: i32, s: i32, h: i32| (x0..x0 + s).contains(&x) && (z0..z0 + s).contains(&z) && y < 9 + h;
        if boxed(6, 6, 7, 7) || boxed(14, 5, 6, 6) || boxed(42, 8, 6, 9) || boxed(40, 27, 7, 6) {
            return Some((Mat::Crate, (x / 14) as u8 + 8 * (z / 20) as u8));
        }
        return None;
    }
    // Gable roof: ridge along x, overhanging by 30 cm.
    let mid = D / 2;
    let off = if z < mid { mid - 1 - z } else { z - mid };
    let top = eave + (mid + 3 - off) * 7 / 10;
    if y < top && y >= top - 2 && (-3..W + 3).contains(&x) && off < mid + 3 {
        return Some((Mat::Roof, (z >= mid) as u8));
    }
    if y < top - 2 && y >= eave && inside(0, 0) && !(2..W - 2).contains(&x) {
        return Some((Mat::Wall, 4 + (x > 10) as u8));
    }
    // Two rafters.
    if y == eave || y == eave + 1 {
        let rafter = (17..20).contains(&x) || (34..37).contains(&x);
        if rafter && inside(0, 0) {
            return Some((Mat::Beam, 8 + (x > 25) as u8));
        }
    }
    None
}

fn tint(m: Mat, x: i32, y: i32, z: i32) -> [u8; 3] {
    let (c, plank) = match m {
        Mat::Concrete => ([150.0, 146.0, 160.0], hash(x / 5, y / 4, z / 5)),
        Mat::Floor => ([196.0, 138.0, 84.0], hash(0, 0, (z + 40) / 4)),
        Mat::Wall => {
            let side = if !(2..W - 2).contains(&x) { z } else { x };
            ([62.0, 158.0, 164.0], hash((side + 40) / 5, 3, 0))
        }
        Mat::Beam => ([244.0, 226.0, 184.0], hash(x / 3, y / 9, z / 3)),
        Mat::Roof => ([226.0, 96.0, 62.0], hash((x + 40) / 6 + (y % 6 / 3), y / 3, 5)),
        Mat::Glass => ([255.0, 224.0, 130.0], 0.5),
        Mat::Crate => ([206.0, 150.0, 70.0], hash(x / 3, y / 3, z / 3)),
    };
    let k = 0.86 + plank * 0.24;
    [0, 1, 2].map(|i| (c[i] * k).min(255.0) as u8)
}

impl House {
    pub fn shed() -> Self {
        let at = |x: i32, y: i32, z: i32| (((z + PAD) * SY + y) * SX + x + PAD) as usize;
        let ok = |x: i32, y: i32, z: i32| x >= -PAD && x < W + PAD && (0..SY).contains(&y) && z >= -PAD && z < D + PAD;
        let mut group: HashMap<(u8, u8), Vec<[i32; 3]>> = HashMap::new();
        for z in -PAD..D + PAD {
            for y in 0..SY {
                for x in -PAD..W + PAD {
                    if let Some((m, g)) = voxel(x, y, z) {
                        group.entry((m as u8, g)).or_default().push([x, y, z]);
                    }
                }
            }
        }
        let mut keys: Vec<_> = group.keys().copied().collect();
        keys.sort();
        let mut owner = vec![usize::MAX; (SX * SY * SZ) as usize];
        let mut members: Vec<(Mat, Vec<[i32; 3]>)> = Vec::new();
        for key in keys {
            let mut vox = group.remove(&key).unwrap();
            vox.sort_by(|a, b| hash(a[0], a[1] + 500, a[2]).total_cmp(&hash(b[0], b[1] + 500, b[2])));
            let mat = voxel(vox[0][0], vox[0][1], vox[0][2]).unwrap().0;
            // Spacing between piece centres, in voxels, per axis: planks make long splinters.
            let r: [f32; 3] = match mat {
                Mat::Concrete => [5.5, 9.0, 5.5],
                Mat::Floor => [7.0, 5.0, 3.6],
                Mat::Wall => [3.8, 6.5, 3.8],
                Mat::Beam => [5.0, 6.0, 5.0],
                Mat::Roof => [5.0, 4.5, 4.5],
                Mat::Glass => [4.0, 4.0, 4.0],
                Mat::Crate => [30.0; 3],
            };
            let dist = |a: &[i32; 3], b: &[i32; 3]| (0..3).map(|i| ((a[i] - b[i]) as f32 / r[i]).powi(2)).sum::<f32>();
            let mut seeds: Vec<[i32; 3]> = Vec::new();
            for v in &vox {
                if seeds.iter().all(|s| dist(s, v) > 1.0) {
                    seeds.push(*v);
                }
            }
            let first = members.len();
            members.extend(seeds.iter().map(|_| (mat, Vec::new())));
            for v in vox {
                let i = (0..seeds.len()).min_by(|&a, &b| dist(&seeds[a], &v).total_cmp(&dist(&seeds[b], &v))).unwrap();
                members[first + i].1.push(v);
                owner[at(v[0], v[1], v[2])] = first + i;
            }
        }
        let get = |x: i32, y: i32, z: i32| if ok(x, y, z) { owner[at(x, y, z)] } else { usize::MAX };
        let world = |v: Vector| v * V + Vector::from(O);

        let mut pieces = Vec::new();
        let mut areas: HashMap<(usize, usize), [f32; 2]> = HashMap::new();
        let mut verts: Vec<Vertex> = Vec::new();
        let mut tris = Vec::new();
        for (i, (mat, vox)) in members.iter().enumerate() {
            let mut lo = Vector::splat(1e9);
            let mut hi = Vector::splat(-1e9);
            let mut mean = Vector::ZERO;
            let mut feet = Vec::new();
            for &[x, y, z] in vox {
                let p = Vector::new(x as f32, y as f32, z as f32);
                lo = lo.min(p);
                hi = hi.max(p + Vector::ONE);
                mean += p + Vector::splat(0.5);
                if y == 0 && (x + z) % 2 == 0 {
                    feet.push(world(p + Vector::new(0.5, 0.0, 0.5)));
                }
                for (dx, dy, dz) in [(1, 0, 0), (0, 1, 0), (0, 0, 1)] {
                    let j = get(x + dx, y + dy, z + dz);
                    if j != usize::MAX && j != i {
                        // For a vertical pair the first index is the upper piece.
                        if dy == 1 {
                            areas.entry((j, i)).or_default()[1] += 1.0;
                        } else {
                            areas.entry((j.max(i), j.min(i))).or_default()[0] += 1.0;
                        }
                    }
                }
            }
            mean /= vox.len() as f32;
            // A box with the piece's own volume, so that jagged neighbours don't push each other apart.
            let half = (hi - lo) * 0.5;
            let fill = vox.len() as f32 / (8.0 * half.x * half.y * half.z);
            let thin = half.min_element();
            let k = fill.sqrt().clamp(0.55, 1.0) * 0.96;
            let shrink = |h: f32| if h <= thin + 0.01 { h * 0.97 } else { h * k };
            let half = Vector::new(shrink(half.x), shrink(half.y), shrink(half.z)) * V;
            pieces.push(Piece {
                mat: *mat,
                center: world(mean),
                half,
                mass: vox.len() as f32 * V * V * V * mat.density(),
                feet,
                voxels: vox.len(),
            });
            mesh_piece(i, *mat, vox, &get, &mut verts, &mut tris);
        }

        let mut merged: HashMap<(usize, usize), [f32; 3]> = HashMap::new();
        for ((a, b), [side, stack]) in areas {
            let e = merged.entry((a.max(b), a.min(b))).or_default();
            e[0] += side + stack;
            e[1] += stack;
            e[2] += if a > b { stack } else { -stack };
        }
        let cluster = |i: usize| {
            let c = pieces[i].center;
            let j = pieces[i].mat as i32;
            [c.x, c.y, c.z].map(|v| ((v + 40.0) / 1.15 + hash(j, 4, 4)) as i32)
        };
        let mut bonds: Vec<Bond> = merged
            .into_iter()
            .map(|((a, b), [area, stack, signed])| {
                let (ma, mb) = (pieces[a].mat, pieces[b].mat);
                let mut s = ma.strength().min(mb.strength());
                if ma != mb {
                    s *= if ma == Mat::Crate || mb == Mat::Crate { 0.3 } else { 0.8 };
                }
                let vary = 0.75 + 0.5 * hash(a as i32, b as i32, 9);
                Bond {
                    a,
                    b,
                    strength: s * area * vary,
                    stiffness: s * area * 110.0,
                    stacked: if stack > area * 0.5 { signed.signum() } else { 0.0 },
                    damage: 0.0,
                    rest: 0.0,
                    tough: if ma == mb && cluster(a) == cluster(b) { 2.2 } else { 1.0 },
                    broken: false,
                }
            })
            .collect();
        bonds.sort_by_key(|b| (b.a, b.b));

        let o = Vector::from(O);
        let bx = |x0: i32, x1: i32, z0: i32, z1: i32| {
            (o + Vector::new(x0 as f32, 0.0, z0 as f32) * V, o + Vector::new(x1 as f32, 30.0, z1 as f32) * V)
        };
        let slots = vec![bx(0, W, 0, 4), bx(0, W, D - 4, D), bx(0, 4, 0, D), bx(W - 4, W, 0, D), bx(25, 29, 0, D)];
        Self { pieces, bonds, verts, tris, slots }
    }
}

/// Emits the visible faces, merging runs of equal colour along one axis.
fn mesh_piece(id: usize, mat: Mat, vox: &[[i32; 3]], get: &impl Fn(i32, i32, i32) -> usize, verts: &mut Vec<Vertex>, tris: &mut Vec<u32>) {
    let mut lo = [i32::MAX; 3];
    let mut hi = [i32::MIN; 3];
    for v in vox {
        for a in 0..3 {
            lo[a] = lo[a].min(v[a]);
            hi[a] = hi[a].max(v[a]);
        }
    }
    let faint = matches!(mat, Mat::Concrete);
    for axis in 0..3 {
        let run = if hi[(axis + 1) % 3] - lo[(axis + 1) % 3] > hi[(axis + 2) % 3] - lo[(axis + 2) % 3] { (axis + 1) % 3 } else { (axis + 2) % 3 };
        let other = 3 - axis - run;
        for dir in [-1, 1] {
            for s in lo[axis]..=hi[axis] {
                for t in lo[other]..=hi[other] {
                    let mut r = lo[run];
                    let face = |r: i32| {
                        let mut p = [0; 3];
                        (p[axis], p[other], p[run]) = (s, t, r);
                        if r > hi[run] || get(p[0], p[1], p[2]) != id {
                            return None;
                        }
                        let mut q = p;
                        q[axis] += dir;
                        if get(q[0], q[1], q[2]) == id {
                            return None;
                        }
                        // Fresh breaks show raw wood or stone.
                        let hidden = get(q[0], q[1], q[2]) != usize::MAX;
                        let c = tint(mat, p[0], p[1], p[2]);
                        Some(if hidden && !faint { [214, 170, 112] } else { c })
                    };
                    while r <= hi[run] {
                        let Some(c) = face(r) else {
                            r += 1;
                            continue;
                        };
                        let start = r;
                        while face(r) == Some(c) {
                            r += 1;
                        }
                        let mut n = Vector::ZERO;
                        n[axis] = dir as f32;
                        let first = verts.len() as u32;
                        for (a, b) in [(start, t), (r, t), (r, t + 1), (start, t + 1)] {
                            let mut p = Vector::ZERO;
                            p[axis] = (s + (dir + 1) / 2) as f32;
                            // A hair of overlap hides pinholes where faces of different length meet.
                            p[run] = a as f32 + if a == r { 0.015 } else { -0.015 };
                            p[other] = b as f32 + if b > t { 0.015 } else { -0.015 };
                            let p = p * V + Vector::from(O);
                            verts.push(Vertex { pos: [p.x, p.y, p.z], normal: pack_normal(n), color: [c[0], c[1], c[2], 215], node: id as f32 + 1.0 });
                        }
                        let even = (run + 1) % 3 == other;
                        let t = if even == (dir > 0) { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                        tris.extend(t.map(|k| first + k));
                    }
                }
            }
        }
    }
}
