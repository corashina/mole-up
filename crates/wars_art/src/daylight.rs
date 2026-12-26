//! Follows rays of light through a coarse copy of both gardens, to see how much of the sky each
//! place sees and how much sun comes back from what is around it. It runs on the processor, in
//! parts, once at load and again around a house that breaks. A picture reads the result once for
//! each pixel.

use crate::mesh::Mesh;
use crate::palette::Rgb;
use glam::{IVec3, Vec2, Vec3, Vec4};

/// Cells for each metre of the copy, in which rays meet things.
const FINE: f32 = 4.0;
/// The light is worked out for a block of two cells along each side.
const BLOCK: i32 = 2;
/// Nothing stands higher than this, in cells.
const HIGH: i32 = 40;
/// Things farther away than this throw no light back and hide no sky, in cells.
const REACH: i64 = 40;
/// Beyond the fence, in metres.
const EDGE: f32 = 1.0;
const RAYS: usize = 48;
/// The share of the sun that things in the shade still throw back, because they get light too.
const SHADE: f32 = 0.06;
/// Bounced light is mostly dark, so the bytes hold twice as much of it.
const BOUNCE: f32 = 2.0;

/// What most of the lawn gets, until somebody looks closer: half of its own colour, and the sky.
pub const OPEN: [u8; 4] = [92, 140, 60, 255];

/// The colour of a cell with something in it, five bits for each part. 0 is air.
type Cell = u16;
const FULL: Cell = 1 << 15;

/// A box of blocks: the lowest corner, and one past the highest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub low: IVec3,
    pub high: IVec3,
}

impl Region {
    pub fn size(&self) -> IVec3 {
        self.high - self.low
    }

    /// What is left of it without another one.
    pub fn without(mut self, hole: Self) -> Vec<Self> {
        if hole.low.cmpge(self.high).any() || hole.high.cmple(self.low).any() {
            return vec![self];
        }
        let mut parts = Vec::new();
        for axis in 0..3 {
            if self.low[axis] < hole.low[axis] {
                let mut part = self;
                part.high[axis] = hole.low[axis];
                self.low[axis] = hole.low[axis];
                parts.push(part);
            }
            if self.high[axis] > hole.high[axis] {
                let mut part = self;
                part.low[axis] = hole.high[axis];
                self.high[axis] = hole.high[axis];
                parts.push(part);
            }
        }
        parts
    }

    fn holds(&self, cell: IVec3) -> bool {
        cell.cmpge(self.low * BLOCK).all() && cell.cmplt(self.high * BLOCK).all()
    }

    fn block(&self, i: usize) -> IVec3 {
        let (i, s) = (i as i32, self.size());
        self.low + IVec3::new(i % s.x, i / s.x % s.y, i / s.x / s.y)
    }

    fn len(&self) -> usize {
        self.size().element_product() as usize
    }
}

/// What a ray meets.
enum Met {
    Sky,
    /// A colour and whether the sun shines on it.
    Thing(Vec3, bool),
}

pub struct Daylight {
    /// From the middle of the plot to the edge of the copy.
    half: Vec2,
    /// Cells along each side.
    size: IVec3,
    /// To the sun.
    sun: Vec3,
    lawn: Vec3,
    dirs: Vec<Vec3>,
    /// What stands in the garden, and then the houses on top of it.
    garden: Vec<Cell>,
    full: Vec<Cell>,
    /// Whether a cell is in the sun: 0 if nobody asked yet, 1 for no and 2 for yes. The last
    /// layer is the lawn.
    sunny: Vec<u8>,
    /// Four bytes for each block, as in the texture.
    texels: Vec<u8>,
    region: Region,
    /// Results of the region, for blocks that have air in them.
    traced: Vec<Option<Vec4>>,
}

impl Daylight {
    /// `half` is half the size of the plot, and `sun` points to the sun.
    pub fn new(half: Vec2, sun: Vec3, lawn: Rgb) -> Self {
        let half = half + EDGE;
        let cells = |metres: f32| {
            let blocks = (metres * FINE / BLOCK as f32).ceil() as i32;
            blocks * BLOCK
        };
        let size = IVec3::new(cells(half.x * 2.0), HIGH, cells(half.y * 2.0));
        let count = size.element_product() as usize;
        let dirs = (0..RAYS).map(|i| {
            let y = 1.0 - (2 * i + 1) as f32 / RAYS as f32;
            let (s, c) = (i as f32 * 2.399_963).sin_cos();
            let r = (1.0 - y * y).sqrt();
            Vec3::new(r * c, y, r * s)
        });
        let blocks = size / BLOCK;
        Self {
            half,
            size,
            sun,
            lawn: lawn.linear().into(),
            dirs: dirs.collect(),
            garden: vec![0; count],
            full: vec![0; count],
            sunny: vec![0; count + (size.x * size.z) as usize],
            texels: OPEN.repeat(blocks.element_product() as usize),
            region: Region {
                low: IVec3::ZERO,
                high: blocks,
            },
            traced: Vec::new(),
        }
    }

    /// Blocks along each side, which is the size of the texture.
    pub fn blocks(&self) -> IVec3 {
        self.size / BLOCK
    }

    /// The whole plot.
    pub fn everything(&self) -> Region {
        Region {
            low: IVec3::ZERO,
            high: self.blocks(),
        }
    }

    /// The lowest corner of the texture on the plot, and what turns metres into a place in it.
    pub fn frame(&self) -> (Vec3, Vec3) {
        let low = Vec3::new(-self.half.x, 0.0, -self.half.y);
        (low, FINE / self.size.as_vec3())
    }

    /// The blocks around a box on the plot.
    pub fn around(&self, low: Vec3, high: Vec3) -> Region {
        let blocks = |p: Vec3| (self.cell(p) / BLOCK as f32).floor().as_ivec3();
        Region {
            low: blocks(low).clamp(IVec3::ZERO, self.blocks()),
            high: (blocks(high) + 1).clamp(IVec3::ZERO, self.blocks()),
        }
    }

    fn cell(&self, p: Vec3) -> Vec3 {
        (p + Vec3::new(self.half.x, 0.0, self.half.y)) * FINE
    }

    fn index(&self, c: IVec3) -> usize {
        (c.x + self.size.x * (c.y + self.size.y * c.z)) as usize
    }

    /// Everything that stands in the garden. Call it before the first house.
    pub fn plant(&mut self, garden: &Mesh) {
        /// Lower things hide nothing.
        const LOW: f32 = 0.3;
        for t in garden.indices.chunks_exact(3) {
            let corners = [0, 1, 2].map(|i| &garden.vertices[t[i] as usize]);
            let places = corners.map(|v| v.position());
            if places.iter().any(|p| p.y > LOW) {
                let [r, g, b, _] = corners[0].color;
                let color = Vec3::new(f32::from(r), f32::from(g), f32::from(b)) / 255.0;
                let everything = self.everything();
                let places = places.map(|p| self.cell(p));
                fill(places, everything, |c| {
                    let i = self.index(c);
                    self.garden[i] = pack(color * color);
                });
            }
        }
        self.full.copy_from_slice(&self.garden);
    }

    /// Takes the houses out of a part of the plot, for [`Self::build`] to put them there again.
    pub fn clear(&mut self, region: Region) {
        self.region = region;
        let (low, high) = (region.low * BLOCK, region.high * BLOCK);
        for z in low.z..high.z {
            for y in low.y..high.y {
                let row = self.index(IVec3::new(low.x, y, z));
                let row = row..row + (high.x - low.x) as usize;
                self.full[row.clone()].copy_from_slice(&self.garden[row]);
            }
        }
    }

    /// Chooses the part of the plot that [`Self::trace`] works out. Everything has to stand.
    pub fn look(&mut self, region: Region) {
        self.region = region;
        self.sunny.fill(0);
        self.traced.clear();
    }

    /// Puts a triangle of a house where it is now. What lies outside the region stays as it was.
    pub fn build(&mut self, corners: [Vec3; 3], color: Vec3) {
        let color = pack(color);
        let corners = corners.map(|p| self.cell(p));
        fill(corners, self.region, |c| {
            let i = self.index(c);
            self.full[i] = color;
        });
    }

    /// Follows rays until they have passed about `work` cells. Returns whether there is more to
    /// do. After the last call, [`Self::texels`] has the new light.
    pub fn trace(&mut self, work: usize) -> bool {
        let mut left = work as i64;
        while self.traced.len() < self.region.len() {
            if left <= 0 {
                return true;
            }
            let block = self.region.block(self.traced.len());
            let light = self.light(block, &mut left);
            self.traced.push(light);
        }
        self.finish();
        false
    }

    /// The colour of the light that comes back from things, and the share of the sky that one
    /// sees. Nothing for a block without air.
    fn light(&mut self, block: IVec3, left: &mut i64) -> Option<Vec4> {
        let low = block * BLOCK;
        let mut air = [IVec3::ZERO; 8];
        let mut count = 0;
        for i in 0..8 {
            let c = low + IVec3::new(i & 1, i >> 1 & 1, i >> 2);
            if self.full[self.index(c)] == 0 {
                air[count] = c;
                count += 1;
            }
        }
        // One free corner of a block is a crack in a wall.
        if count < 2 {
            return None;
        }
        let (mut sky, mut all, mut back) = (0.0, 0.0, Vec3::ZERO);
        for i in 0..RAYS {
            let d = self.dirs[i];
            // The sky counts more the higher it is, as it does for a lawn.
            let weight = if d.y > 0.0 { 0.3 + 0.7 * d.y } else { 0.0 };
            all += weight;
            match self.follow(air[i % count].as_vec3() + 0.5, d, left) {
                Met::Sky => sky += weight,
                Met::Thing(color, lit) => back += color * if lit { 1.0 } else { SHADE },
            }
        }
        Some((back / RAYS as f32).extend(sky / all))
    }

    fn follow(&mut self, from: Vec3, d: Vec3, left: &mut i64) -> Met {
        let (cell, color, before) = match self.walk(from, d, REACH, left) {
            Hit::Out if d.y > 0.0 => return Met::Sky,
            // Far away lies a sunny meadow.
            Hit::Out => return Met::Thing(self.lawn, true),
            Hit::Lawn(i, before) => (self.full.len() + i, self.lawn, before),
            Hit::Cell(i, before) => (i, unpack(self.full[i]), before),
        };
        if self.sunny[cell] == 0 {
            let lit = matches!(self.walk(before, self.sun, i64::MAX, left), Hit::Out);
            self.sunny[cell] = 1 + u8::from(lit);
        }
        Met::Thing(color, self.sunny[cell] == 2)
    }

    /// From cell to cell until something is in the way, or for `reach` cells.
    fn walk(&self, from: Vec3, d: Vec3, reach: i64, left: &mut i64) -> Hit {
        let step = IVec3::new(sign(d.x), sign(d.y), sign(d.z));
        // How far along the ray one cell is, and the next border.
        let far = d.abs().max(Vec3::splat(1e-5)).recip();
        let part = from - from.floor();
        let mut next = Vec3::select(d.cmpgt(Vec3::ZERO), 1.0 - part, part) * far;
        let mut c = from.floor().as_ivec3();
        let mut i = self.index(c) as isize;
        let rows = [
            1,
            self.size.x as isize,
            (self.size.x * self.size.y) as isize,
        ];
        let mut passed = 0;
        let hit = loop {
            let axis = if next.x < next.y && next.x < next.z {
                0
            } else if next.y < next.z {
                1
            } else {
                2
            };
            let before = next[axis];
            passed += 1;
            c[axis] += step[axis];
            i += rows[axis] * step[axis] as isize;
            next[axis] += far[axis];
            // A little before the border, so that the next ray begins in the air.
            let place = || from + d * (before - 0.02);
            if c[axis] < 0 || c[axis] >= self.size[axis] {
                break if axis == 1 && step.y < 0 {
                    Hit::Lawn((c.x + self.size.x * c.z) as usize, place())
                } else {
                    Hit::Out
                };
            }
            if self.full[i as usize] != 0 {
                break Hit::Cell(i as usize, place());
            }
            if passed >= reach {
                break Hit::Out;
            }
        };
        *left -= passed;
        hit
    }

    /// Fills blocks without air from their neighbours, because a wall reads them too.
    fn finish(&mut self) {
        let (region, blocks) = (self.region, self.blocks());
        let size = region.size();
        for (i, light) in self.traced.iter().enumerate() {
            let light = light.unwrap_or_else(|| {
                let own = region.block(i) - region.low;
                let (low, high) = ((own - 1).max(IVec3::ZERO), (own + 2).min(size));
                let (mut sum, mut count) = (Vec4::ZERO, 0.0);
                for z in low.z..high.z {
                    for y in low.y..high.y {
                        for x in low.x..high.x {
                            let near = self.traced[(x + size.x * (y + size.y * z)) as usize];
                            if let Some(near) = near {
                                sum += near;
                                count += 1.0;
                            }
                        }
                    }
                }
                sum / f32::max(count, 1.0)
            });
            let b = region.block(i);
            // The outermost blocks stay open, because everything beyond them reads them.
            let last = blocks - 1;
            if b.x == 0 || b.z == 0 || b.x == last.x || b.z == last.z || b.y == last.y {
                continue;
            }
            let at = 4 * (b.x + blocks.x * (b.y + blocks.y * b.z)) as usize;
            // Roots, because the eye sees small steps in the dark.
            let byte = |v: f32| (v.clamp(0.0, 1.0).sqrt() * 255.0 + 0.5) as u8;
            let light = light * Vec4::new(BOUNCE, BOUNCE, BOUNCE, 1.0);
            self.texels[at..at + 4].copy_from_slice(&light.to_array().map(byte));
        }
    }

    /// The root of twice the light that comes back from things, and of the share of the sky that
    /// one sees. Four bytes for each block, along x, then up, then along z.
    pub fn texels(&self) -> &[u8] {
        &self.texels
    }
}

enum Hit {
    /// Past the edge of the plot or above it.
    Out,
    /// The number of the cell, and the place before it.
    Lawn(usize, Vec3),
    Cell(usize, Vec3),
}

fn sign(v: f32) -> i32 {
    if v < 0.0 { -1 } else { 1 }
}

fn pack(color: Vec3) -> Cell {
    let c = (color.clamp(Vec3::ZERO, Vec3::ONE) * 31.0 + 0.5).as_uvec3();
    FULL | (c.x | c.y << 5 | c.z << 10) as Cell
}

fn unpack(cell: Cell) -> Vec3 {
    let part = |shift: u32| f32::from(cell >> shift & 31) / 31.0;
    Vec3::new(part(0), part(5), part(10))
}

/// Visits the cells of a region that a triangle touches, some of them more than once.
fn fill([a, b, c]: [Vec3; 3], region: Region, mut visit: impl FnMut(IVec3)) {
    let (low, high) = (a.min(b).min(c), a.max(b).max(c));
    let edge = (region.high * BLOCK).as_vec3();
    if high.cmplt((region.low * BLOCK).as_vec3()).any() || low.cmpge(edge).any() {
        return;
    }
    let (ab, ac) = (b - a, c - a);
    // Close enough together that no ray slips through.
    let steps = |side: Vec3| (side.length() / 0.7).ceil().max(1.0) as u32;
    let n = steps(ab).max(steps(ac)).max(steps(c - b));
    let part = 1.0 / n as f32;
    for i in 0..=n {
        let from = a + ab * (i as f32 * part);
        for j in 0..=n - i {
            let cell = (from + ac * (j as f32 * part)).floor().as_ivec3();
            if region.holds(cell) {
                visit(cell);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room of 4 x 3 x 4 m in the middle of the plot. `open` leaves out a wall of this width.
    fn room(open: f32) -> Daylight {
        let mut d = Daylight::new(
            Vec2::splat(7.0),
            Vec3::new(0.0, 0.6, 0.8),
            Rgb::hex(0x60A040),
        );
        d.clear(d.everything());
        let mut wall = |corner: Vec3, a: Vec3, b: Vec3| {
            for t in [
                [corner, corner + a, corner + b],
                [corner + a, corner + b, corner + a + b],
            ] {
                d.build(t, Vec3::splat(0.5));
            }
        };
        let (x, y, z) = (Vec3::X * 4.0, Vec3::Y * 3.0, Vec3::Z * 4.0);
        let low = Vec3::new(-2.0, 0.05, -2.0);
        wall(low + y, x, z);
        wall(low, x, y);
        wall(low, y, z);
        wall(low + x, y, z);
        if open < 4.0 {
            wall(low + z, x * (1.0 - open / 4.0), y);
        }
        d.look(d.everything());
        while d.trace(5000) {}
        d
    }

    /// The light in the middle of the room, or at another place.
    fn at(d: &Daylight, p: Vec3) -> [u8; 4] {
        let b = (d.cell(p) / BLOCK as f32).floor().as_ivec3();
        let size = d.blocks();
        let i = 4 * (b.x + size.x * (b.y + size.y * b.z)) as usize;
        d.texels[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn light_comes_through_holes_and_not_through_walls() {
        let middle = Vec3::Y * 1.4;
        let [closed, window, no_wall] = [0.0, 2.0, 4.0].map(room);
        assert_eq!(at(&closed, middle)[3], 0, "a closed room sees no sky");
        assert!(at(&window, middle)[3] > 20);
        assert!(at(&no_wall, middle)[3] > at(&window, middle)[3]);
        // The sun stands behind the missing wall and shines on the floor.
        assert!(at(&no_wall, middle)[1] > at(&closed, middle)[1] + 20);
        assert!(
            at(&closed, Vec3::new(6.0, 2.0, 6.0))[3] > 200,
            "the garden sees the sky"
        );
    }

    #[test]
    fn a_part_of_the_plot_comes_out_like_the_whole() {
        let mut d = room(1.0);
        let before = d.texels.clone();
        let around = d.around(Vec3::new(-3.0, 0.0, -3.0), Vec3::new(3.0, 4.0, 3.0));
        d.clear(around);
        d.look(around);
        while d.trace(1000) {}
        assert_ne!(d.texels, before, "the room is gone");
        assert_eq!(at(&d, Vec3::Y * 1.4)[3], 255);
    }
}
