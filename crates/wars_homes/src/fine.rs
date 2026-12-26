//! Shapes on a roof and below it that only fast PCs draw: gutters with their pipes, the edges of
//! tiles, strips over the gaps of a board roof. They lie on the plain roof of [`Wing::eaves`].

use glam::{Vec2, Vec3};
use wars_art::detail;
use wars_art::home::Fitting;
use wars_art::house::Crook;
use wars_art::mesh::{Grow, Material, Mesh, Rng, Surface};

use crate::shape::Shape;
use crate::shell::{Wing, fitting};

/// The shader lays rows of tiles or boards level on a roof whose normal is lower than this, and up
/// the slope on a flatter one.
const FLAT: f32 = 0.85;
/// The roof of a room ends a little below the plate over it, in half plates.
const TOP: f32 = 1.02;
/// The same for the edge that hangs over the wall.
const EDGE: f32 = 1.38;
/// How wide a gutter is, from its middle.
const R: f32 = 0.075;

/// A roof, or a part of one between two places across the span.
#[derive(Clone, Copy)]
pub struct Cover {
    pub from: f32,
    pub to: f32,
    /// How far it hangs over the walls.
    pub over: f32,
    /// The surface that carries the pattern.
    pub skin: Surface,
    /// Gutters of this colour, with a pipe this far from the middle of the house.
    pub gutter: Option<(Surface, f32)>,
}

impl Wing<'_> {
    /// The whole roof.
    pub fn cover(&self, over: f32, skin: Surface, metal: Surface) -> Cover {
        Cover {
            from: -self.c,
            to: self.c,
            over,
            skin,
            gutter: Some((metal, self.c - 0.28)),
        }
    }

    /// Both ends of a roof, where it hangs over the gables by `share` of what it does at the sides.
    fn reach(&self, r: &Cover, share: f32) -> [f32; 2] {
        [r.from, r.to].map(|end| {
            if end.abs() > self.c - 0.01 {
                end + end.signum() * r.over * share
            } else {
                end
            }
        })
    }

    /// Height of the roof's outer face.
    fn face(&self, along: f32, over: f32) -> f32 {
        let rise = self.block.roof.height / self.s;
        let lift = crate::shell::PLATE * (1.0 + rise * rise).sqrt();
        let edge = along > self.s - 0.12 && over > 0.0;
        self.top + (self.s - along) * rise + lift * if edge { EDGE } else { TOP }
    }

    /// What holds a shape on the roof: the plate below it.
    fn roof_hold(&self, side: f32, along: f32, across: f32) -> Vec3 {
        let along = along.clamp(0.05, self.s - 0.15);
        let across = across.clamp(0.1 - self.c, self.c - 0.1);
        let rise = self.block.roof.height / self.s;
        self.at(side * along, self.top + (self.s - along) * rise, across)
    }

    /// The edge of each row of tiles, or a strip over each second gap between boards. `over` is how
    /// far the roof hangs over. The pattern of the roof stays level while the house bends, so the
    /// shapes look for its lines in the bent house.
    fn courses(&self, crook: &Crook, r: &Cover) -> Vec<Fitting> {
        let Cover { over, skin: s, .. } = *r;
        let Some([columns, rows]) = detail::rows(s.material) else {
            return Vec::new();
        };
        let [wide, high] = detail::metres(s.material);
        let (wide, high) = (wide / columns as f32, high / rows as f32);
        let rise = self.block.roof.height / self.s;
        let level = 1.0 / (1.0 + rise * rise).sqrt() < FLAT;
        let far = self.s + over;
        let [low, high_end] = self.reach(r, 0.7);
        let c = low.abs().max(high_end.abs());
        let within = |across: f32| across > low && across < high_end;
        let mut all = Vec::new();
        for side in [1.0f32, -1.0] {
            let n = (self.at(side * rise, 1.0, 0.0) - self.at(0.0, 0.0, 0.0)).normalize();
            let on = |along: f32, across: f32, lip: f32| {
                self.at(side * along, self.face(along, over), across) + n * lip
            };
            // The place on the roof whose point in the bent house is `across` and `up`.
            let settle = |start: Vec2, want: [Option<f32>; 2]| {
                let mut at = start;
                for _ in 0..4 {
                    let bent = crook.apply(on(at.y, at.x, 0.0));
                    let across = if self.at(0.0, 0.0, 1.0).x == self.at(0.0, 0.0, 0.0).x {
                        bent.z
                    } else {
                        bent.x
                    };
                    at.x += want[0].map_or(0.0, |want| want - across);
                    at.y -= want[1].map_or(0.0, |want| (want - bent.y) / rise);
                }
                at
            };
            if !level {
                let count = (c / (wide.min(high) * 2.0)) as i32;
                for k in -count..=count {
                    let across = k as f32 * high * 2.0;
                    if !within(across) {
                        continue;
                    }
                    let steps = 4;
                    for i in 0..steps {
                        let [a, b] = [i, i + 1].map(|i| {
                            let along = 0.2 + (far + 0.02 - 0.2) * i as f32 / steps as f32;
                            settle(Vec2::new(across, along), [Some(across), None])
                        });
                        let mut m = Mesh::new();
                        self.ridge(&mut m, [a, b], (0.032, 0.026), i + 1 == steps, side, &on, s);
                        all.push(fitting(m, self.roof_hold(side, a.y.midpoint(b.y), a.x)));
                    }
                }
                continue;
            }
            let count = (c / wide) as i32 + 1;
            for row in (self.top / high) as i32 - 2..((self.top + rise * self.s) / high) as i32 + 1
            {
                let y = row as f32 * high;
                let shift = detail::shift(row.rem_euclid(rows as i32) as u32);
                for column in -count..=count {
                    let from = (column as f32 - shift) * wide;
                    let start = Vec2::new(from, self.s - (y - self.top) / rise);
                    let points = [0.03, 0.5, 0.97].map(|k| {
                        let x = from + wide * k;
                        // The lower edge of a tile is round.
                        let y = y + if k == 0.5 { 0.012 } else { 0.035 };
                        settle(start.with_x(x), [Some(x), Some(y)])
                    });
                    let whole = points.iter().all(|p| within(p.x) && p.y > 0.3 && p.y < far);
                    if !whole {
                        continue;
                    }
                    let mut m = Mesh::new();
                    let out = (self.at(side, 0.0, 0.0) - self.at(0.0, 0.0, 0.0)).normalize();
                    for (pair, bow) in points.windows(2).zip([-1.0f32, 1.0]) {
                        let lips = if bow < 0.0 {
                            [0.012, 0.034]
                        } else {
                            [0.034, 0.012]
                        };
                        let low = [0, 1].map(|i| on(pair[i].y, pair[i].x, lips[i]));
                        let foot = [0, 1].map(|i| on(pair[i].y, pair[i].x, -0.01));
                        let high =
                            [0, 1].map(|i| on(pair[i].y - high * 0.7 / rise, pair[i].x, 0.0));
                        let first = m.vertices.len();
                        self.facing(&mut m, [low[0], low[1], high[1], high[0]], n, s);
                        self.facing(
                            &mut m,
                            [foot[0], foot[1], low[1], low[0]],
                            out,
                            s.color(s.color.shade(0.62)),
                        );
                        for v in &mut m.vertices[first..] {
                            let lip = (v.position() - low[0].midpoint(low[1])).dot(n) + 0.03;
                            v.grow(Grow::Up, lip.max(0.01));
                        }
                    }
                    all.push(fitting(m, self.roof_hold(side, points[1].y, points[1].x)));
                }
            }
        }
        all
    }

    /// A strip of three faces from one place on the roof to another.
    #[allow(clippy::too_many_arguments)]
    fn ridge(
        &self,
        m: &mut Mesh,
        [a, b]: [Vec2; 2],
        (half, lip): (f32, f32),
        end: bool,
        side: f32,
        on: &impl Fn(f32, f32, f32) -> Vec3,
        s: Surface,
    ) {
        let point = |at: Vec2, across: f32, lip: f32| on(at.y, at.x + across, lip);
        let up = Vec3::Y;
        let across = self.at(0.0, 0.0, 1.0) - self.at(0.0, 0.0, 0.0);
        let first = m.vertices.len();
        let top = [
            point(a, -half * 0.7, lip),
            point(b, -half * 0.7, lip),
            point(b, half * 0.7, lip),
            point(a, half * 0.7, lip),
        ];
        self.facing(m, top, up, s);
        let dark = s.color(s.color.shade(0.8));
        for k in [-1.0f32, 1.0] {
            let q = [
                point(a, k * half, -0.01),
                point(b, k * half, -0.01),
                point(b, k * half * 0.7, lip),
                point(a, k * half * 0.7, lip),
            ];
            self.facing(m, q, across * k, dark);
        }
        if end {
            let out = self.at(side, 0.0, 0.0) - self.at(0.0, 0.0, 0.0);
            let q = [
                point(b, -half, -0.05),
                point(b, half, -0.05),
                point(b, half * 0.7, lip),
                point(b, -half * 0.7, lip),
            ];
            self.facing(m, q, out, dark);
        }
        for v in &mut m.vertices[first..] {
            v.grow(Grow::Up, lip + 0.02);
        }
    }

    /// Adds four corners in the order that looks towards `out`.
    fn facing(&self, m: &mut Mesh, q: [Vec3; 4], out: Vec3, s: Surface) {
        let turned = (q[1] - q[0]).cross(q[2] - q[0]).dot(out) < 0.0;
        m.panel(if turned { [q[3], q[2], q[1], q[0]] } else { q }, s);
    }

    /// Round tiles over the ridge.
    fn ridge_tiles(&self, r: &Cover) -> Vec<Fitting> {
        const SIDES: usize = 5;
        let rise = self.block.roof.height / self.s;
        let lift = crate::shell::PLATE * (1.0 + rise * rise).sqrt();
        let y = self.top + self.block.roof.height + lift + 0.02;
        let s = r.skin.color(r.skin.color.shade(0.9));
        let [from, to] = self.reach(r, 0.75);
        let count = ((to - from) / 0.4).round();
        (0..count as i32)
            .map(|i| {
                let [a, b] = [i, i + 1].map(|i| from + (to - from) * i as f32 / count);
                let mut m = Mesh::new();
                // Each tile is wider where it covers the next.
                let arch = |across: f32, r: f32| {
                    std::array::from_fn::<_, { SIDES + 1 }, _>(|k| {
                        let turn = std::f32::consts::PI * (0.06 + 0.88 * k as f32 / SIDES as f32);
                        self.at(turn.cos() * r, y - 0.09 + turn.sin() * r * 0.95, across)
                    })
                };
                let hub = self.at(0.0, y - 0.09, a.midpoint(b));
                let (low, high, rim) = (arch(a, 0.17), arch(b + 0.02, 0.205), arch(b + 0.02, 0.17));
                let end = self.at(0.0, 0.0, 1.0) - self.at(0.0, 0.0, 0.0);
                for k in 0..SIDES {
                    let q = [low[k], high[k], high[k + 1], low[k + 1]];
                    let middle = (q[0] + q[2]) * 0.5;
                    self.facing(&mut m, q, middle - hub, s);
                    self.facing(
                        &mut m,
                        [rim[k], high[k], high[k + 1], rim[k + 1]],
                        end,
                        s.color(s.color.shade(0.7)),
                    );
                }
                for v in &mut m.vertices {
                    v.grow(Grow::Up, 0.1);
                }
                let middle = a.midpoint(b).clamp(0.1 - self.c, self.c - 0.1);
                fitting(m, self.at(0.02, y - lift, middle))
            })
            .collect()
    }

    /// Straw that hangs out of the lower edges of a thatched roof.
    fn straw(&self, r: &Cover) -> Vec<Fitting> {
        let rise = self.block.roof.height / self.s;
        let [from, to] = self.reach(r, 0.7);
        let mut rng = Rng::new(331);
        let count = ((to - from) / 0.5).round();
        let mut all = Vec::new();
        for side in [1.0f32, -1.0] {
            let out = (self.at(side, 0.0, 0.0) - self.at(0.0, 0.0, 0.0)).normalize();
            let across = (self.at(0.0, 0.0, 1.0) - self.at(0.0, 0.0, 0.0)).normalize();
            for i in 0..count as i32 {
                let [a, b] = [i, i + 1].map(|i| from + (to - from) * i as f32 / count);
                let mut m = Mesh::new();
                // Bundles in two rows. The lower one hangs, the upper one covers where it starts.
                for (row, long) in [(0.0f32, 0.26f32), (0.22, 0.20)] {
                    for k in 0..7 {
                        let at = a + (b - a) * (k as f32 + rng.range(0.2, 0.8)) / 7.0;
                        let along = self.s + r.over - row + 0.02;
                        let lip = if row == 0.0 { 0.01 } else { 0.03 };
                        let root = self.at(side * along, self.face(along, r.over) + lip, at);
                        let tip = root
                            + out * rng.range(0.05, 0.11)
                            + across * rng.range(-0.05, 0.05)
                            - Vec3::Y * long * rng.range(0.8, 1.25) * (0.5 + 0.5 * rise.min(1.0));
                        let half = across * rng.range(0.035, 0.06);
                        let tone = r.skin.color.shade(rng.range(0.8, 1.2));
                        let q = [
                            root - half,
                            root + half,
                            tip + half * 0.35,
                            tip - half * 0.35,
                        ];
                        self.facing(&mut m, q, out + Vec3::Y * 0.4, r.skin.color(tone));
                    }
                }
                for v in &mut m.vertices {
                    v.grow(Grow::towards(out), 0.2);
                }
                let middle = a.midpoint(b);
                all.push(fitting(m, self.roof_hold(side, self.s, middle)));
            }
        }
        all
    }

    /// Half round gutters below both edges of the roof, with a pipe down to the lawn at one end of
    /// each.
    fn gutters(&self, r: &Cover, (s, pipe): (Surface, f32)) -> Vec<Fitting> {
        let over = r.over;
        let rise = self.block.roof.height / self.s;
        let dark = s.color(s.color.shade(0.6));
        let middle = self.s + over + 0.045;
        let y = self.top - over * rise - 0.01;
        let [from, to] = self.reach(r, 0.7);
        let count = ((to - from) / 1.25).round();
        let mut all = Vec::new();
        for side in [1.0f32, -1.0] {
            let out = self.at(side, 0.0, 0.0) - self.at(0.0, 0.0, 0.0);
            // From afar they lie in the edge of the roof and in the wall.
            let hidden = |mut m: Mesh, depth: f32| {
                m.vertices
                    .iter_mut()
                    .for_each(|v| v.grow(Grow::towards(out), depth));
                m
            };
            for i in 0..count as i32 {
                let [a, b] = [i, i + 1].map(|i| from + (to - from) * i as f32 / count);
                let mut m = Mesh::new();
                let arc = |across: f32, r: f32, k: usize| {
                    let turn = std::f32::consts::PI * k as f32 / 5.0;
                    self.at(side * (middle + turn.cos() * r), y - turn.sin() * r, across)
                };
                let hub = self.at(side * middle, y, a.midpoint(b));
                for k in 0..5 {
                    for (r, s, way) in [(R, s, 1.0), (R - 0.012, dark, -1.0)] {
                        let q = [
                            arc(a, r, k),
                            arc(b, r, k),
                            arc(b, r, k + 1),
                            arc(a, r, k + 1),
                        ];
                        let from = (q[0] + q[2]) * 0.5 - hub;
                        self.facing(&mut m, q, from * way, s);
                    }
                }
                // The front rim and a bracket.
                let rim = [
                    arc(a, R - 0.012, 0),
                    arc(b, R - 0.012, 0),
                    arc(b, R + 0.006, 0),
                    arc(a, R + 0.006, 0),
                ];
                self.facing(&mut m, rim, Vec3::Y, s);
                for k in 0..5 {
                    let r = R + 0.01;
                    let q = [
                        arc(a, r, k),
                        arc(a + 0.04, r, k),
                        arc(a + 0.04, r, k + 1),
                        arc(a, r, k + 1),
                    ];
                    let from = (q[0] + q[2]) * 0.5 - hub;
                    self.facing(&mut m, q, from, dark);
                }
                all.push(fitting(
                    hidden(m, 0.2),
                    self.roof_hold(side, self.s, a.midpoint(b)),
                ));
            }
            // The pipe: a bend back to the wall, then straight down in lengths.
            let across = if r.from + r.to == 0.0 {
                side * pipe
            } else {
                pipe
            };
            let wall = self.s + 0.075;
            let at = |along: f32, y: f32| self.at(side * along, y, across);
            let bend = [
                (at(middle, y - R), 0.042),
                (at(middle, y - R - 0.10), 0.042),
                (at(wall, y - R - 0.42), 0.042),
                (at(wall, y - R - 0.55), 0.042),
            ];
            let m = Shape::new().pipe(&bend, 7, s).done();
            all.push(fitting(
                hidden(m, 0.36),
                self.roof_hold(side, self.s, across),
            ));
            let top = y - R - 0.5;
            let count = (top / 0.9).round();
            for i in 0..count as i32 {
                let [a, b] = [i, i + 1].map(|i| top * i as f32 / count);
                let m = Shape::new()
                    .pipe(&[(at(wall, a), 0.042), (at(wall, b + 0.01), 0.042)], 7, s)
                    // The sleeve over the joint.
                    .pipe(
                        &[(at(wall, b - 0.05), 0.054), (at(wall, b + 0.03), 0.054)],
                        7,
                        s,
                    )
                    .done();
                let hold = self.at(side * (self.s - 0.05), a.midpoint(b).max(0.3), across);
                all.push(fitting(hidden(m, 0.14), hold));
            }
            let shoe = [
                (at(wall, 0.2), 0.05),
                (at(wall + 0.04, 0.09), 0.05),
                (at(wall + 0.17, 0.05), 0.052),
            ];
            let shoe = Shape::new().pipe(&shoe, 7, s).done();
            all.push(fitting(
                hidden(shoe, 0.3),
                self.at(side * (self.s - 0.05), 0.3, across),
            ));
        }
        all
    }
}

/// What belongs into [`wars_art::home::Home::fine`] for one roof.
pub fn roof(w: &Wing, crook: &Crook, r: &Cover) -> Vec<Fitting> {
    let mut all = w.courses(crook, r);
    match r.skin.material {
        Material::Tiles => all.extend(w.ridge_tiles(r)),
        Material::Fur => all.extend(w.straw(r)),
        _ => {}
    }
    if let Some(gutter) = r.gutter {
        all.extend(w.gutters(r, gutter));
    }
    all
}
