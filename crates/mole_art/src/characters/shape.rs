//! Private shape helpers for characters: lofted bodies, limbs, coats, patches
//! that hug a surface, and flat-soled feet. All built on one painted grid.

use crate::mesh::{Mesh, Surface, frame};
use crate::palette::Rgb;
use glam::{Quat, Vec2, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Limbs whose last radius is below this end in a point.
const SHARP: f32 = 0.007;

/// One horizontal slice of a body: height, radius in X and Z, centre X and Z.
pub type Ring = [f32; 5];

/// Smoothly adds slices so that `n` rows pass through the given ones.
#[inline(never)]
pub fn refine(rings: &[Ring], n: usize) -> Vec<Ring> {
    let last = rings.len() - 1;
    let row = |i: usize| {
        let x = i as f32 / (n - 1) as f32 * last as f32;
        let k = (x as usize).min(last - 1);
        let t = x - k as f32;
        std::array::from_fn(|a| {
            let p = [k.saturating_sub(1), k, k + 1, (k + 2).min(last)].map(|j| rings[j][a]);
            let v = 0.5
                * (2.0 * p[1]
                    + (p[2] - p[0]) * t
                    + (2.0 * p[0] - 5.0 * p[1] + 4.0 * p[2] - p[3]) * t * t
                    + (3.0 * p[1] - p[0] - 3.0 * p[2] + p[3]) * t * t * t);
            if a == 1 || a == 2 { v.max(0.0) } else { v }
        })
    };
    (0..n).map(row).collect()
}

/// Nearest front-facing hit of a ray on a mesh.
#[inline(never)]
fn hit(m: &Mesh, o: Vec3, d: Vec3) -> Option<f32> {
    let mut best = None;
    for t in m.indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| m.vertices[t[i] as usize].position());
        let (e1, e2) = (b - a, c - a);
        let p = d.cross(e2);
        let det = e1.dot(p);
        if det < 1e-12 {
            continue;
        }
        let s = o - a;
        let u = s.dot(p) / det;
        let q = s.cross(e1);
        let v = d.dot(q) / det;
        let k = e2.dot(q) / det;
        if u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002 && k > 0.0 && best.is_none_or(|b| k < b) {
            best = Some(k);
        }
    }
    best
}

pub trait Sculpt {
    /// Rows of points, bottom to top, each running from +X towards +Z. Rows
    /// that shrink to a point become poles. `paint` colours whole quads, so
    /// stripes and trims have crisp edges.
    fn grid(
        &mut self,
        rows: &[Vec<Vec3>],
        wrap: bool,
        s: Surface,
        paint: &dyn Fn(usize, usize) -> Rgb,
    );
    /// Stack of oval slices.
    fn loft(
        &mut self,
        rings: &[Ring],
        segs: usize,
        s: Surface,
        paint: &dyn Fn(usize, usize) -> Rgb,
    );
    /// Cloth with thickness around part of a body, from angle `arc.0` to
    /// `arc.1` (0 is +X, a quarter turn is +Z). Columns past `segs` are lining.
    fn coat(
        &mut self,
        rings: &[Ring],
        arc: (f32, f32),
        thick: f32,
        segs: usize,
        s: Surface,
        paint: &dyn Fn(usize, usize) -> Rgb,
    );
    /// Round limb, cheaper than [`Mesh::tube`]. The start is a blunt point meant
    /// to be buried in another shape; the end is round, or sharp if it is thin.
    fn limb(&mut self, path: &[(Vec3, f32)], segs: usize, s: Surface);
    fn limb_painted(
        &mut self,
        path: &[(Vec3, f32)],
        segs: usize,
        s: Surface,
        paint: &dyn Fn(usize) -> Rgb,
    );
    /// Closed ring of tube through `path`.
    fn hoop(&mut self, path: &[Vec3], r: f32, segs: usize, s: Surface);
    /// Part of a stretched ball around its local +Y pole, down to `sweep`
    /// radians from the pole. Open at the rim.
    fn dome(
        &mut self,
        c: Vec3,
        radii: Vec3,
        rot: Quat,
        sweep: f32,
        detail: (usize, usize),
        s: Surface,
    );
    /// A patch laid on `target`, seen from `-dir`. `shape` maps the unit disc
    /// (x to the viewer's right, y up) to metres around `at`.
    #[allow(clippy::too_many_arguments)]
    fn patch(
        &mut self,
        target: &Mesh,
        at: Vec3,
        dir: Vec3,
        detail: (usize, usize),
        lift: (f32, f32),
        s: Surface,
        shape: &dyn Fn(Vec2) -> Vec2,
    );
    /// Sharp-cornered box without a back, for teeth and buckles (10 triangles).
    fn chip(&mut self, c: Vec3, size: Vec3, s: Surface);
    /// Flat-soled foot along +Z from slices of `(z, half width, height)`.
    fn foot(
        &mut self,
        at: Vec3,
        slices: &[(f32, f32, f32)],
        segs: usize,
        s: Surface,
        paint: &dyn Fn(usize, usize) -> Rgb,
    );
}

impl Sculpt for Mesh {
    #[inline(never)]
    fn grid(
        &mut self,
        rows: &[Vec<Vec3>],
        wrap: bool,
        s: Surface,
        paint: &dyn Fn(usize, usize) -> Rgb,
    ) {
        let w = rows[0].len();
        let pole: Vec<bool> = rows
            .iter()
            .map(|r| r.iter().all(|p| p.distance_squared(r[0]) < 1e-10))
            .collect();
        let node = |r: usize, q: usize| r * w + if pole[r] { 0 } else { q % w };
        let at = |r: usize, q: usize| rows[r][q % w];
        let cols = if wrap { w } else { w - 1 };
        let tris = |r: usize, q: usize| {
            let (a, b, c, d) = ((r, q), (r + 1, q), (r + 1, q + 1), (r, q + 1));
            [[a, b, c], [a, c, d]]
        };
        let area = |t: [(usize, usize); 3]| {
            let [a, b, c] = t.map(|(r, q)| at(r, q));
            (b - a).cross(c - a)
        };
        let mut normals = vec![Vec3::ZERO; rows.len() * w];
        for r in 0..rows.len() - 1 {
            for q in 0..cols {
                for t in tris(r, q) {
                    // Unit face normals weighted by the root of the area keep
                    // thin rims round without letting slivers dominate.
                    let n = area(t);
                    let n = n / n.length().sqrt().max(1e-9);
                    for (r, q) in t {
                        normals[node(r, q)] += n;
                    }
                }
            }
        }
        let mut made: Vec<Vec<(Rgb, u32)>> = vec![vec![]; normals.len()];
        for r in 0..rows.len() - 1 {
            for q in 0..cols {
                let s = s.color(paint(r, q));
                for t in tris(r, q) {
                    if area(t).length_squared() < 1e-14 {
                        continue;
                    }
                    let ids = t.map(|(r, q)| {
                        let n = node(r, q);
                        if let Some((_, i)) = made[n].iter().find(|(c, _)| *c == s.color) {
                            return *i;
                        }
                        let i = self.vertex(at(r, q), normals[n], s);
                        made[n].push((s.color, i));
                        i
                    });
                    self.tri(ids[0], ids[1], ids[2]);
                }
            }
        }
    }

    #[inline(never)]
    fn loft(
        &mut self,
        rings: &[Ring],
        segs: usize,
        s: Surface,
        paint: &dyn Fn(usize, usize) -> Rgb,
    ) {
        let rows: Vec<Vec<Vec3>> = rings
            .iter()
            .map(|[y, rx, rz, cx, cz]| {
                (0..segs)
                    .map(|q| {
                        let (sn, cs) = (TAU * q as f32 / segs as f32).sin_cos();
                        vec3(cx + rx * cs, *y, cz + rz * sn)
                    })
                    .collect()
            })
            .collect();
        self.grid(&rows, true, s, paint);
    }

    #[inline(never)]
    fn coat(
        &mut self,
        rings: &[Ring],
        arc: (f32, f32),
        thick: f32,
        segs: usize,
        s: Surface,
        paint: &dyn Fn(usize, usize) -> Rgb,
    ) {
        let row = |[y, rx, rz, cx, cz]: Ring, inset: [f32; 2]| -> Vec<Vec3> {
            let p = |q: usize, inset: f32| {
                let (sn, cs) = (arc.0 + (arc.1 - arc.0) * q as f32 / segs as f32).sin_cos();
                vec3(cx + (rx - inset) * cs, y, cz + (rz - inset) * sn)
            };
            (0..=segs)
                .map(|q| p(q, inset[0]))
                .chain((0..=segs).rev().map(|q| p(q, inset[1])))
                .collect()
        };
        let mid = [thick * 0.35, thick * 0.65];
        let (first, last) = (rings[0], rings[rings.len() - 1]);
        let soft = |r: Ring, d: f32| [r[0] + d, r[1], r[2], r[3], r[4]];
        let rows: Vec<_> = std::iter::once(row(soft(first, -thick * 0.3), mid))
            .chain(rings.iter().map(|r| row(*r, [0.0, thick])))
            .chain(std::iter::once(row(soft(last, thick * 0.3), mid)))
            .collect();
        self.grid(&rows, true, s, paint);
        // Close the thin slot along both hems.
        let w = segs * 2 + 2;
        for (row, up) in [(&rows[0], false), (&rows[rows.len() - 1], true)] {
            let n = if up { Vec3::Y } else { Vec3::NEG_Y };
            let ids: Vec<u32> = row
                .iter()
                .map(|p| {
                    self.vertex(
                        *p,
                        n,
                        s.color(paint(if up { rows.len() - 2 } else { 0 }, 1)),
                    )
                })
                .collect();
            for q in 0..segs {
                let [a, b, c, d] = [ids[q], ids[q + 1], ids[w - 2 - q], ids[w - 1 - q]];
                if up {
                    self.quad(d, c, b, a)
                } else {
                    self.quad(a, b, c, d)
                }
            }
        }
    }

    #[inline(never)]
    fn limb(&mut self, path: &[(Vec3, f32)], segs: usize, s: Surface) {
        self.limb_painted(path, segs, s, &|_| s.color);
    }

    #[inline(never)]
    fn limb_painted(
        &mut self,
        path: &[(Vec3, f32)],
        segs: usize,
        s: Surface,
        paint: &dyn Fn(usize) -> Rgb,
    ) {
        let last = path.len() - 1;
        let dir = |i: usize| {
            (path[(i + 1).min(last)].0 - path[i.saturating_sub(1)].0).normalize_or(Vec3::Y)
        };
        let mut x = frame(dir(0)).0;
        let mut rows = vec![];
        let ring = |c: Vec3, r: f32, d: Vec3, x: Vec3| -> Vec<Vec3> {
            let z = x.cross(d);
            (0..segs)
                .map(|q| {
                    let (st, ct) = (TAU * q as f32 / segs as f32).sin_cos();
                    c + (x * ct + z * st) * r
                })
                .collect()
        };
        for (i, &(p, r)) in path.iter().enumerate() {
            let d = dir(i);
            x = (x - d * x.dot(d)).normalize_or(frame(d).0);
            if i == 0 {
                rows.push(vec![p - d * r * 0.6; segs]);
            }
            if i == last && r < SHARP {
                rows.push(vec![p; segs]);
                break;
            }
            rows.push(ring(p, r, d, x));
            if i == last {
                rows.push(ring(p + d * r * 0.6, r * 0.75, d, x));
                rows.push(vec![p + d * r * 0.95; segs]);
            }
        }
        // `x` then `z` runs from +X towards +Z when the limb points up.
        self.grid(&rows, true, s, &|r, _| {
            paint(r.saturating_sub(1).min(last.saturating_sub(1)))
        });
    }

    #[inline(never)]
    fn hoop(&mut self, path: &[Vec3], r: f32, segs: usize, s: Surface) {
        let n = path.len();
        let c = path.iter().sum::<Vec3>() / n as f32;
        let ring = |i: usize| -> Vec<Vec3> {
            let d = (path[(i + 1) % n] - path[(i + n - 1) % n]).normalize_or(Vec3::Y);
            let out = path[i % n] - c;
            let x = (out - d * out.dot(d)).normalize_or(Vec3::X);
            let z = x.cross(d);
            (0..segs)
                .map(|q| {
                    let (st, ct) = (TAU * q as f32 / segs as f32).sin_cos();
                    path[i % n] + (x * ct + z * st) * r
                })
                .collect()
        };
        let mut rows: Vec<_> = (0..n).map(ring).collect();
        rows.push(rows[0].clone());
        self.grid(&rows, true, s, &|_, _| s.color);
    }

    #[inline(never)]
    fn dome(
        &mut self,
        c: Vec3,
        radii: Vec3,
        rot: Quat,
        sweep: f32,
        detail: (usize, usize),
        s: Surface,
    ) {
        let (n, segs) = detail;
        let rows: Vec<Vec<Vec3>> = (0..=n)
            .map(|r| {
                let (sp, cp) = (sweep * (1.0 - r as f32 / n as f32)).sin_cos();
                (0..segs)
                    .map(|q| {
                        let (st, ct) = (TAU * q as f32 / segs as f32).sin_cos();
                        c + rot * (vec3(sp * ct, cp, sp * st) * radii)
                    })
                    .collect()
            })
            .collect();
        self.grid(&rows, true, s, &|_, _| s.color);
    }

    #[inline(never)]
    fn patch(
        &mut self,
        target: &Mesh,
        at: Vec3,
        dir: Vec3,
        detail: (usize, usize),
        lift: (f32, f32),
        s: Surface,
        shape: &dyn Fn(Vec2) -> Vec2,
    ) {
        let d = dir.normalize_or(Vec3::NEG_Z);
        let hint = if d.y.abs() < 0.9 {
            Vec3::Y
        } else {
            Vec3::NEG_Z * d.y.signum()
        };
        let up = (hint - d * hint.dot(d)).normalize();
        let right = d.cross(up);
        let (n, segs) = detail;
        let middle = hit(target, at - d * 2.0, d).unwrap_or(2.0);
        let rows: Vec<Vec<Vec3>> = (0..=n)
            .map(|r| {
                let rho = 1.0 - r as f32 / n as f32;
                (0..segs)
                    .map(|q| {
                        let (st, ct) = (TAU * q as f32 / segs as f32).sin_cos();
                        let o = shape(Vec2::new(-ct, st) * rho);
                        let p = at + right * o.x + up * o.y - d * 2.0;
                        let k = hit(target, p, d)
                            .filter(|k| (k - middle).abs() < 0.3)
                            .unwrap_or(middle);
                        p + d * (k - lift.0 - lift.1 * (1.0 - rho * rho))
                    })
                    .collect()
            })
            .collect();
        self.grid(&rows, true, s, &|_, _| s.color);
    }

    #[inline(never)]
    fn chip(&mut self, c: Vec3, size: Vec3, s: Surface) {
        let h = size * 0.5;
        let p = |x: f32, y: f32| c + h * vec3(x, y, 1.0);
        let front = [p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)];
        let back = Vec3::Z * size.z;
        self.panel(front, s);
        for i in 0..4 {
            let (a, b) = (front[i], front[(i + 1) % 4]);
            self.panel([a - back, b - back, b, a], s);
        }
    }

    #[inline(never)]
    fn foot(
        &mut self,
        at: Vec3,
        slices: &[(f32, f32, f32)],
        segs: usize,
        s: Surface,
        paint: &dyn Fn(usize, usize) -> Rgb,
    ) {
        const SOLE: f32 = 0.018;
        let rows: Vec<Vec<Vec3>> = slices
            .iter()
            .rev()
            .map(|(z, w, h)| {
                (0..segs)
                    .map(|q| {
                        if *w == 0.0 {
                            return at + vec3(0.0, h * 0.5, *z);
                        }
                        let (st, ct) = (TAU * q as f32 / segs as f32).sin_cos();
                        let y = if st >= 0.0 {
                            SOLE + (h - SOLE).max(0.0) * st.powf(0.8)
                        } else {
                            SOLE * (1.0 + st.max(-0.9) / 0.9)
                        };
                        let k = if st < 0.0 { 0.94 } else { 1.0 };
                        at + vec3(w * ct * k, y, *z)
                    })
                    .collect()
            })
            .collect();
        self.grid(&rows, true, s, paint);
    }
}

/// Turn that points a dome's pole along `d`.
#[inline(never)]
pub fn toward(d: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, d.normalize())
}

/// A half ball, for [`Sculpt::dome`].
pub const HALF: f32 = FRAC_PI_2;
