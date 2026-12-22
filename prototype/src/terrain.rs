//! Diggable soil: a density field on a 25 cm grid, meshed with surface nets.
use rapier3d::math::{IVector, Vector};

pub const CELL: f32 = 0.25;
pub const NX: usize = 97;
pub const NY: usize = 30;
pub const NZ: usize = 97;
pub const ORIGIN: [f32; 3] = [-12.0, -6.125, -12.0];
pub const CHUNK: usize = 16;
pub const CX: usize = (NX - 1).div_ceil(CHUNK);
pub const CY: usize = (NY - 1).div_ceil(CHUNK);
pub const CZ: usize = (NZ - 1).div_ceil(CHUNK);
const EDGE: f32 = 0.9;

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [i8; 4],
    /// rgb, then how much open sky the vertex sees.
    pub color: [u8; 4],
    pub node: f32,
}

pub fn pack_normal(n: Vector) -> [i8; 4] {
    [(n.x * 127.0) as i8, (n.y * 127.0) as i8, (n.z * 127.0) as i8, 0]
}

pub struct Terrain {
    pub d: Vec<f32>,
    pub dirty: Vec<bool>,
}

pub fn idx(x: usize, y: usize, z: usize) -> usize {
    (z * NY + y) * NX + x
}

pub fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343) ^ (y as u32).wrapping_mul(0xd8163841) ^ (z as u32).wrapping_mul(0xcb1ab31f);
    h = (h ^ (h >> 13)).wrapping_mul(0x5bd1e995);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}

fn smooth_noise(x: f32, z: f32) -> f32 {
    let (xi, zi) = (x.floor(), z.floor());
    let (fx, fz) = (x - xi, z - zi);
    let (sx, sz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let h = |a: i32, b: i32| hash(xi as i32 + a, 7, zi as i32 + b);
    let a = h(0, 0) + (h(1, 0) - h(0, 0)) * sx;
    let b = h(0, 1) + (h(1, 1) - h(0, 1)) * sx;
    a + (b - a) * sz
}

/// Lawn height: flat around the shed, gently bumpy further out.
pub fn surface(x: f32, z: f32) -> f32 {
    let r = (x * x + z * z).sqrt();
    let k = ((r - 5.5) / 4.0).clamp(0.0, 1.0);
    let edge = ((11.6 - x.abs().max(z.abs())) / 1.5).clamp(0.0, 1.0);
    k * edge * smooth_noise(x * 0.35 + 50.0, z * 0.35) * 0.55
}

impl Terrain {
    /// `slots` are the boxes that the foundation occupies.
    pub fn new(slots: &[(Vector, Vector)]) -> Self {
        let mut d = vec![0.0; NX * NY * NZ];
        for z in 0..NZ {
            for x in 0..NX {
                let p = Self::point(x, 0, z);
                let h = surface(p.x, p.z);
                for y in 0..NY {
                    let q = Self::point(x, y, z);
                    let mut v = (h - q.y) / CELL;
                    for (lo, hi) in slots {
                        let o = (*lo - q).max(q - *hi);
                        let out = o.x.max(o.y).max(o.z);
                        v = v.min(out / CELL);
                    }
                    d[idx(x, y, z)] = v.clamp(-1.0, 1.0);
                }
            }
        }
        Self { d, dirty: vec![true; CX * CY * CZ] }
    }

    pub fn point(x: usize, y: usize, z: usize) -> Vector {
        Vector::new(ORIGIN[0] + x as f32 * CELL, ORIGIN[1] + y as f32 * CELL, ORIGIN[2] + z as f32 * CELL)
    }

    pub fn solid_voxels(&self) -> Vec<IVector> {
        let mut v = Vec::new();
        for z in 0..NZ {
            for y in 0..NY {
                for x in 0..NX {
                    if self.d[idx(x, y, z)] > 0.0 {
                        v.push(IVector::new(x as i32, y as i32, z as i32));
                    }
                }
            }
        }
        v
    }

    /// Interpolated density: positive in soil, negative in air, about one per cell.
    pub fn sample(&self, p: Vector) -> f32 {
        let g = [(p.x - ORIGIN[0]) / CELL, (p.y - ORIGIN[1]) / CELL, (p.z - ORIGIN[2]) / CELL];
        if g[1] < 0.0 {
            return 1.0;
        }
        if g[1] >= (NY - 1) as f32 {
            return -1.0;
        }
        let gx = g[0].clamp(0.0, NX as f32 - 1.001);
        let gz = g[2].clamp(0.0, NZ as f32 - 1.001);
        let (x, y, z) = (gx as usize, g[1] as usize, gz as usize);
        let (fx, fy, fz) = (gx - x as f32, g[1] - y as f32, gz - z as f32);
        let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let row = |y, z| l(self.d[idx(x, y, z)], self.d[idx(x + 1, y, z)], fx);
        l(l(row(y, z), row(y + 1, z), fy), l(row(y, z + 1), row(y + 1, z + 1), fy), fz)
    }

    /// Points out of the soil.
    pub fn normal(&self, p: Vector) -> Vector {
        let e = CELL * 0.6;
        let s = |x, y, z| self.sample(p + Vector::new(x, y, z));
        let g = Vector::new(s(-e, 0., 0.) - s(e, 0., 0.), s(0., -e, 0.) - s(0., e, 0.), s(0., 0., -e) - s(0., 0., e));
        g.normalize_or(Vector::Y)
    }

    /// Scrapes soil away. Returns the amount removed and calls `flip` for each cell that opened.
    pub fn dig(&mut self, c: Vector, r: f32, amount: f32, mut flip: impl FnMut(IVector)) -> f32 {
        let lo = |v: f32, o: f32| (((v - r - o) / CELL).floor().max(0.0)) as usize;
        let hi = |v: f32, o: f32, n: usize| ((((v + r - o) / CELL).ceil().max(0.0)) as usize).min(n - 1);
        let mut removed = 0.0;
        for z in lo(c.z, ORIGIN[2])..=hi(c.z, ORIGIN[2], NZ) {
            for y in lo(c.y, ORIGIN[1])..=hi(c.y, ORIGIN[1], NY) {
                for x in lo(c.x, ORIGIN[0])..=hi(c.x, ORIGIN[0], NX) {
                    let p = Self::point(x, y, z);
                    if p.x.abs() > 12.0 - EDGE || p.z.abs() > 12.0 - EDGE || p.y < ORIGIN[1] + EDGE {
                        continue;
                    }
                    let k = ((r - (p - c).length()) / CELL).clamp(0.0, 1.0);
                    let v = &mut self.d[idx(x, y, z)];
                    if k <= 0.0 || *v <= -1.0 {
                        continue;
                    }
                    let old = *v;
                    *v = (*v - amount * k).max(-1.0);
                    removed += old.max(0.0) - v.max(0.0);
                    if old > 0.0 && *v <= 0.0 {
                        flip(IVector::new(x as i32, y as i32, z as i32));
                    }
                    for cz in z.saturating_sub(2) / CHUNK..=((z + 1) / CHUNK).min(CZ - 1) {
                        for cy in y.saturating_sub(2) / CHUNK..=((y + 1) / CHUNK).min(CY - 1) {
                            for cx in x.saturating_sub(2) / CHUNK..=((x + 1) / CHUNK).min(CX - 1) {
                                self.dirty[(cz * CY + cy) * CX + cx] = true;
                            }
                        }
                    }
                }
            }
        }
        removed
    }

    /// Fraction of open sky above a point, from five upward probes.
    pub fn sky(&self, p: Vector) -> f32 {
        let mut open = 0.0;
        for (dx, dz) in [(0.0, 0.0), (0.55, 0.0), (-0.55, 0.0), (0.0, 0.55), (0.0, -0.55)] {
            let mut y = p.y + 0.3;
            let mut clear = true;
            while y < 0.8 {
                if self.sample(Vector::new(p.x + dx, y, p.z + dz)) > 0.1 {
                    clear = false;
                    break;
                }
                y += CELL;
            }
            open += if clear { 0.2 } else { 0.0 };
        }
        open
    }

    pub fn mesh_chunk(&self, c: usize, verts: &mut Vec<Vertex>, tris: &mut Vec<u32>) {
        verts.clear();
        tris.clear();
        let base = [(c % CX) * CHUNK, (c / CX % CY) * CHUNK, (c / CX / CY) * CHUNK];
        const S: usize = CHUNK + 1;
        let mut ids = vec![u32::MAX; S * S * S];
        let cid = |x: usize, y: usize, z: usize| (z * S + y) * S + x;
        // Local cell 0 is the neighbour chunk's last cell, so that seams line up.
        for lz in 0..S {
            for ly in 0..S {
                for lx in 0..S {
                    let g = [base[0] + lx, base[1] + ly, base[2] + lz];
                    if g[0] == 0 || g[1] == 0 || g[2] == 0 || g[0] >= NX || g[1] >= NY || g[2] >= NZ {
                        continue;
                    }
                    let g = [g[0] - 1, g[1] - 1, g[2] - 1];
                    let mut v = [0.0f32; 8];
                    let mut mask = 0u8;
                    for (i, s) in v.iter_mut().enumerate() {
                        *s = self.d[idx(g[0] + (i & 1), g[1] + (i >> 1 & 1), g[2] + (i >> 2 & 1))];
                        mask |= ((*s > 0.0) as u8) << i;
                    }
                    if mask == 0 || mask == 255 {
                        continue;
                    }
                    let mut sum = Vector::ZERO;
                    let mut n = 0.0;
                    for a in 0..8usize {
                        for bit in [1usize, 2, 4] {
                            let b = a | bit;
                            if b == a || (mask >> a & 1) == (mask >> b & 1) {
                                continue;
                            }
                            let t = v[a] / (v[a] - v[b]);
                            let f = |i: usize, s: usize| (i >> s & 1) as f32;
                            sum += Vector::new(
                                f(a, 0) + (f(b, 0) - f(a, 0)) * t,
                                f(a, 1) + (f(b, 1) - f(a, 1)) * t,
                                f(a, 2) + (f(b, 2) - f(a, 2)) * t,
                            );
                            n += 1.0;
                        }
                    }
                    let p = Self::point(g[0], g[1], g[2]) + sum / n * CELL;
                    let normal = self.normal(p);
                    ids[cid(lx, ly, lz)] = verts.len() as u32;
                    verts.push(Vertex { pos: [p.x, p.y, p.z], normal: pack_normal(normal), color: self.color(p, normal, g), node: 0.0 });
                }
            }
        }
        for lz in 0..CHUNK {
            for ly in 0..CHUNK {
                for lx in 0..CHUNK {
                    let g = [base[0] + lx, base[1] + ly, base[2] + lz];
                    if g[0] >= NX || g[1] >= NY || g[2] >= NZ {
                        continue;
                    }
                    let here = self.d[idx(g[0], g[1], g[2])] > 0.0;
                    let l = [lx, ly, lz];
                    for axis in 0..3 {
                        let mut h = g;
                        h[axis] += 1;
                        if h[0] >= NX || h[1] >= NY || h[2] >= NZ {
                            continue;
                        }
                        let there = self.d[idx(h[0], h[1], h[2])] > 0.0;
                        if here == there {
                            continue;
                        }
                        let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
                        // The edge runs along `axis`; the four cells round it share it.
                        let q = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| {
                            let mut k = l;
                            k[axis] += 1;
                            k[u] += a;
                            k[w] += b;
                            ids[cid(k[0], k[1], k[2])]
                        });
                        if q.contains(&u32::MAX) {
                            continue;
                        }
                        let t = if here { [q[0], q[1], q[2], q[0], q[2], q[3]] } else { [q[0], q[2], q[1], q[0], q[3], q[2]] };
                        tris.extend(t);
                    }
                }
            }
        }
    }

    fn color(&self, p: Vector, n: Vector, g: [usize; 3]) -> [u8; 4] {
        let depth = surface(p.x, p.z) - p.y;
        let sky = self.sky(p);
        let j = hash(g[0] as i32, g[1] as i32, g[2] as i32) * 0.14 + 0.93;
        let c = if depth < 0.13 && n.y > 0.55 {
            let stripe = if ((p.x + 100.0) / 1.5) as i32 % 2 == 0 { 1.0 } else { 0.92 };
            [118.0 * stripe, 190.0 * stripe, 72.0 * stripe]
        } else if depth < 0.6 {
            [142.0, 92.0, 58.0]
        } else if depth < 2.2 {
            [176.0, 112.0, 66.0]
        } else {
            [150.0, 92.0, 82.0]
        };
        let pebble = if hash(g[0] as i32, g[1] as i32 + 99, g[2] as i32) > 0.965 && depth > 0.3 { 1.25 } else { 1.0 };
        let q = |v: f32| (v * j * pebble).min(255.0) as u8;
        [q(c[0]), q(c[1]), q(c[2]), (sky * 255.0) as u8]
    }
}
