//! Everything around the house: lawn, path, fence, hedge, trees and clouds.
//!
//! The lawn is flat where the house and the characters stand, and only gently
//! uneven elsewhere. Tall things keep to the back and the left, so the usual
//! camera at the front right always sees the house.

use crate::characters::shape::Sculpt;
use crate::house::kit::{blossom, noise, rail, slab};
use crate::mesh::{Grain, Material, Mesh, Rng, Surface, box_corners};
use crate::palette::{self, Rgb};
use glam::{Affine3A, EulerRot, FloatExt, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};
use std::ops::Range;

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn soft(c: Rgb) -> Surface {
    Surface::new(c, Material::Soft)
}

fn leaves(c: Rgb) -> Surface {
    Surface::new(c, Material::Leaves)
}

/// Open ground in the colour `c`: grass if the whole of it is green, else sand.
fn open_ground(c: Rgb, whole: Rgb) -> Surface {
    let green = whole.1 > whole.0;
    Surface::new(
        c,
        if green {
            Material::Grass
        } else {
            Material::Soft
        },
    )
}

fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Half the width of the gap in the front fence.
const GATE: f32 = 1.5;

/// What encloses the garden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fence {
    Pickets(Rgb),
    /// Two rough rails between posts.
    Rails(Rgb),
    /// Thin iron bars with points.
    Iron,
    /// Posts with a sagging rope.
    Rope,
    /// A clipped hedge.
    Hedge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trees {
    Leafy,
    Autumn,
    Pines,
    Palms,
    /// Clipped cones and balls.
    Clipped,
}

/// The country beyond the fence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Land {
    pub near: Rgb,
    pub far: Rgb,
    /// Height of the hills: 1 is usual, 0 is flat like the sea.
    pub hills: f32,
    /// Height of the houses next door: 1 is usual, 0 leaves them out.
    pub neighbours: f32,
}

/// The garden's own character.
#[derive(Clone, Debug, PartialEq)]
pub struct Grounds {
    /// Dark and light stripes.
    pub lawn: (Rgb, Rgb),
    /// Width of a stripe in metres.
    pub stripe: f32,
    pub path: Rgb,
    /// Share of the usual tufts and flowers.
    pub plants: f32,
    pub fence: Fence,
    pub trees: Trees,
    pub land: Land,
    /// Washing line, gnome, bird bath and other things that suit an ordinary garden.
    pub clutter: bool,
    /// Places that stay free of plants: x min, z min, x max, z max.
    pub clear: Vec<[f32; 4]>,
}

impl Default for Grounds {
    fn default() -> Self {
        Self {
            lawn: (
                palette::GRASS.shade(0.9),
                palette::GRASS.mix(palette::GRASS_TIP, 0.32),
            ),
            stripe: 1.25,
            path: palette::PATH_STONE,
            plants: 1.0,
            fence: Fence::Pickets(palette::TRIM_CREAM),
            trees: Trees::Leafy,
            land: Land {
                near: palette::GRASS.shade(0.86),
                far: palette::HEDGE,
                hills: 1.0,
                neighbours: 1.0,
            },
            clutter: true,
            clear: Vec::new(),
        }
    }
}

impl Grounds {
    fn clear_at(&self, x: f32, z: f32, by: f32) -> bool {
        let hit =
            |[x0, z0, x1, z1]: &[f32; 4]| x > x0 - by && x < x1 + by && z > z0 - by && z < z1 + by;
        !self.clear.iter().any(hit)
    }
}

/// Measurements that the garden pieces share.
#[derive(Clone, Copy)]
struct Plot {
    /// From the middle of the house to the fence at the sides, in front and behind.
    hx: f32,
    hz: f32,
    back: f32,
    /// Half the house footprint.
    hw: f32,
    hd: f32,
    /// No bumps: the lawn is the top of the real, diggable soil.
    flat: bool,
    /// A fence with a gate stands in front. Without it, the garden ends at the neighbour's.
    gate: bool,
}

impl Plot {
    fn new(half: (f32, f32), house: (f32, f32), flat: bool) -> Self {
        Self {
            hx: half.0,
            hz: half.1,
            back: half.1,
            hw: house.0 * 0.5,
            hd: house.1 * 0.5,
            flat,
            gate: true,
        }
    }

    /// Lawn height: 0 around the house, where characters stand and at the edge.
    fn height(&self, x: f32, z: f32) -> f32 {
        if self.flat {
            return 0.0;
        }
        let (rx, front) = ((self.hw + 2.6).max(5.0), (self.hd + 4.6).max(4.0));
        let out = (x.abs() - rx).max(z - front).max(-(self.hd + 1.0) - z);
        let edge = (self.hx - x.abs()).min(self.hz - z).min(self.back + z);
        let wave = 0.05 + 0.04 * (x * 0.9 + 1.0).sin() + 0.03 * (z * 1.1 + x * 0.4).cos();
        wave * ease(0.0, 1.8, out) * ease(0.0, 1.2, edge)
    }

    /// Grass colour, worn and trodden near the path, lusher in patches.
    fn wear(&self, tone: Rgb, path: Rgb, x: f32, z: f32) -> Rgb {
        let worn = 0.35
            * (1.0 - (x - self.path_x(z)).abs() / 1.3).clamp(0.0, 1.0)
            * ease(self.hd - 0.5, self.hd + 0.5, z);
        let lush = 0.12 * (x * 0.31 + 0.7).sin() * (z * 0.37).cos();
        tone.shade(1.0 + lush).mix(path, worn)
    }

    /// Middle of the path at depth `z`.
    fn path_x(&self, z: f32) -> f32 {
        let t = ((z - self.hd) / (self.hz - self.hd)).clamp(0.0, 1.0);
        -0.12 * self.hw * (1.0 - t) + 0.45 * (t * PI).sin() * (t * 5.0).cos()
    }

    /// Whether something at a point would stand on the house or the path.
    fn taken(&self, x: f32, z: f32, by: f32) -> bool {
        let house = x.abs() < self.hw + by && z.abs() < self.hd + by && self.hw > 0.0;
        house || (z > self.hd - 0.3 && (x - self.path_x(z)).abs() < 0.55 + by)
    }
}

/// A square garden `half` metres from centre to edge, with a clear `house`
/// footprint (width, depth) in the middle and the path leading to +Z.
pub fn garden(half: f32, house: (f32, f32)) -> Mesh {
    let p = Plot::new((half, half), house, false);
    let mut m = lawn(&p);
    let grounds = Grounds::default();
    m.append(&countryside(p.hx, p.hz, &grounds.land));
    m.append(&dressing(&p, &grounds).mesh);
    m
}

/// One of the gardens on a plot. Its house has the front to +Z and its middle at the origin, before
/// the lot is put in its place.
#[derive(Clone, Copy, Debug)]
pub struct Lot<'a> {
    /// Footprint of the house: width, depth.
    pub house: (f32, f32),
    pub grounds: &'a Grounds,
    /// Where the middle of the house is along z. The garden ends at z = 0.
    pub middle: f32,
}

impl Lot<'_> {
    /// The house looks at z = 0, so on that side of it the garden is turned round.
    fn turned(&self) -> bool {
        self.middle > 0.0
    }

    /// The turn from the space of the house to the plot. The house then moves along z.
    pub fn turn(&self) -> Quat {
        if self.turned() {
            Quat::from_xyzw(0.0, 1.0, 0.0, 0.0)
        } else {
            Quat::IDENTITY
        }
    }

    /// Where something that stands in the garden at `at` (x and z), turned by `yaw`, is on the
    /// plot.
    pub fn on_plot(&self, at: Vec2, yaw: f32) -> (Vec2, f32) {
        let shift = Vec2::new(0.0, self.middle);
        if self.turned() {
            (shift - at, yaw + PI)
        } else {
            (shift + at, yaw)
        }
    }

    fn place(&self) -> Affine3A {
        Affine3A::from_rotation_translation(self.turn(), v(0.0, 0.0, self.middle))
    }

    fn plot(&self, half: (f32, f32)) -> Plot {
        Plot {
            back: half.1 - self.middle.abs(),
            gate: false,
            ..Plot::new((half.0, self.middle.abs()), self.house, true)
        }
    }
}

/// A garden for a game whose soil can go away. Colour the top of that soil with
/// [`Turf`].
#[derive(Clone, Debug, Default)]
pub struct Surroundings {
    /// A vertex keeps the number of its thing in `info[1]` (low byte) and
    /// `info[3]` (high byte), as house pieces do.
    pub mesh: Mesh,
    /// Where each thing stands, along x and z. Thing 0 is the land beyond the
    /// fence, which stands nowhere.
    pub feet: Vec<Vec2>,
}

impl Surroundings {
    /// Adds one more thing that stands at `x`, `z` and falls when the soil under
    /// it goes. Its own foot is at the origin.
    pub fn place(&mut self, thing: &Mesh, x: f32, z: f32, yaw: f32) {
        let (number, from) = (self.feet.len(), self.mesh.vertices.len());
        self.feet.push(Vec2::new(x, z));
        let turn = Quat::from_rotation_y(yaw);
        self.mesh.append_at(
            thing,
            Affine3A::from_rotation_translation(turn, v(x, 0.0, z)),
        );
        self.number(from..self.mesh.vertices.len(), number);
    }

    fn number(&mut self, vertices: Range<usize>, number: usize) {
        for v in &mut self.mesh.vertices[vertices] {
            v.info[1] = number as u8;
            v.info[3] = (number >> 8) as u8;
        }
    }
}

/// Everything around the houses but the lawn: the land beyond, each garden, and a low fence in
/// between. `half` goes along x and z.
pub fn surroundings(half: (f32, f32), lots: &[Lot], fence_height: f32) -> Surroundings {
    let land = lots
        .last()
        .map_or(Grounds::default().land, |l| l.grounds.land);
    let mut all = Surroundings {
        mesh: countryside(half.0, half.1, &land),
        feet: vec![Vec2::INFINITY],
    };
    let place = |all: &mut Surroundings, parts: &Parts, at: Affine3A| {
        let first = all.mesh.vertices.len();
        all.mesh.append_at(&parts.mesh, at);
        let mut end = all.mesh.vertices.len();
        for (i, (start, _)) in parts.starts.iter().enumerate().rev() {
            all.number(first + *start..end, all.feet.len() + i);
            end = first + *start;
        }
        all.feet.extend(parts.starts.iter().map(|(_, foot)| {
            let foot = at.transform_point3(v(foot.x, 0.0, foot.y));
            Vec2::new(foot.x, foot.z)
        }));
    };
    for lot in lots {
        place(
            &mut all,
            &dressing(&lot.plot(half), lot.grounds),
            lot.place(),
        );
    }
    let mut middle = Parts::default();
    let end = half.0 - 0.35;
    let color = palette::TRIM_CREAM;
    fence_run(
        &mut middle,
        v(-end, 0.0, 0.0),
        v(end, 0.0, 0.0),
        90,
        |a, b, seed| picket_fence(a, b, fence_height, color, seed),
    );
    place(&mut all, &middle, Affine3A::IDENTITY);
    all
}

/// A mesh that remembers where one thing ends and the next begins.
#[derive(Default)]
struct Parts {
    mesh: Mesh,
    /// First vertex and foot of each thing.
    starts: Vec<(usize, Vec2)>,
}

impl Parts {
    /// The next vertices belong to a thing that stands here.
    fn start(&mut self, x: f32, z: f32) {
        self.starts
            .push((self.mesh.vertices.len(), Vec2::new(x, z)));
    }
}

/// Colours of the lawn of one garden.
#[derive(Clone, Copy)]
struct Lawn {
    plot: Plot,
    middle: f32,
    lawn: (Rgb, Rgb),
    stripe: f32,
    path: Rgb,
}

/// Colours of all lawns on a plot, for soil that can go away.
pub struct Turf(Vec<Lawn>);

impl Turf {
    /// The same sizes as [`surroundings`].
    pub fn new(half: (f32, f32), lots: &[Lot]) -> Self {
        let lawn = |lot: &Lot| Lawn {
            plot: lot.plot(half),
            middle: lot.middle,
            lawn: lot.grounds.lawn,
            stripe: lot.grounds.stripe,
            path: lot.grounds.path,
        };
        Self(lots.iter().map(lawn).collect())
    }

    /// Metres between the corners of untouched lawn that still show the stripes.
    pub fn step(&self) -> f32 {
        if self.0.iter().any(|l| l.stripe < 2.0) {
            0.5
        } else {
            1.0
        }
    }

    /// Mown stripes, worn along the path.
    pub fn look(&self, x: f32, z: f32) -> Surface {
        let side = |l: &&Lawn| (l.middle > 0.0) == (z > 0.0);
        let Some(l) = self.0.iter().find(side) else {
            return open_ground(palette::GRASS, palette::GRASS);
        };
        let (x, z) = if l.middle > 0.0 {
            (-x, l.middle - z)
        } else {
            (x, z - l.middle)
        };
        let stripe = ((x + l.plot.hx) / l.stripe + 0.07 * (z * 1.3).sin()).rem_euclid(2.0);
        // Blend over half a metre, because the soil's vertices are far apart.
        let t = ((stripe - 1.0).abs() * 2.5 - 0.75).clamp(0.0, 1.0);
        let tone = l.lawn.0.mix(l.lawn.1, t);
        open_ground(l.plot.wear(tone, l.path, x, z), l.lawn.0)
    }
}

/// Everything on and around the lawn, but not the lawn itself.
fn dressing(p: &Plot, grounds: &Grounds) -> Parts {
    let mut rng = Rng::new(77);
    let mut m = Parts::default();
    path(&mut m, p, grounds, &mut rng);
    grass(&mut m, p, grounds, &mut rng);
    scatter(&mut m, p, grounds);
    fence_around(&mut m, p, grounds.fence);
    let mut put = |piece: &Mesh, x: f32, z: f32, yaw: f32| {
        if !grounds.clear_at(x, z, 0.8) {
            return;
        }
        m.start(x, z);
        m.mesh.append_at(
            piece,
            Affine3A::from_rotation_translation(
                Quat::from_rotation_y(yaw),
                v(x, p.height(x, z), z),
            ),
        );
    };
    let (w, front, h) = (p.hx - 1.3, p.hz - 1.3, p.back - 1.3);
    let grow = |h: f32, seed: u32, lollipop: bool| match grounds.trees {
        Trees::Leafy => tree(h, seed, lollipop),
        Trees::Autumn => autumn(tree(h, seed, lollipop)),
        Trees::Pines => pine(h * 1.5, seed),
        Trees::Palms => palm(h * 1.1, seed),
        Trees::Clipped => clipped(h * 0.75, lollipop),
    };
    // Trees and hedges: behind the house and on its left.
    put(&grow(4.6, 1, false), -w + 0.6, -h + 0.4, 0.4);
    put(&grow(3.5, 2, true), w - 0.4, -h + 0.2, 1.0);
    put(&grow(3.9, 3, false), -w + 0.2, front * 0.12, 2.0);
    if w > 10.7 {
        put(&grow(5.4, 4, false), w * 0.38, -h, 3.0);
        put(&grow(3.4, 5, true), -w * 0.32, -h + 0.5, 1.7);
        put(&grow(3.0, 6, true), -w + 0.3, front * 0.72, 0.2);
    }
    let bushes: &[(f32, f32, f32)] = &[
        (-0.55, -0.98, 1.3),
        (0.62, -0.97, 1.1),
        (0.1, -1.0, 1.0),
        (-1.0, -0.45, 1.2),
        (-1.02, 0.5, 0.9),
        (1.0, -0.5, 1.0),
        (1.02, 0.25, 0.8),
    ];
    let bushes = if matches!(grounds.trees, Trees::Leafy | Trees::Clipped | Trees::Autumn) {
        bushes
    } else {
        &[]
    };
    for (i, &(x, z, k)) in bushes.iter().enumerate() {
        put(
            &hedge(v(k, 0.55 * k + 0.15, 0.62), 20 + i as u32),
            x * w,
            z * if z < 0.0 { h } else { front },
            if x.abs() > 0.9 { PI * 0.5 } else { 0.0 },
        );
    }
    if !grounds.clutter {
        return m;
    }
    // Things people leave lying about.
    let (right, back) = (p.hw + (p.hx - p.hw) * 0.45, -p.hd - (p.back - p.hd) * 0.3);
    put(&washing_line(3.2), right, back + 1.2, 0.5);
    put(&mailbox(), 2.35, p.hz - 1.0, 0.25);
    put(
        &gnome(),
        -p.hw - if p.hw > 0.0 { 1.6 } else { 2.2 },
        (p.hd - 0.6).max(-1.2),
        0.5,
    );
    put(
        &bird_bath(),
        -(p.hw + (p.hx - p.hw) * 0.5),
        -p.hd * 0.4 - 1.6,
        0.0,
    );
    put(
        &wheelbarrow(),
        p.hw + 1.9,
        (p.hd * 0.2).max(-3.0) - 1.2,
        -0.7,
    );
    put(
        &watering_can(),
        -p.hw * 0.62 - 1.3,
        (p.hd + 0.7).min(p.hz * 0.5) - if p.hw > 0.0 { 0.0 } else { 3.0 },
        2.2,
    );
    m
}

/// Mown stripes with wavy edges; each stripe keeps its own colour.
fn lawn(p: &Plot) -> Mesh {
    let mut m = Mesh::new();
    let stripes = (p.hx * 2.0 / 1.25).round() as i32;
    let w = p.hx * 2.0 / stripes as f32;
    let steps = (p.hz * 2.0 / 0.85).ceil() as i32;
    let h = p.hz * 2.0 / steps as f32;
    let edge = |i: i32, z: f32| {
        let x = -p.hx + w * i as f32;
        if i == 0 || i == stripes {
            x
        } else {
            x + 0.09 * (z * 1.3 + i as f32 * 2.1).sin()
        }
    };
    for i in 0..stripes {
        let tone = if i % 2 == 0 {
            palette::GRASS.shade(0.9)
        } else {
            palette::GRASS.mix(palette::GRASS_TIP, 0.32)
        };
        let base = m.vertices.len() as u32;
        for k in 0..=steps {
            let z = -p.hz + h * k as f32;
            for q in 0..3 {
                let (a, b) = (edge(i, z), edge(i + 1, z));
                let x = a + (b - a) * q as f32 * 0.5;
                let y = |x: f32, z: f32| p.height(x, z);
                let n = v(
                    y(x - 0.1, z) - y(x + 0.1, z),
                    0.2,
                    y(x, z - 0.1) - y(x, z + 0.1),
                );
                m.vertex(
                    v(x, y(x, z), z),
                    n,
                    open_ground(p.wear(tone, palette::PATH_STONE, x, z), tone),
                );
            }
        }
        for k in 0..steps as u32 {
            for q in 0..2 {
                let a = base + k * 3 + q;
                m.quad(a, a + 3, a + 4, a + 1);
            }
        }
    }
    m
}

/// Houses beside the plot stand at least this far from the fence, in metres.
const STREET: f32 = 10.6;

/// Meadow, low hills, neighbours and clouds beyond the fence.
fn countryside(hx: f32, hz: f32, land: &Land) -> Mesh {
    let mut m = Mesh::new();
    const SEGS: i32 = 48;
    const RINGS: i32 = 9;
    let half = hx.max(hz);
    let far = half + 32.0;
    let ground = |a: f32, t: f32| {
        let (s, c) = a.sin_cos();
        // From the fence, whose corners lie at 45 degrees here, to a wide circle.
        let near = 1.0 / s.abs().max(c.abs());
        let (x, z) = (
            c * (hx * near + (far - hx * near) * t),
            s * (hz * near + (far - hz * near) * t),
        );
        let hills = 3.4 + 2.2 * (a * 3.0 + 0.6).sin() + 1.3 * (a * 7.0 + 2.0).sin();
        // Drop away at the rim, so the edge of the world hides behind the hills.
        let y = land.hills * hills * ease(0.22, 0.78, t) * (1.0 - 1.35 * ease(0.8, 1.0, t))
            + 0.35 * land.hills * (x * 0.3).sin() * (z * 0.27).cos() * ease(0.0, 0.3, t);
        v(x, y, z)
    };
    // Angles measured so that the lawn's corners fall on a vertex.
    let base = m.vertices.len() as u32;
    for r in 0..=RINGS {
        for i in 0..=SEGS {
            let (a, t) = (i as f32 / SEGS as f32 * TAU, r as f32 / RINGS as f32);
            let p = ground(a, t);
            let (da, dt) = (TAU / SEGS as f32, 1.0 / RINGS as f32);
            let n = (ground(a, t + dt) - ground(a, t - dt))
                .cross(ground(a - da, t) - ground(a + da, t));
            let field = noise(3, (i % SEGS) / 6, r / 3);
            let c = land
                .near
                .mix(land.far, 0.18 + 0.4 * ease(0.3, 0.9, t))
                .mix(land.near.mix(palette::PAPER, 0.35), 0.35 * field);
            m.vertex(p, n, open_ground(c, land.near));
        }
    }
    let w = SEGS as u32 + 1;
    for r in 0..RINGS as u32 {
        for i in 0..SEGS as u32 {
            let a = base + r * w + i;
            m.quad(a, a + 1, a + w + 1, a + w);
        }
    }
    // Round copses on the slopes.
    for i in 0..if land.hills > 0.2 { 12 } else { 0 } {
        let (a, t) = (
            i as f32 * 0.524 + noise(5, i, 0) * 0.25,
            0.42 + 0.3 * noise(5, i, 1),
        );
        let r = 1.2 + 1.3 * noise(5, i, 2);
        let c = land.far.mix(land.near, 0.5 * noise(5, i, 3));
        m.ball(
            ground(a, t) + Vec3::Y * r * 0.45,
            v(r * 1.25, r, r * 1.1),
            Quat::IDENTITY,
            5,
            leaves(c),
        );
    }
    // The neighbours, seen from behind their hedges.
    let homes = [
        (-2.0, palette::WALL_CORAL, 1.0),
        (-1.5, palette::WALL_BUTTER, 1.15),
        (-0.72, palette::WALL_LILAC, 0.95),
        (-2.75, palette::WALL_LILAC, 1.1),
        (2.55, palette::WALL_BUTTER, 1.0),
        (-0.3, palette::WALL_CORAL, 1.05),
        (0.75, palette::WALL_TEAL, 0.95),
    ];
    for (i, (a, c, k)) in homes.into_iter().enumerate() {
        if land.neighbours == 0.0 {
            break;
        }
        // Beside the plot they stand behind the street, where trucks and cranes drive.
        let near = (30.0 - half).max(9.0) / 32.0;
        let mut places = (0..20).map(|i| ground(a, near + i as f32 * 0.015));
        let clear = |at: &Vec3| !(hx - 3.5..hx + STREET).contains(&at.x.abs());
        let at = places
            .clone()
            .find(clear)
            .or(places.next_back())
            .unwrap_or_default();
        let turn =
            Quat::from_rotation_y((-at.x).atan2(-at.z) + 0.5 * (noise(9, i as i32, 0) - 0.5));
        m.append_at(
            &neighbour(c, i as u32),
            Affine3A::from_scale_rotation_translation(
                v(k, k * land.neighbours, k),
                turn,
                at - Vec3::Y * 0.3,
            ),
        );
    }
    for (i, (a, y, d, k)) in [
        (-2.3, 13.0, 40.0, 1.3),
        (-1.25, 12.5, 40.0, 1.5),
        (-0.55, 16.0, 42.0, 1.1),
        (1.2, 15.0, 44.0, 1.4),
        (0.3, 13.0, 42.0, 1.0),
    ]
    .into_iter()
    .enumerate()
    {
        let (s, c) = f32::sin_cos(a);
        let d = d + (half - 18.0).max(0.0);
        let turn = Quat::from_rotation_y((-c).atan2(-s));
        m.append_at(
            &cloud(i as u32),
            Affine3A::from_scale_rotation_translation(
                Vec3::splat(k * 1.25),
                turn,
                v(c * d, y, s * d),
            ),
        );
    }
    m
}

/// Plain far-off house: body, steep roof, chimney and two lit windows.
fn neighbour(paint: Rgb, seed: u32) -> Mesh {
    let mut m = Mesh::new();
    let n = |i: i32| noise(seed, i, 50);
    let (w, h, d, top) = (2.6 + n(0), 3.0 + 0.8 * n(1), 2.2, 2.4 + 1.4 * n(2));
    let mut body = box_corners(v(-w, 0.0, -d), v(w, h, d));
    for (i, c) in body.iter_mut().enumerate() {
        if i & 2 != 0 {
            c.x *= 1.08;
        }
    }
    m.hexa(body, 0.08, Surface::paint(paint.shade(0.95)));
    let roof = Surface::new(
        if seed.is_multiple_of(2) {
            palette::ROOF_PLUM
        } else {
            palette::ROOF_BRICK
        },
        Material::Grit,
    );
    let (rw, rd, peak) = (w + 0.6, d + 0.7, h + top);
    for s in [1.0f32, -1.0] {
        let q = |x: f32, y: f32, z: f32| v(x * s, y, z * s);
        let f = [
            q(-rw, h - 0.4, rd),
            q(rw, h - 0.4, rd),
            q(rw - 0.3, peak + 0.2 * s, 0.0),
            q(-rw + 0.3, peak - 0.2 * s, 0.0),
        ];
        slab(
            &mut m,
            f,
            f.map(|p| p - v(0.0, 0.3, 0.0)),
            roof,
            roof,
            Surface::paint(palette::TRIM_CREAM),
        );
        let g = Surface::paint(paint);
        let x = w * 0.98;
        let ids = [q(x, h - 0.1, d), q(x, h - 0.1, -d), q(x, peak - 0.35, 0.0)]
            .map(|p| m.vertex(p, Vec3::X * s, g));
        m.tri(ids[0], ids[1], ids[2]);
    }
    m.block(
        v(w * 0.45, peak + 0.1, -0.5),
        v(0.7, 1.7, 0.7),
        0.05,
        Surface::new(palette::BRICK, Material::Grit),
    );
    for x in [-0.45, 0.4] {
        let q = |a: f32, b: f32, z: f32| {
            [(-a, -b), (a, -b), (a, b), (-a, b)].map(|(i, j)| v(x * w + i, h * 0.55 + j, z))
        };
        let frame = Surface::paint(palette::TRIM_CREAM);
        slab(
            &mut m,
            q(0.48, 0.55, d + 0.1),
            q(0.48, 0.55, d - 0.1),
            frame,
            frame,
            frame,
        );
        m.panel(
            q(0.35, 0.42, d + 0.13),
            Surface::new(palette::WINDOW_GLOW, Material::Glow),
        );
    }
    m
}

/// Chunky cloud with a flat bottom, long side along X.
pub fn cloud(seed: u32) -> Mesh {
    let mut m = Mesh::new();
    let puffs = 4 + seed % 2;
    for i in 0..puffs {
        let t = i as f32 / (puffs - 1) as f32 * 2.0 - 1.0;
        let r = (1.0 - t * t * 0.6) * (1.25 + 0.55 * noise(seed, i as i32, 1));
        m.ball(
            v(t * 3.1, r * 0.45, 0.6 * (noise(seed, i as i32, 2) - 0.5)),
            v(r * 1.25, r, r),
            Quat::IDENTITY,
            5,
            Surface::paint(palette::CLOUD),
        );
    }
    m.bend_from(0, |p| {
        if p.y < 0.0 {
            v(p.x, p.y * 0.12, p.z)
        } else {
            p
        }
    });
    m
}

/// Stepping stones, none of them quite in line.
fn path(parts: &mut Parts, p: &Plot, grounds: &Grounds, rng: &mut Rng) {
    let mut z = p.hd + 0.45;
    let mut i = 0;
    while z < p.hz + 0.4 {
        let (rx, rz) = (rng.range(0.42, 0.56), rng.range(0.24, 0.31));
        let x = p.path_x(z) + 0.1 * if i % 2 == 0 { 1.0 } else { -1.0 };
        let y = p.height(x, z);
        parts.start(x, z);
        let m = &mut parts.mesh;
        let turn = rng.range(-0.3, 0.3);
        let c = Surface::new(
            grounds
                .path
                .mix(palette::CONCRETE, rng.unit() * 0.5)
                .shade(rng.range(0.92, 1.1)),
            Material::Grit,
        );
        const N: usize = 11;
        let wobble: [f32; N] = std::array::from_fn(|_| rng.range(0.93, 1.06));
        let ring = |m: &mut Mesh, k: f32, h: f32, up: f32| -> [u32; N] {
            std::array::from_fn(|q| {
                let (s, co) = (q as f32 / N as f32 * TAU).sin_cos();
                let d =
                    Quat::from_rotation_y(turn) * v(co * rx * wobble[q], 0.0, s * rz * wobble[q]);
                m.vertex(
                    v(x, y + h, z) + d * k,
                    d.normalize() * (1.0 - up) + Vec3::Y * up,
                    c,
                )
            })
        };
        let hub = m.vertex(v(x, y + 0.062, z), Vec3::Y, c);
        let (top, rim, low) = (
            ring(m, 0.84, 0.058, 1.0),
            ring(m, 1.0, 0.025, 0.25),
            ring(m, 1.02, -0.04, 0.0),
        );
        for a in 0..N {
            let b = (a + 1) % N;
            m.tri(hub, top[b], top[a]);
            m.quad(top[a], top[b], rim[b], rim[a]);
            m.quad(rim[a], rim[b], low[b], low[a]);
        }
        z += rz * 2.0 + rng.range(0.1, 0.2);
        i += 1;
    }
}

/// Tufts, daisies and tulips, thickest along the fence and the house.
fn grass(parts: &mut Parts, p: &Plot, grounds: &Grounds, rng: &mut Rng) {
    let count = ((p.hx + (p.hz + p.back) * 0.5) * 6.0 * grounds.plants) as i32;
    for i in 0..count {
        let (mut x, mut z) = (
            rng.range(-1.0, 1.0) * (p.hx - 0.3),
            rng.range(-p.back + 0.3, p.hz - 0.3),
        );
        if i % 3 == 0 {
            // Push to the fence line, where the mower cannot reach.
            if rng.unit() < 0.5 {
                x = x.signum() * (p.hx - rng.range(0.2, 0.7))
            } else {
                z = -(p.back - rng.range(0.2, 0.7))
            }
        } else if i % 3 == 1 && p.hw > 0.0 {
            let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
            if rng.unit() < 0.6 {
                (x, z) = (side * (p.hw + rng.range(0.25, 0.6)), rng.range(-p.hd, p.hd))
            } else {
                (x, z) = (
                    rng.range(-p.hw, p.hw),
                    side * (p.hd + rng.range(0.25, 0.55)),
                )
            }
        }
        if !grounds.clear_at(x, z, 0.2)
            || p.taken(x, z, 0.12)
            || (p.hw == 0.0 && (z - 2.0).abs() < 1.3)
        {
            continue;
        }
        parts.start(x, z);
        let m = &mut parts.mesh;
        let at = v(x, p.height(x, z) - 0.02, z);
        let first = m.vertices.len();
        tuft(m, at, rng.range(0.16, 0.32), rng);
        m.tint_from(first, |_, c| c.mix(grounds.lawn.1, 0.35));
        if i % 4 == 0 {
            let petals = [
                palette::CLOUD,
                palette::BLOSSOM,
                palette::WALL_BUTTER,
                palette::WALL_LILAC,
            ][(i / 4) as usize % 4];
            let up = v(rng.range(-0.3, 0.3), 1.0, rng.range(0.1, 0.5));
            let h = rng.range(0.2, 0.36);
            let head = at + v(rng.range(-0.06, 0.06), h, rng.range(-0.06, 0.06));
            blade(m, at, head, 0.022, palette::HEDGE, palette::GRASS);
            blossom(
                m,
                head,
                up,
                rng.range(0.08, 0.13),
                soft(petals),
                Surface::paint(palette::MONEY),
            );
        }
    }
}

/// Small things all over the lawn: short tufts and daisies. Far away nobody sees
/// them, and the coarse copy of the garden has none.
fn scatter(parts: &mut Parts, p: &Plot, grounds: &Grounds) {
    let mut rng = Rng::new(311);
    let area = p.hx * (p.hz + p.back);
    let count = ((area * 0.45).min(130.0) * grounds.plants) as i32;
    for i in 0..count {
        let x = rng.range(-1.0, 1.0) * (p.hx - 0.6);
        let z = rng.range(-p.back + 0.6, p.hz - 0.2);
        let size = rng.range(0.8, 1.25);
        if !grounds.clear_at(x, z, 0.1) || p.taken(x, z, 0.1) {
            continue;
        }
        parts.start(x, z);
        let m = &mut parts.mesh;
        let at = v(x, p.height(x, z), z);
        let turn = rng.range(0.0, TAU);
        let around = |k: f32| v((turn + k).cos(), 0.0, (turn + k).sin());
        match i % 2 {
            // Three daisies.
            0 => {
                for k in [0.0, 2.3, 4.0] {
                    let foot = at + around(k) * 0.09;
                    let head = foot + around(k) * 0.025 + Vec3::Y * (0.10 * size);
                    blade(m, foot, head, 0.008, palette::HEDGE, palette::GRASS);
                    daisy(m, head, 0.055 * size, turn + k);
                }
            }
            _ => {
                for k in 0..4 {
                    let d = around(k as f32 * 1.7);
                    let tip = at + d * (0.10 * size) + Vec3::Y * (0.15 * size);
                    let low = grounds.lawn.0.shade(0.72);
                    blade(m, at + d * 0.02, tip, 0.020, low, palette::GRASS_TIP);
                }
            }
        }
    }
}

/// Five white petals around a yellow middle, seen from above (13 triangles).
fn daisy(m: &mut Mesh, at: Vec3, r: f32, turn: f32) {
    let white = soft(palette::CLOUD);
    let hub = m.vertex(at, Vec3::Y, white);
    let rim: Vec<u32> = (0..10)
        .map(|i| {
            let (s, c) = (turn + i as f32 * TAU / 10.0).sin_cos();
            let (r, y) = if i % 2 == 0 {
                (r, 0.25)
            } else {
                (r * 0.45, 0.0)
            };
            m.vertex(at + v(c * r, r * y, s * r), v(c * 0.3, 1.0, s * 0.3), white)
        })
        .collect();
    for i in 0..10 {
        m.tri(hub, rim[(i + 1) % 10], rim[i]);
    }
    let yellow = Surface::paint(palette::MONEY);
    let eye = [0.0, 1.0, 2.0].map(|i: f32| {
        let (s, c) = (turn + i * TAU / 3.0).sin_cos();
        m.vertex(
            at + v(c * r * 0.42, 0.004, s * r * 0.42),
            v(c, 1.0, s),
            yellow,
        )
    });
    let top = m.vertex(at + Vec3::Y * r * 0.35, Vec3::Y, yellow);
    for i in 0..3 {
        m.tri(eye[(i + 1) % 3], eye[i], top);
    }
}

/// Three-sided blade from `a` to a point at `b`.
fn blade(m: &mut Mesh, a: Vec3, b: Vec3, r: f32, low: Rgb, tip: Rgb) {
    let (x, _, z) = crate::mesh::frame(b - a);
    let d =
        [0.0, 1.0, 2.0].map(|i: f32| (x * (i * TAU / 3.0).cos() + z * (i * TAU / 3.0).sin()) * r);
    for i in 0..3 {
        let j = (i + 1) % 3;
        let n = (d[i] + d[j]).normalize_or(Vec3::X) + Vec3::Y * 0.5;
        let ids = [
            m.vertex(a + d[i], n, soft(low)),
            m.vertex(b, n, soft(tip)),
            m.vertex(a + d[j], n, soft(low)),
        ];
        m.tri(ids[0], ids[1], ids[2]);
    }
}

/// Chunky tuft of five blades.
pub fn tuft(m: &mut Mesh, at: Vec3, h: f32, rng: &mut Rng) {
    let first = rng.range(0.0, TAU);
    for i in 0..5 {
        let a = first + i as f32 * TAU / 5.0;
        let d = v(a.cos(), 0.0, a.sin());
        let k = rng.range(0.7, 1.1);
        blade(
            m,
            at + d * 0.03,
            at + d * (h * rng.range(0.25, 0.55)) + Vec3::Y * h * k,
            0.035,
            palette::GRASS.shade(0.8),
            palette::GRASS_TIP,
        );
    }
}

/// Fence on all four sides, open at the path.
fn fence_around(parts: &mut Parts, p: &Plot, fence: Fence) {
    let e = p.hx - 0.35;
    // Without a gate the sides run on to the low fence in the middle of the plot.
    let f = if p.gate { p.hz - 0.35 } else { p.hz };
    let b = 0.35 - p.back;
    let runs = [
        (v(-e, 0.0, f), v(-GATE, 0.0, f)),
        (v(GATE, 0.0, f), v(e, 0.0, f)),
        (v(e, 0.0, f), v(e, 0.0, b)),
        (v(e, 0.0, b), v(-e, 0.0, b)),
        (v(-e, 0.0, b), v(-e, 0.0, f)),
    ];
    for (i, (a, b)) in runs.into_iter().enumerate() {
        if i < 2 && !p.gate {
            continue;
        }
        fence_run(parts, a, b, 40 + i as u32, |from, to, seed| match fence {
            Fence::Pickets(color) => picket_fence(from, to, 0.95, color, seed),
            Fence::Rails(color) => rail_fence(from, to, color, seed),
            Fence::Iron => iron_fence(from, to),
            Fence::Rope => rope_fence(from, to, seed),
            Fence::Hedge => hedge_fence(from, to),
        });
    }
    if !p.gate {
        return;
    }
    let (post, knob) = match fence {
        Fence::Pickets(color) | Fence::Rails(color) => (color, palette::DOOR_RED),
        Fence::Iron | Fence::Hedge => (palette::PATH_STONE, palette::PATH_STONE.shade(1.1)),
        Fence::Rope => (palette::WOOD_LIGHT, palette::TRIM_CREAM),
    };
    // Gate posts with round tops.
    for x in [-GATE, GATE] {
        let mut gate = Mesh::new();
        gate.block(
            v(0.0, 0.6, 0.0),
            v(0.22, 1.3, 0.22),
            0.04,
            Surface::paint(post),
        );
        gate.ball(
            v(0.0, 1.34, 0.0),
            Vec3::splat(0.15),
            Quat::IDENTITY,
            5,
            Surface::paint(knob),
        );
        parts.start(x, f);
        parts.mesh.append_at(
            &gate,
            Affine3A::from_rotation_translation(
                Quat::from_rotation_z(-0.06 * x.signum()),
                v(x, 0.0, f),
            ),
        );
    }
}

/// A fence in lengths from post to post, so that each can sink without the others.
fn fence_run(
    parts: &mut Parts,
    a: Vec3,
    b: Vec3,
    seed: u32,
    length: impl Fn(Vec3, Vec3, u32) -> Mesh,
) {
    let lengths = ((b - a).length() / 2.4).round().max(1.0);
    for k in 0..lengths as u32 {
        let at = |k: u32| a.lerp(b, k as f32 / lengths);
        let (from, to) = (at(k), at(k + 1));
        let middle = (from + to) * 0.5;
        parts.start(middle.x, middle.z);
        parts.mesh.append(&length(from, to, seed + k * 8));
    }
}

/// A tapered board without its hidden foot (10 triangles).
fn stake(m: &mut Mesh, a: Vec3, b: Vec3, w: f32, taper: f32, s: Surface) {
    let (x, _, z) = crate::mesh::frame(b - a);
    let ring = |at: Vec3, w: f32| [x + z, x - z, -x - z, z - x].map(|d| at + d * (w * 0.5));
    let (low, top) = (ring(a, w), ring(b, w * taper));
    for i in 0..4 {
        let j = (i + 1) % 4;
        m.panel([low[i], low[j], top[j], top[i]], s);
    }
    m.panel(top, s);
}

/// Two rough rails between crooked posts.
fn rail_fence(a: Vec3, b: Vec3, color: Rgb, seed: u32) -> Mesh {
    let mut m = Mesh::new();
    let n = |k: i32| noise(seed, k, 4) - 0.5;
    let wood = |k: i32| Surface::wood(color.shade(1.0 + 0.2 * n(k)), Grain::X);
    let up = |y: f32| Vec3::Y * y;
    stake(
        &mut m,
        a - up(0.05),
        a + up(1.15 + 0.2 * n(0)),
        0.17,
        0.85,
        wood(1),
    );
    for (k, y) in [(2, 0.42), (4, 0.85)] {
        let (p, q) = (a + up(y + 0.12 * n(k)), b + up(y + 0.12 * n(k + 1)));
        stake(&mut m, p, q, 0.1, 0.8, wood(k));
    }
    m
}

/// Railings with points, on a low stone kerb.
fn iron_fence(a: Vec3, b: Vec3) -> Mesh {
    let mut m = Mesh::new();
    let iron = Surface::paint(palette::CABLE_BLACK.mix(palette::METAL_DARK, 0.35));
    let out = (b - a).cross(Vec3::Y).normalize_or(Vec3::Z);
    let kerb = Surface::new(palette::PATH_STONE, Material::Grit);
    let up = |y: f32| Vec3::Y * y;
    let side = |z: f32| [a - up(0.1), b - up(0.1), b + up(0.22), a + up(0.22)].map(|p| p + out * z);
    slab(&mut m, side(0.12), side(-0.12), kerb, kerb, kerb);
    let bar = |y: f32, z: f32| {
        [a + up(y), b + up(y), b + up(y + 0.05), a + up(y + 0.05)].map(|p| p + out * z)
    };
    slab(&mut m, bar(1.0, 0.02), bar(1.0, -0.02), iron, iron, iron);
    for i in 0..6 {
        let p = a.lerp(b, i as f32 / 6.0);
        let tall = if i == 0 { 1.5 } else { 1.28 };
        let w = if i == 0 { 0.1 } else { 0.05 };
        blade(&mut m, p + up(0.2), p + up(tall), w, iron.color, iron.color);
    }
    m
}

/// A post and a rope that sags to the next one.
fn rope_fence(a: Vec3, b: Vec3, seed: u32) -> Mesh {
    let mut m = Mesh::new();
    let lean = v(noise(seed, 1, 1) - 0.5, 0.0, noise(seed, 2, 1) - 0.5) * 0.12;
    let wood = Surface::wood(palette::WOOD_LIGHT.mix(palette::PAPER, 0.3), Grain::Y);
    stake(
        &mut m,
        a - Vec3::Y * 0.05,
        a + lean + Vec3::Y * 0.95,
        0.16,
        0.9,
        wood,
    );
    let rope: Vec<(Vec3, f32)> = (0..=4)
        .map(|i| {
            let t = i as f32 / 4.0;
            let sag = 0.82 - 0.9 * t * (1.0 - t);
            (a.lerp(b, t) + Vec3::Y * sag, 0.03)
        })
        .collect();
    let hemp = Surface::new(palette::ROOT, Material::Cloth);
    rope_tube(&mut m, &rope, hemp);
    m
}

/// A length of clipped hedge that joins the next one without a seam.
fn hedge_fence(a: Vec3, b: Vec3) -> Mesh {
    const STEPS: u32 = 3;
    let mut m = Mesh::new();
    let out = (b - a).cross(Vec3::Y).normalize_or(Vec3::Z);
    // Bumps depend on the place alone, so neighbours agree on them.
    let ring = |t: f32| {
        let at = a.lerp(b, t);
        let bump = |k: i32| {
            noise(
                k as u32,
                (at.x * 4.0).round() as i32,
                (at.z * 4.0).round() as i32,
            ) - 0.5
        };
        [
            (0.36, -0.1),
            (0.44, 0.45),
            (0.3, 1.0),
            (-0.3, 1.0),
            (-0.44, 0.45),
            (-0.36, -0.1),
        ]
        .iter()
        .zip(1..)
        .map(|(&(z, y), k)| at + out * (z + 0.16 * bump(k)) + Vec3::Y * (y + 0.16 * bump(k + 6)))
        .collect::<Vec<_>>()
    };
    let leaf = |y: f32| leaves(palette::HEDGE.mix(palette::GRASS, 0.12 + 0.5 * y.clamp(0.0, 1.0)));
    let normals = [
        (1.0, 0.0),
        (1.0, 0.25),
        (0.6, 0.9),
        (-0.6, 0.9),
        (-1.0, 0.25),
        (-1.0, 0.0),
    ];
    for i in 0..=STEPS {
        for (p, (z, y)) in ring(i as f32 / STEPS as f32).into_iter().zip(normals) {
            m.vertex(p, (out * z + Vec3::Y * y).normalize(), leaf(p.y));
        }
    }
    for i in 0..STEPS * 6 {
        if i % 6 != 5 {
            m.quad(i, i + 6, i + 7, i + 1);
        }
    }
    for (first, way) in [(0, a - b), (STEPS * 6, b - a)] {
        let q = [0, 1, 2, 3, 4, 5].map(|k| m.vertices[(first + k) as usize].position());
        let base = m.vertices.len() as u32;
        for p in q {
            m.vertex(p, way.normalize_or(Vec3::Y), leaf(p.y));
        }
        for [i, j, k, l] in [[0, 1, 4, 5], [1, 2, 3, 4]] {
            if first == 0 {
                m.quad(base + i, base + j, base + k, base + l);
            } else {
                m.quad(base + l, base + k, base + j, base + i);
            }
        }
    }
    m
}

/// Three-sided tube without ends.
fn rope_tube(m: &mut Mesh, path: &[(Vec3, f32)], s: Surface) {
    for w in path.windows(2) {
        let ((a, r), (b, q)) = (w[0], w[1]);
        let (x, _, z) = crate::mesh::frame(b - a);
        let d = [0.0f32, 1.0, 2.0].map(|i| {
            let (sin, cos) = (i * TAU / 3.0).sin_cos();
            x * cos + z * sin
        });
        for i in 0..3 {
            let j = (i + 1) % 3;
            m.panel([a + d[j] * r, a + d[i] * r, b + d[i] * q, b + d[j] * q], s);
        }
    }
}

/// Tall pine: ragged skirts of needles, one above the other.
pub fn pine(h: f32, seed: u32) -> Mesh {
    let mut m = Mesh::new();
    let bark = Surface::wood(palette::WOOD_DARK, Grain::Y);
    stake(
        &mut m,
        v(0.0, -0.1, 0.0),
        v(0.0, h * 0.4, 0.0),
        h * 0.07,
        0.7,
        bark,
    );
    let n = |a: i32, b: i32| noise(seed, a, b);
    for k in 0..4 {
        let t = k as f32 / 4.0;
        let (low, r) = (h * (0.16 + 0.2 * k as f32), h * 0.24 * (1.0 - 0.72 * t));
        let first = m.vertices.len();
        let dark = leaves(palette::HEDGE.mix(palette::SKY_TOP, 0.12));
        let hang = h * 0.035;
        m.lathe(
            v(h * 0.02 * (n(k, 0) - 0.5), low, 0.0),
            &[
                (r * 0.25, hang * 1.5),
                (r, 0.0),
                (r * 0.5, h * 0.14),
                (0.0, h * 0.32),
            ],
            9,
            dark,
        );
        m.bend_from(first, |p| {
            // Lift every other point of the hem.
            let a = p.z.atan2(p.x) * 4.5;
            let out = p.x.hypot(p.z) / r;
            p + Vec3::Y * (hang * a.sin() * out * out)
        });
        m.tint_from(first, |p, c| {
            c.mix(palette::GRASS, 0.55 * ease(low, low + h * 0.3, p.y))
        });
    }
    m
}

/// Leaning palm with drooping leaves and a few nuts.
pub fn palm(h: f32, seed: u32) -> Mesh {
    let mut m = Mesh::new();
    let turn = seed as f32 * 1.9;
    let lean = v(turn.cos(), 0.0, turn.sin()) * h * 0.24;
    let trunk = |t: f32| lean * (t * t) + Vec3::Y * (h * t);
    let path: Vec<(Vec3, f32)> = (0..=6)
        .map(|i| {
            let t = i as f32 / 6.0;
            (
                trunk(t) - Vec3::Y * 0.1,
                h * (0.05 - 0.02 * t) * if i % 2 == 0 { 1.1 } else { 0.92 },
            )
        })
        .collect();
    m.tube(&path, 6, Surface::wood(palette::ROOT.shade(0.85), Grain::X));
    let top = trunk(1.0);
    for i in 0..8 {
        let a = i as f32 * TAU / 8.0 + 0.3 * noise(seed, i, 0);
        let out = v(a.cos(), 0.0, a.sin());
        let side = v(-a.sin(), 0.0, a.cos());
        let reach = h * (0.36 + 0.08 * noise(seed, i, 1));
        let rib = |t: f32| top + out * (reach * t) + Vec3::Y * (h * (0.14 * t - 0.3 * t * t));
        let wide = |t: f32| h * 0.085 * (1.0 - (2.0 * t - 0.75).powi(2) * 0.6).max(0.0);
        for k in 0..3 {
            let (t, u) = (k as f32 / 3.0, (k + 1) as f32 / 3.0);
            let (w, x) = (wide(t), if k == 2 { 0.01 } else { wide(u) });
            let tone = leaves(
                palette::GRASS
                    .mix(palette::HEDGE, 0.5 - 0.2 * t)
                    .shade(0.95),
            );
            for s in [1.0f32, -1.0] {
                // A roof-shaped leaf, seen from both sides.
                let edge = |t: f32, w: f32| rib(t) + side * (s * w) - Vec3::Y * (w * 0.55);
                let q = [rib(t), rib(u), edge(u, x), edge(t, w)];
                m.panel(if s > 0.0 { [q[3], q[2], q[1], q[0]] } else { q }, tone);
                m.panel(if s > 0.0 { q } else { [q[3], q[2], q[1], q[0]] }, tone);
            }
        }
    }
    for i in 0..3 {
        let a = i as f32 * 2.1 + turn;
        m.ball(
            top + v(a.cos() * h * 0.05, -h * 0.035, a.sin() * h * 0.05),
            Vec3::splat(h * 0.035),
            Quat::IDENTITY,
            4,
            Surface::wood(palette::WOOD_DARK, Grain::Y),
        );
    }
    m
}

/// Turns green leaves gold and red.
fn autumn(mut m: Mesh) -> Mesh {
    let gold = palette::WALL_BUTTER.mix(palette::PIPE_COPPER, 0.45);
    for v in &mut m.vertices {
        if v.info[0] == Material::Leaves as u8 && v.color[1] > v.color[0] {
            let c = Rgb(v.color[0], v.color[1], v.color[2]);
            let c = palette::ROOF_BRICK.mix(gold, (c.luma() - 0.3) * 2.6);
            v.color[..3].copy_from_slice(&[c.0, c.1, c.2]);
        }
    }
    m
}

/// A clipped tree in a tub: stacked balls, or a cone.
pub fn clipped(h: f32, balls: bool) -> Mesh {
    let mut m = Mesh::new();
    let tub = Surface::new(palette::PATH_STONE.shade(1.05), Material::Grit);
    m.lathe(
        Vec3::ZERO,
        &[
            (0.3, 0.0),
            (0.42, 0.5),
            (0.47, 0.5),
            (0.47, 0.6),
            (0.0, 0.6),
        ],
        8,
        tub,
    );
    let leaves = leaves(palette::HEDGE);
    let first = m.vertices.len();
    if balls {
        for (y, r) in [(0.42, 0.2), (0.72, 0.145), (0.93, 0.1)] {
            m.ball(
                v(0.0, h * y, 0.0),
                Vec3::splat(h * r),
                Quat::IDENTITY,
                6,
                leaves,
            );
        }
    } else {
        m.lathe(
            v(0.0, 0.62, 0.0),
            &[
                (0.0, 0.0),
                (h * 0.24, 0.05),
                (h * 0.22, h * 0.12),
                (0.06, h * 0.9),
                (0.0, h * 0.95),
            ],
            10,
            leaves,
        );
    }
    m.tint_from(first, |p, c| {
        c.mix(palette::GRASS, 0.65 * ease(0.3 * h, h, p.y))
    });
    m
}

/// Wonky picket fence from `a` to `b`; pickets vary, lean and sometimes miss.
pub fn picket_fence(a: Vec3, b: Vec3, h: f32, color: Rgb, seed: u32) -> Mesh {
    let mut m = Mesh::new();
    let len = (b - a).length();
    let along = (b - a) / len;
    let out = along.cross(Vec3::Y);
    let n = (len / 0.5).round().max(1.0) as i32;
    let posts = (len / 2.4).round().max(1.0) as i32;
    let bob = |i: i32| 0.07 * (noise(seed, i, 9) - 0.5);
    for i in 0..posts {
        for (y, k) in [(0.3, 0), (0.7, 1)] {
            let p = |i: i32| {
                a.lerp(b, i as f32 / posts as f32) + Vec3::Y * (h * y + bob(i * 2 + k)) - out * 0.03
            };
            let (a, b, y, s) = (
                p(i),
                p(i + 1),
                Vec3::Y * 0.04,
                Surface::wood(color.shade(0.86), Grain::X),
            );
            let side = |z: f32| [a - y, b - y, b + y, a + y].map(|q| q + out * z);
            slab(&mut m, side(0.025), side(-0.025), s, s, s);
        }
    }
    // Posts behind the rails, a little higher than them.
    for i in 0..posts {
        let at = a.lerp(b, i as f32 / posts as f32) - out * 0.10;
        let s = Surface::wood(color.shade(0.80), Grain::Y);
        let up = Vec3::Y * (h * 0.86 + bob(i * 2 + 1));
        stake(&mut m, at - Vec3::Y * 0.05, at + up, 0.10, 0.8, s);
    }
    // Paint that has worn thin, so the grain shows.
    let worn = color.mix(palette::CLOUD, 0.5);
    for i in 0..n {
        let r = |k: i32| noise(seed, i, k);
        if r(0) < 0.03 {
            continue;
        }
        let base = a + along * (len * (i as f32 + 0.5) / n as f32);
        let lean = along * ((r(1) - 0.5) * 0.16) + out * ((r(2) - 0.5) * 0.08);
        let top = h * (0.92 + 0.2 * r(3));
        let paint = Surface::wood(worn.shade(0.96 + 0.12 * r(4)), Grain::Y);
        let first = m.vertices.len();
        let (low, high) = (base - Vec3::Y * 0.05, base + lean + Vec3::Y * top);
        picket(&mut m, low, high, out, 0.24 + 0.05 * r(5), 0.05, paint);
        // Splashes from the soil.
        m.tint_from(first, |p, c| {
            let foot = ease(0.15, 0.0, p.y - base.y);
            c.mix(palette::SOIL_TOPSOIL.mix(palette::GRASS, 0.5), 0.45 * foot)
        });
        let post = (i as f32 + 0.5) / n as f32 * posts as f32;
        for (y, k) in [(0.3, 0), (0.7, 1)] {
            let y =
                h * y + bob(post as i32 * 2 + k).lerp(bob(post as i32 * 2 + 2 + k), post.fract());
            let at = low.lerp(high, (y + 0.05) / (top + 0.05));
            for side in [out, -out] {
                nail(&mut m, at + side * 0.024, side);
            }
        }
    }
    m
}

/// The head of a rusty nail (4 triangles).
fn nail(m: &mut Mesh, at: Vec3, out: Vec3) {
    let (x, _, z) = crate::mesh::frame(out);
    let s = Surface::new(
        palette::METAL_DARK.mix(palette::ROOF_BRICK, 0.35),
        Material::Shiny,
    );
    let r = 0.017;
    let ring = [x, z, -x, -z].map(|d| m.vertex(at + d * r, out * 0.4 + d, s));
    let tip = m.vertex(at + out * 0.012, out, s);
    for i in 0..4 {
        m.tri(ring[(i + 1) % 4], ring[i], tip);
    }
}

/// One board with a pointed top (14 triangles).
fn picket(m: &mut Mesh, a: Vec3, b: Vec3, out: Vec3, w: f32, d: f32, s: Surface) {
    let along = (b - a).cross(out).normalize_or(Vec3::X);
    let (x, z, tip) = (
        along * (w * 0.5),
        out * (d * 0.5),
        (b - a).normalize_or(Vec3::Y) * (w * 0.55),
    );
    let outline = [a - x, a + x, b + x * 1.08, b + tip, b - x * 1.08];
    for (side, n) in [(z, out), (-z, -out)] {
        let mut ids = outline.map(|p| m.vertex(p + side, n, s));
        if n != out {
            ids.reverse();
        }
        for k in 1..4 {
            m.tri(ids[0], ids[k], ids[k + 1]);
        }
    }
    // The foot is in the ground.
    for k in 1..5 {
        let (p, q) = (outline[k], outline[(k + 1) % 5]);
        m.panel([p + z, p - z, q - z, q + z], s);
    }
}

/// Lumpy ball of leaves, lighter on top.
fn foliage(m: &mut Mesh, c: Vec3, r: Vec3, detail: u32, seed: u32) {
    let start = m.vertices.len();
    m.ball(
        Vec3::ZERO,
        r,
        Quat::IDENTITY,
        detail,
        leaves(palette::HEDGE),
    );
    let s = seed as f32;
    m.bend_from(start, |p| {
        let q = p / r;
        p * (1.0
            + 0.09 * (q.x * 4.0 + s).sin() * (q.y * 4.3 + s * 0.7).cos()
            + 0.06 * (q.z * 5.0 + s).sin())
    });
    m.tint_from(start, |p, c| {
        c.mix(palette::GRASS, 0.18 + 0.5 * ease(-0.6, 0.9, p.y / r.y))
            .mix(palette::GRASS_TIP, 0.3 * ease(0.4, 1.0, p.y / r.y))
    });
    for vert in &mut m.vertices[start..] {
        vert.pos = (vert.position() + c).to_array();
    }
}

/// Cartoon tree, `h` metres tall: a cloud of three balls, or a lollipop.
pub fn tree(h: f32, seed: u32, lollipop: bool) -> Mesh {
    let mut m = Mesh::new();
    let n = |i: i32| noise(seed, i, 3) - 0.5;
    let bark = Surface::wood(palette::WOOD_DARK.shade(1.05), Grain::Y);
    let top = v(h * 0.12 * n(0), h * 0.62, h * 0.1 * n(1));
    m.tube(
        &[
            (v(0.0, -0.15, 0.0), h * 0.075),
            (v(0.0, h * 0.08, 0.0), h * 0.05),
            (top * 0.6 + v(h * 0.05 * n(2), 0.0, 0.0), h * 0.042),
            (top, h * 0.035),
        ],
        7,
        bark,
    );
    for i in 0..3 {
        // Roots.
        let a = i as f32 * 2.1 + seed as f32;
        let d = v(a.cos(), 0.0, a.sin()) * h * 0.1;
        blade(
            &mut m,
            d * 1.3 - Vec3::Y * 0.02,
            Vec3::Y * h * 0.16,
            h * 0.035,
            bark.color,
            bark.color,
        );
    }
    if lollipop {
        foliage(
            &mut m,
            top + Vec3::Y * h * 0.1,
            v(h * 0.27, h * 0.3, h * 0.27),
            8,
            seed,
        );
    } else {
        let r = h * 0.2;
        for (x, y, z, k) in [
            (-0.95, -0.1, 0.1, 0.95),
            (0.95, 0.0, -0.1, 1.0),
            (0.0, 0.85, 0.0, 1.25),
            (0.15, 0.1, 0.75, 0.85),
        ] {
            foliage(
                &mut m,
                top + v(x, y, z) * r + Vec3::Y * h * 0.05,
                v(1.15, 1.0, 1.1) * (r * k),
                6,
                seed * 7 + (x * 3.0 + 3.0) as u32,
            );
        }
    }
    m
}

/// Rounded, slightly lopsided hedge with `size` as half-widths.
pub fn hedge(size: Vec3, seed: u32) -> Mesh {
    let mut m = Mesh::new();
    foliage(&mut m, Vec3::ZERO, Vec3::ONE, 7, seed);
    // Square the ball off into a clipped box.
    m.bend_from(0, |p| {
        let f = |a: f32| (1.9 * a).tanh() / 1.9f32.tanh();
        v(f(p.x) * size.x, (f(p.y) + 0.9) * size.y, f(p.z) * size.z)
    });
    m
}

/// Mailbox on a leaning post, flag up.
pub fn mailbox() -> Mesh {
    let mut m = Mesh::new();
    m.block(
        v(0.0, 0.5, 0.0),
        v(0.14, 1.1, 0.14),
        0.03,
        Surface::wood(palette::WOOD_LIGHT, Grain::Y),
    );
    m.block(
        v(0.0, 1.08, 0.05),
        v(0.2, 0.08, 0.5),
        0.02,
        Surface::wood(palette::WOOD_DARK, Grain::Z),
    );
    let tin = Surface::new(
        palette::PIPE_WATER.mix(palette::WALL_TEAL, 0.3),
        Material::Shiny,
    );
    // Barrel-topped box: an arch swept along Z.
    let arch: Vec<Vec3> = (0..=10)
        .map(|i| {
            let (s, c) = (PI * i as f32 / 10.0).sin_cos();
            v(c * 0.17, 1.3 + s * 0.16, 0.0)
        })
        .chain([v(-0.17, 1.12, 0.0), v(0.17, 1.12, 0.0)])
        .collect();
    let n = arch.len();
    let c = v(0.0, 1.27, 0.0);
    for (z, side) in [(0.36, 1.0f32), (-0.26, -1.0)] {
        let s = if side > 0.0 {
            tin.color(tin.color.shade(0.75))
        } else {
            tin
        };
        let hub = m.vertex(c + Vec3::Z * z, Vec3::Z * side, s);
        let ids: Vec<u32> = arch
            .iter()
            .map(|p| m.vertex(*p + Vec3::Z * z, Vec3::Z * side, s))
            .collect();
        for i in 0..n {
            let (a, b) = (ids[i], ids[(i + 1) % n]);
            if side > 0.0 {
                m.tri(hub, a, b)
            } else {
                m.tri(hub, b, a)
            }
        }
    }
    // Round on top, with flat sides and a flat floor.
    let (front, back) = (Vec3::Z * 0.36, Vec3::Z * -0.26);
    for i in 0..n {
        let (a, b) = (arch[i], arch[(i + 1) % n]);
        let sides = [a + front, a + back, b + back, b + front];
        if i >= 10 {
            m.panel(sides, tin);
            continue;
        }
        let axis = v(0.0, 1.3, 0.0);
        let normals = [a - axis, a - axis, b - axis, b - axis];
        let ids: [u32; 4] = std::array::from_fn(|k| m.vertex(sides[k], normals[k], tin));
        m.quad(ids[0], ids[1], ids[2], ids[3]);
    }
    // The door stands out a little, with a rim. Two bands hold the tin together.
    let around = |z: f32, k: f32| -> Vec<Vec3> {
        arch.iter()
            .map(|p| c + (*p - c) * k + Vec3::Z * z)
            .collect()
    };
    m.hoop(&around(0.36, 1.0), 0.016, 5, tin);
    for z in [-0.20, 0.12] {
        m.hoop(&around(z, 1.01), 0.010, 4, tin.color(tin.color.shade(0.8)));
    }
    // A hinge below, a plate for the name, and rivets.
    let steel = Surface::new(palette::METAL, Material::Shiny);
    m.block(v(0.0, 1.115, 0.375), v(0.16, 0.03, 0.03), 0.008, steel);
    m.block(
        v(0.0, 1.235, 0.365),
        v(0.20, 0.07, 0.016),
        0.005,
        Surface::paint(palette::PAPER),
    );
    for (x, w) in [(-0.055, 0.045), (0.0, 0.035), (0.055, 0.04)] {
        let ink = Surface::paint(palette::INK);
        m.block(v(x, 1.235, 0.374), v(w, 0.022, 0.006), 0.0, ink);
    }
    for side in [-1.0, 1.0] {
        for z in [-0.20, 0.12] {
            let at = v(side * 0.183, 1.17, z);
            m.ball(at, Vec3::splat(0.013), Quat::IDENTITY, 3, steel);
        }
        // Braces under the shelf.
        m.beam(
            v(0.0, 0.82, side * 0.05),
            v(0.0, 1.05, 0.05 + side * 0.2),
            (0.05, 0.05),
            1.0,
            0.0,
            Surface::wood(palette::WOOD_DARK, Grain::Y),
        );
    }
    m.ball(
        v(0.0, 1.36, 0.38),
        Vec3::splat(0.028),
        Quat::IDENTITY,
        3,
        Surface::new(palette::MONEY, Material::Shiny),
    );
    m.ball(
        v(0.205, 1.26, 0.0),
        v(0.014, 0.026, 0.026),
        Quat::IDENTITY,
        4,
        steel,
    );
    let red = Surface::paint(palette::DOOR_RED);
    m.block(v(0.19, 1.4, 0.0), v(0.03, 0.34, 0.05), 0.01, red);
    m.block(v(0.19, 1.52, 0.08), v(0.035, 0.12, 0.16), 0.01, red);
    m.bend_from(0, |p| p + v(p.y * -0.07, 0.0, p.y * 0.03));
    m
}

/// Our own garden gnome: round as an egg, asleep on its feet under an
/// upside-down flower pot, hugging a lantern.
pub fn gnome() -> Mesh {
    let mut m = Mesh::new();
    let coat = Surface::paint(palette::WALL_LILAC);
    let clay = Surface::new(palette::PIPE_COPPER, Material::Grit);
    let skin = Surface::paint(palette::SKIN_PEACH);
    for x in [-0.1, 0.1] {
        m.ball(
            v(x, 0.05, 0.05),
            v(0.09, 0.07, 0.14),
            Quat::IDENTITY,
            4,
            Surface::paint(palette::BOOT),
        );
    }
    m.lathe(
        Vec3::ZERO,
        &[
            (0.0, 0.04),
            (0.2, 0.06),
            (0.24, 0.2),
            (0.19, 0.4),
            (0.13, 0.5),
            (0.0, 0.54),
        ],
        10,
        coat,
    );
    m.lathe(
        v(0.0, 0.17, 0.0),
        &[(0.235, 0.0), (0.25, 0.01), (0.25, 0.05), (0.235, 0.06)],
        10,
        Surface::paint(palette::WOOD_DARK),
    );
    m.ball(
        v(0.0, 0.53, 0.02),
        v(0.16, 0.14, 0.15),
        Quat::IDENTITY,
        5,
        skin,
    );
    m.ball(
        v(0.0, 0.51, 0.18),
        v(0.06, 0.055, 0.06),
        Quat::IDENTITY,
        4,
        skin.color(palette::BLUSH),
    );
    // Beard like a snowdrift.
    for (x, y, r) in [(0.0, 0.36, 0.11), (-0.09, 0.43, 0.08), (0.09, 0.43, 0.08)] {
        m.ball(
            v(x, y, 0.13),
            v(r, r * 1.1, r * 0.6),
            Quat::IDENTITY,
            4,
            soft(palette::CLOUD),
        );
    }
    for x in [-0.07, 0.07] {
        // Closed eyes.
        m.tube(
            &[
                (v(x - 0.025, 0.575, 0.15), 0.008),
                (v(x, 0.565, 0.165), 0.008),
                (v(x + 0.025, 0.575, 0.15), 0.008),
            ],
            4,
            Surface::paint(palette::EYE_DARK),
        );
    }
    let hat = m.vertices.len();
    m.lathe(
        Vec3::ZERO,
        &[
            (0.0, 0.0),
            (0.21, 0.0),
            (0.22, 0.08),
            (0.18, 0.085),
            (0.12, 0.3),
            (0.0, 0.3),
        ],
        10,
        clay,
    );
    blade(
        &mut m,
        v(0.0, 0.29, 0.0),
        v(0.06, 0.46, 0.0),
        0.02,
        palette::HEDGE,
        palette::GRASS,
    );
    blossom(
        &mut m,
        v(0.06, 0.45, 0.0),
        v(0.3, 1.0, 0.4),
        0.08,
        soft(palette::BLOSSOM),
        Surface::paint(palette::MONEY),
    );
    m.transform_from(
        hat,
        Affine3A::from_rotation_translation(
            Quat::from_euler(EulerRot::XYZ, -0.08, 0.0, 0.16),
            v(0.0, 0.6, 0.0),
        ),
    );
    for x in [-1.0f32, 1.0] {
        m.tube(
            &[
                (v(x * 0.17, 0.4, 0.04), 0.05),
                (v(x * 0.22, 0.28, 0.12), 0.05),
                (v(x * 0.1, 0.24, 0.22), 0.045),
            ],
            5,
            coat,
        );
    }
    m.lathe(
        v(0.0, 0.14, 0.27),
        &[
            (0.0, 0.0),
            (0.05, 0.01),
            (0.065, 0.1),
            (0.04, 0.16),
            (0.0, 0.17),
        ],
        7,
        Surface::new(palette::WINDOW_GLOW, Material::Glow),
    );
    m.transform_from(0, Affine3A::from_scale(Vec3::splat(1.15)));
    m
}

/// Stone bird bath with a visitor.
pub fn bird_bath() -> Mesh {
    let mut m = Mesh::new();
    let stone = Surface::new(palette::CONCRETE.mix(palette::CLOUD, 0.25), Material::Grit);
    m.lathe(
        Vec3::ZERO,
        &[
            (0.0, -0.05),
            (0.3, -0.05),
            (0.27, 0.1),
            (0.12, 0.2),
            (0.1, 0.5),
            (0.16, 0.66),
            (0.46, 0.76),
            (0.48, 0.86),
            (0.4, 0.85),
            (0.3, 0.79),
        ],
        12,
        stone,
    );
    m.lathe(
        Vec3::ZERO,
        &[(0.38, 0.82), (0.0, 0.82)],
        12,
        Surface::new(palette::WINDOW_GLASS, Material::Shiny),
    );
    let feather = Surface::paint(palette::PIPE_WATER);
    m.ball(
        v(0.35, 0.98, 0.1),
        v(0.12, 0.1, 0.09),
        Quat::from_rotation_z(0.3),
        5,
        feather,
    );
    m.ball(
        v(0.25, 1.09, 0.12),
        Vec3::splat(0.07),
        Quat::IDENTITY,
        4,
        feather,
    );
    m.tube(
        &[(v(0.19, 1.09, 0.12), 0.022), (v(0.11, 1.07, 0.12), 0.004)],
        4,
        Surface::paint(palette::MONEY),
    );
    m.beam(
        v(0.44, 1.0, 0.09),
        v(0.6, 1.1, 0.07),
        (0.07, 0.02),
        1.3,
        0.005,
        feather.color(palette::PIPE_WATER.shade(0.8)),
    );
    m.bend_from(0, |p| p + v(p.y * 0.05, 0.0, 0.0));
    m
}

/// Wheelbarrow full of soil, handles towards -Z.
pub fn wheelbarrow() -> Mesh {
    let mut m = Mesh::new();
    let tin = Surface::new(
        palette::DOOR_RED.mix(palette::WALL_CORAL, 0.3),
        Material::Paint,
    );
    let mut tray = box_corners(v(-0.38, 0.38, -0.5), v(0.38, 0.72, 0.52));
    for (i, p) in tray.iter_mut().enumerate() {
        if i & 2 == 0 {
            p.x *= 0.62;
            p.z = p.z * 0.68 - 0.05;
        }
    }
    m.hexa(tray, 0.04, tin);
    let (rim, y) = (
        [(-0.38, -0.5), (0.38, -0.5), (0.38, 0.52), (-0.38, 0.52)],
        0.72,
    );
    rail(
        &mut m,
        &rim.map(|(x, z)| v(x, y, z)),
        Vec3::Y,
        (0.07, 0.06),
        0.02,
        true,
        tin.color(tin.color.shade(0.85)),
    );
    m.ball(
        v(0.0, 0.66, 0.0),
        v(0.34, 0.27, 0.46),
        Quat::IDENTITY,
        5,
        Surface::new(palette::SOIL_TOPSOIL, Material::Grit),
    );
    let wood = Surface::wood(palette::WOOD_LIGHT, Grain::Z);
    for x in [-1.0f32, 1.0] {
        m.beam(
            v(x * 0.12, 0.2, 0.72),
            v(x * 0.32, 0.58, -1.1),
            (0.07, 0.07),
            1.0,
            0.018,
            wood,
        );
        m.beam(
            v(x * 0.24, 0.0, -0.42),
            v(x * 0.22, 0.45, -0.35),
            (0.06, 0.06),
            1.0,
            0.015,
            wood,
        );
    }
    let tyre = m.vertices.len();
    m.lathe(
        Vec3::ZERO,
        &[
            (0.0, -0.05),
            (0.12, -0.06),
            (0.21, -0.05),
            (0.23, 0.0),
            (0.21, 0.05),
            (0.12, 0.06),
            (0.0, 0.05),
        ],
        12,
        Surface::paint(palette::CABLE_BLACK),
    );
    m.transform_from(
        tyre,
        Affine3A::from_rotation_translation(Quat::from_rotation_z(PI * 0.5), v(0.0, 0.22, 0.72)),
    );
    m
}

/// Watering can with its spout along +X.
pub fn watering_can() -> Mesh {
    let mut m = Mesh::new();
    let tin = Surface::new(palette::WALL_BUTTER, Material::Shiny);
    m.lathe(
        Vec3::ZERO,
        &[
            (0.0, 0.0),
            (0.18, 0.0),
            (0.19, 0.02),
            (0.16, 0.34),
            (0.14, 0.35),
            (0.0, 0.31),
        ],
        11,
        tin,
    );
    m.tube(
        &[
            (v(0.15, 0.1, 0.0), 0.035),
            (v(0.3, 0.24, 0.0), 0.028),
            (v(0.42, 0.42, 0.0), 0.024),
        ],
        6,
        tin,
    );
    let rose = m.vertices.len();
    m.lathe(
        Vec3::ZERO,
        &[(0.025, -0.05), (0.075, 0.02), (0.0, 0.035)],
        8,
        tin.color(palette::METAL),
    );
    m.transform_from(
        rose,
        Affine3A::from_rotation_translation(Quat::from_rotation_z(-0.6), v(0.43, 0.44, 0.0)),
    );
    let grip: Vec<(Vec3, f32)> = (0..=6)
        .map(|i| {
            let a = 0.35 + 2.6 * i as f32 / 6.0;
            (v(-0.03 + 0.19 * a.cos(), 0.3 + 0.19 * a.sin(), 0.0), 0.018)
        })
        .collect();
    m.tube(&grip, 5, tin.color(palette::WALL_BUTTER.shade(0.8)));
    m
}

/// Washing line, `len` metres along X, with striped pyjamas, a sheet and socks.
pub fn washing_line(len: f32) -> Mesh {
    let mut m = Mesh::new();
    let x0 = -len * 0.5;
    let wood = Surface::wood(palette::WOOD_DARK, Grain::Y);
    for (x, lean) in [(x0, -0.14), (-x0, 0.12)] {
        m.beam(
            v(x, -0.1, 0.0),
            v(x + lean, 1.95, 0.0),
            (0.1, 0.1),
            0.8,
            0.02,
            wood,
        );
        m.beam(
            v(x + lean, 1.84, -0.3),
            v(x + lean, 1.86, 0.3),
            (0.08, 0.08),
            1.0,
            0.02,
            wood,
        );
    }
    let dip = |x: f32| 1.86 - 0.22 * (1.0 - (x / x0).powi(2));
    let line: Vec<(Vec3, f32)> = (0..=8)
        .map(|i| {
            let x = x0 * 1.04 * (1.0 - i as f32 / 4.0);
            (v(x, dip(x), 0.0), 0.012)
        })
        .collect();
    m.tube(&line, 4, Surface::paint(palette::CLOUD));
    let mut cloth = |a: f32, b: f32, drop: f32, flare: f32, c: [Rgb; 2]| {
        const ROWS: i32 = 5;
        for r in 0..ROWS {
            let row = |t: f32| {
                let k = 1.0 + flare * t;
                let mid = (a + b) * 0.5;
                let (l, h) = (mid + (a - mid) * k, mid + (b - mid) * k);
                let y = |x: f32| dip(x.clamp(x0, -x0)) - drop * t;
                let z = 0.12 * (t * 3.0 + a).sin() * t;
                [v(l, y(l), z), v(h, y(h) + 0.02, z + 0.06 * t)]
            };
            let (t0, t1) = (r as f32 / ROWS as f32, (r + 1) as f32 / ROWS as f32);
            let ([tl, tr], [bl, br]) = (row(t0), row(t1));
            let f = [bl, br, tr, tl].map(|p| p + Vec3::Z * 0.012);
            let s = soft(c[r as usize % 2]);
            slab(&mut m, f, f.map(|p| p - Vec3::Z * 0.024), s, s, s);
        }
    };
    let (stripe, cream) = (
        palette::PIPE_WATER.mix(palette::CLOUD, 0.25),
        palette::CLOUD,
    );
    cloth(
        x0 + 0.3,
        x0 + 1.25,
        0.95,
        0.05,
        [
            palette::BLOSSOM.mix(palette::CLOUD, 0.35),
            palette::BLOSSOM.mix(palette::CLOUD, 0.25),
        ],
    );
    // Pyjama jacket: body and two sleeves; then the trousers.
    cloth(x0 + 1.55, x0 + 1.98, 0.62, 0.12, [stripe, cream]);
    cloth(x0 + 1.4, x0 + 1.55, 0.42, 0.3, [cream, stripe]);
    cloth(x0 + 1.98, x0 + 2.13, 0.42, 0.3, [cream, stripe]);
    cloth(x0 + 2.35, x0 + 2.53, 0.8, 0.15, [stripe, cream]);
    cloth(x0 + 2.54, x0 + 2.72, 0.74, 0.15, [stripe, cream]);
    for (x, c) in [(2.86, palette::DOOR_RED), (3.02, palette::WALL_BUTTER)] {
        cloth(x0 + x - 0.05, x0 + x + 0.05, 0.3, 0.2, [c, c]);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::house::tests::sound;

    #[test]
    fn gardens_are_sound() {
        for (half, house) in [(15.0, (8.0, 6.5)), (9.0, (3.2, 2.6)), (8.0, (0.0, 0.0))] {
            let m = garden(half, house);
            println!("garden {half}: {} triangles", m.triangle_count());
            assert!(
                (8_000..=34_000).contains(&m.triangle_count()),
                "{}",
                m.triangle_count()
            );
            sound("garden", &m);
        }
    }

    const HALF: (f32, f32) = (9.0, 18.0);

    fn lots(grounds: &Grounds) -> [Lot<'_>; 2] {
        [12.0, -12.0].map(|middle| Lot {
            house: (10.0, 8.0),
            grounds,
            middle,
        })
    }

    #[test]
    fn every_fence_and_tree_is_sound() {
        let fences = [
            Fence::Rails(palette::WOOD_LIGHT),
            Fence::Iron,
            Fence::Rope,
            Fence::Hedge,
            Fence::Pickets(palette::TRIM_CREAM),
        ];
        let trees = [
            Trees::Autumn,
            Trees::Pines,
            Trees::Palms,
            Trees::Clipped,
            Trees::Leafy,
        ];
        for (fence, trees) in fences.into_iter().zip(trees) {
            let grounds = Grounds {
                fence,
                trees,
                ..Grounds::default()
            };
            let m = surroundings(HALF, &lots(&grounds), 1.2).mesh;
            sound(&format!("{trees:?} and {fence:?}"), &m);
            let n = m.triangle_count();
            println!("{trees:?} and {fence:?}: {n} triangles");
            assert!(n < 45_000, "{trees:?} and {fence:?}: {n}");
        }
    }

    #[test]
    fn two_gardens_keep_their_things_inside_the_fence() {
        let grounds = Grounds::default();
        let mut all = surroundings(HALF, &lots(&grounds), 1.2);
        let (m, feet) = (all.mesh.clone(), all.feet.clone());
        sound("two gardens", &m);
        // Every thing stays close to the place where it stands.
        for v in &m.vertices {
            let number = usize::from(v.info[1]) | usize::from(v.info[3]) << 8;
            let p = v.position();
            let far = feet[number].distance(Vec2::new(p.x, p.z));
            assert!(number == 0 || far < 3.5, "thing {number} reaches {far} m");
        }
        all.place(&gnome(), 5.0, 5.0, 1.0);
        let last = all.mesh.vertices[m.vertices.len()];
        let number = usize::from(last.info[1]) | usize::from(last.info[3]) << 8;
        assert_eq!(
            (number, all.feet[number]),
            (feet.len(), Vec2::new(5.0, 5.0))
        );
        let on = |x: f32, z: f32| {
            m.vertices.iter().any(|v| {
                let p = v.position();
                (p.x - x).abs() < 0.6 && (p.z - z).abs() < 0.3 && p.y > 0.5
            })
        };
        for z in [-17.65, 0.0, 17.65] {
            assert!(on(3.0, z), "no fence at {z}");
        }
        assert!(on(8.65, 6.0) && on(-8.65, -6.0), "no fence at the sides");
    }

    /// Trucks and cranes drive along both sides of the plot. Low bumps in the meadow are no trouble.
    #[test]
    fn the_street_beside_the_plot_is_free() {
        let half = (12.0, 21.0);
        let m = countryside(half.0, half.1, &Grounds::default().land);
        for v in &m.vertices {
            let p = v.position();
            if (12.8..18.0).contains(&p.x.abs()) && p.z.abs() < 28.0 {
                assert!(p.y < 0.7, "{p} is in the way");
            }
        }
    }

    /// Behind the letter boxes nothing large stands between the houses, where people walk.
    #[test]
    fn the_middle_is_free() {
        let grounds = Grounds::default();
        let m = surroundings(HALF, &lots(&grounds), 1.2).mesh;
        for v in &m.vertices {
            let p = v.position();
            if p.x.abs() < 6.0 && (1.5..7.5).contains(&p.z.abs()) {
                assert!(p.y < 0.6, "{p} is in the way");
            }
        }
    }

    #[test]
    fn both_lawns_look_the_same_from_their_own_house() {
        let grounds = Grounds::default();
        let turf = Turf::new(HALF, &lots(&grounds));
        for (x, z) in [(0.0, 3.0), (4.0, 1.0), (-7.0, 16.0)] {
            assert_eq!(turf.look(x, z).color, turf.look(-x, -z).color);
        }
    }

    #[test]
    fn ground_is_flat_where_things_stand() {
        let p = Plot::new((15.0, 15.0), (8.0, 6.5), false);
        for (x, z) in [
            (0.0, 0.0),
            (5.0, 4.2),
            (-4.9, -4.2),
            (5.5, 6.1),
            (-3.4, 5.6),
            (-0.6, 6.6),
        ] {
            assert_eq!(p.height(x, z), 0.0, "{x} {z}");
        }
        for i in 0..900 {
            let h = p.height((i % 30) as f32 - 15.0, (i / 30) as f32 - 15.0);
            assert!((-0.02..=0.13).contains(&h), "{h}");
        }
        assert_eq!(
            Plot::new((8.0, 8.0), (0.0, 0.0), false).height(4.0, 2.0),
            0.0
        );
    }

    /// The line-up camera looks through the gate and must see nothing in front.
    #[test]
    fn stage_is_clear() {
        let m = garden(8.0, (0.0, 0.0));
        for v in &m.vertices {
            let p = v.position();
            if p.z > 1.3 && p.z < 9.0 && p.x.abs() < 1.2 {
                assert!(p.y < 0.5, "{p} blocks the view");
            }
            if (1.3..2.7).contains(&p.z) && p.x.abs() < 4.2 {
                assert!(p.y < 0.2, "{p} is on the stage");
            }
        }
    }
}
