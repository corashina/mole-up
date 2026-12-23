//! Diggable soil: a density field on a 25 cm grid.

use feud_levels::Plot;
use rapier3d::math::{IVector, Vector};

/// Size of a soil cell in metres.
pub const CELL: f32 = 0.25;
/// Cells along each side of a block that is meshed and redrawn as a unit.
pub const CHUNK: usize = 16;
/// Soil this close to the edge of the garden or to the bedrock can't be dug.
const MARGIN: f32 = 0.9;
/// Share of a load that soil still carries once water has turned it to mud.
const MUD_HOLDS: f32 = 0.35;

pub struct Soil {
    size: [usize; 3],
    origin: Vector,
    density: Vec<f32>,
    /// Water turned it to mud.
    wet: Vec<bool>,
    chunks: [usize; 3],
    changed: Vec<bool>,
}

/// A box in the ground without soil: a footing or a cellar room.
pub type Hollow = (Vector, Vector);

impl Soil {
    #[must_use]
    pub fn new(plot: &Plot, hollows: &[Hollow]) -> Self {
        let cells = |length: f32| (length / CELL).round() as usize;
        let size = [
            cells(plot.half[0] * 2.0) + 1,
            cells(plot.soil_depth) + 6,
            cells(plot.half[1] * 2.0) + 1,
        ];
        // The lawn lies halfway between two samples, which keeps it perfectly flat.
        let origin = Vector::new(-plot.half[0], CELL * (3.5 - size[1] as f32), -plot.half[1]);
        let layer = (0..size[1]).flat_map(|y| {
            let height = origin.y + y as f32 * CELL;
            std::iter::repeat_n((-height / CELL).clamp(-1.0, 1.0), size[0])
        });
        let layer: Vec<f32> = layer.collect();
        let density = layer.repeat(size[2]);
        let chunks = size.map(|n| (n - 1).div_ceil(CHUNK));
        let changed = vec![true; chunks.iter().product()];
        let mut soil = Self {
            size,
            origin,
            wet: vec![false; density.len()],
            density,
            chunks,
            changed,
        };
        for hollow in hollows {
            soil.hollow_out(*hollow);
        }
        soil
    }

    fn hollow_out(&mut self, (low, high): Hollow) {
        let (from, to) = self.range(low, high);
        for z in from[2]..=to[2] {
            for y in from[1]..=to[1] {
                for x in from[0]..=to[0] {
                    let p = self.point([x, y, z]);
                    let outside = (low - p).max(p - high).max_element();
                    let i = self.index([x, y, z]);
                    self.density[i] = self.density[i].min(outside / CELL).max(-1.0);
                }
            }
        }
    }

    /// Grid cells that a box can touch.
    fn range(&self, low: Vector, high: Vector) -> ([usize; 3], [usize; 3]) {
        let at = |v: f32, axis: usize| (v.max(0.0) as usize).min(self.size[axis] - 1);
        let from = (low - self.origin) / CELL;
        let to = (high - self.origin) / CELL;
        (
            [0, 1, 2].map(|i| at(from[i].floor(), i)),
            [0, 1, 2].map(|i| at(to[i].ceil(), i)),
        )
    }

    fn index(&self, [x, y, z]: [usize; 3]) -> usize {
        (z * self.size[1] + y) * self.size[0] + x
    }

    pub(crate) fn point(&self, [x, y, z]: [usize; 3]) -> Vector {
        self.origin + Vector::new(x as f32, y as f32, z as f32) * CELL
    }

    pub(crate) fn density_at(&self, cell: [usize; 3]) -> f32 {
        self.density[self.index(cell)]
    }

    /// Densities of some grid points side by side, along x.
    pub(crate) fn row(&self, from: [usize; 3], length: usize) -> &[f32] {
        &self.density[self.index(from)..][..length]
    }

    pub(crate) fn wet_at(&self, cell: [usize; 3]) -> bool {
        self.wet[self.index(cell)]
    }

    pub(crate) fn size(&self) -> [usize; 3] {
        self.size
    }

    pub(crate) fn chunks(&self) -> [usize; 3] {
        self.chunks
    }

    /// Position of the first grid point.
    #[must_use]
    pub fn origin(&self) -> Vector {
        self.origin
    }

    /// Lowest and highest corner of all soil, up to the lawn.
    pub(crate) fn extent(&self) -> (Vector, Vector) {
        let far = self.point(self.size.map(|n| n - 1));
        (self.origin, Vector::new(far.x, 0.0, far.z))
    }

    /// The part of the plot where people walk and digging works: lowest and highest corner.
    #[must_use]
    pub fn bounds(&self) -> (Vector, Vector) {
        let far = self.point(self.size.map(|n| n - 1));
        let margin = Vector::splat(MARGIN);
        (
            self.origin + margin,
            Vector::new(far.x - MARGIN, f32::INFINITY, far.z - MARGIN),
        )
    }

    pub(crate) fn solid_cells(&self) -> Vec<IVector> {
        let solid = self.density.iter().filter(|density| **density > 0.0);
        let mut cells = Vec::with_capacity(solid.count());
        let mut i = 0;
        for z in 0..self.size[2] as i32 {
            for y in 0..self.size[1] as i32 {
                for x in 0..self.size[0] as i32 {
                    if self.density[i] > 0.0 {
                        cells.push(IVector::new(x, y, z));
                    }
                    i += 1;
                }
            }
        }
        cells
    }

    /// Blended density: positive in soil, negative in air, about 1 for each cell of depth.
    #[must_use]
    pub fn sample(&self, p: Vector) -> f32 {
        let g = (p - self.origin) / CELL;
        if g.y < 0.0 {
            return 1.0;
        }
        if g.y >= (self.size[1] - 1) as f32 {
            return -1.0;
        }
        let gx = g.x.clamp(0.0, self.size[0] as f32 - 1.001);
        let gz = g.z.clamp(0.0, self.size[2] as f32 - 1.001);
        let i = self.index([gx as usize, g.y as usize, gz as usize]);
        let (fx, fy, fz) = (gx.fract(), g.y.fract(), gz.fract());
        let blend = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let row = |i: usize| blend(self.density[i], self.density[i + 1], fx);
        let (up, back) = (self.size[0], self.size[0] * self.size[1]);
        blend(
            blend(row(i), row(i + up), fy),
            blend(row(i + back), row(i + back + up), fy),
            fz,
        )
    }

    /// Direction out of the soil.
    #[must_use]
    pub fn normal(&self, p: Vector) -> Vector {
        let e = CELL * 0.6;
        let slope = |axis: Vector| self.sample(p - axis * e) - self.sample(p + axis * e);
        Vector::new(slope(Vector::X), slope(Vector::Y), slope(Vector::Z)).normalize_or(Vector::Y)
    }

    /// Takes the soil out of a ball. Calls `opened` for each cell that turned to air.
    pub(crate) fn dig(&mut self, at: Vector, radius: f32, mut opened: impl FnMut(IVector)) {
        // Lowers the density enough to empty a full cell, except near the edge of the ball.
        const EVERYTHING: f32 = 3.0;
        let (low, high) = self.bounds();
        let (from, to) = self.range(at - Vector::splat(radius), at + Vector::splat(radius));
        for z in from[2]..=to[2] {
            for y in from[1]..=to[1] {
                for x in from[0]..=to[0] {
                    let p = self.point([x, y, z]);
                    let reach = ((radius - (p - at).length()) / CELL).clamp(0.0, 1.0);
                    let i = self.index([x, y, z]);
                    let old = self.density[i];
                    let inside = p.x >= low.x
                        && p.x <= high.x
                        && p.z >= low.z
                        && p.z <= high.z
                        && p.y >= low.y;
                    if reach <= 0.0 || old <= -1.0 || !inside {
                        continue;
                    }
                    let new = (old - EVERYTHING * reach).max(-1.0);
                    self.density[i] = new;
                    if old > 0.0 && new <= 0.0 {
                        opened(IVector::new(x as i32, y as i32, z as i32));
                    }
                    self.mark([x, y, z]);
                }
            }
        }
    }

    /// Turns the soil in a ball into mud. Returns whether anything changed.
    pub(crate) fn soak(&mut self, at: Vector, radius: f32) -> bool {
        let (from, to) = self.range(at - Vector::splat(radius), at + Vector::splat(radius));
        let mut changed = false;
        for z in from[2]..=to[2] {
            for y in from[1]..=to[1] {
                for x in from[0]..=to[0] {
                    let i = self.index([x, y, z]);
                    if !self.wet[i] && self.point([x, y, z]).distance(at) <= radius {
                        self.wet[i] = true;
                        self.mark([x, y, z]);
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// Index of the grid point closest to `p`.
    fn nearest(&self, p: Vector) -> usize {
        let g = (p - self.origin) / CELL;
        self.index([0, 1, 2].map(|i| (g[i].round().max(0.0) as usize).min(self.size[i] - 1)))
    }

    /// Whether the ground at a point is mud.
    #[must_use]
    pub fn wet_near(&self, p: Vector) -> bool {
        self.wet[self.nearest(p)]
    }

    /// Height of the lawn, or of the bottom of the hole there, below a point in the air.
    #[must_use]
    pub fn floor_below(&self, p: Vector) -> f32 {
        const STEP: f32 = CELL * 0.4;
        let mut above = p;
        let mut density = self.sample(above);
        while above.y > self.origin.y {
            let below = above - Vector::Y * STEP;
            let next = self.sample(below);
            if next > 0.0 {
                let way = (density / (density - next)).clamp(0.0, 1.0);
                return above.y - STEP * way;
            }
            (above, density) = (below, next);
        }
        self.origin.y
    }

    /// Share of a load that the soil at a point can carry, from 0 to 1.
    pub(crate) fn hold(&self, p: Vector) -> f32 {
        if self.sample(p) < 0.0 {
            return 0.0;
        }
        if self.wet_near(p) { MUD_HOLDS } else { 1.0 }
    }

    /// Notes that the chunks around a cell must be drawn again.
    fn mark(&mut self, cell: [usize; 3]) {
        // Smooth shading looks two cells back and one ahead, so edits reach the neighbours.
        let from = cell.map(|c| c.saturating_sub(2) / CHUNK);
        let to = [0, 1, 2].map(|i| ((cell[i] + 1) / CHUNK).min(self.chunks[i] - 1));
        for z in from[2]..=to[2] {
            for y in from[1]..=to[1] {
                for x in from[0]..=to[0] {
                    self.changed[(z * self.chunks[1] + y) * self.chunks[0] + x] = true;
                }
            }
        }
    }

    /// Chunks that changed since they were last taken, at most `limit` of them.
    pub fn take_changed(&mut self, limit: usize) -> Vec<usize> {
        let mut taken = Vec::new();
        for (i, changed) in self.changed.iter_mut().enumerate() {
            if *changed && taken.len() < limit {
                *changed = false;
                taken.push(i);
            }
        }
        taken
    }

    /// Distance to the first soil on a straight line, up to `reach`.
    pub(crate) fn first_ground(&self, from: Vector, direction: Vector, reach: f32) -> Option<f32> {
        const STEP: f32 = CELL * 0.5;
        let mut before = self.sample(from);
        if before > 0.0 {
            return Some(0.0);
        }
        let steps = (reach / STEP) as usize;
        (1..=steps).find_map(|i| {
            let next = self.sample(from + direction * (i as f32 * STEP));
            let found = (next > 0.0).then(|| (i as f32 - next / (next - before)) * STEP);
            before = next;
            found
        })
    }

    /// Whether the straight line between two points is free of soil.
    #[must_use]
    pub fn clear_between(&self, a: Vector, b: Vector) -> bool {
        let steps = ((b - a).length() / (CELL * 0.5)).ceil().max(1.0) as usize;
        (0..=steps).all(|i| self.sample(a + (b - a) * (i as f32 / steps as f32)) <= 0.0)
    }
}

#[cfg(test)]
mod tests {
    use feud_levels::campaign;

    use super::*;

    fn soil() -> Soil {
        let c = campaign().expect("levels load");
        Soil::new(&Plot::new([&c.houses[0]; 2], &c.rules), &[])
    }

    #[test]
    fn lawn_is_flat_at_zero() {
        let soil = soil();
        for (x, z) in [(0.0, 0.0), (3.3, -7.1), (-9.9, 4.2)] {
            assert!(soil.sample(Vector::new(x, 0.0, z)).abs() < 1e-4);
            assert!(soil.sample(Vector::new(x, -0.3, z)) > 0.0);
            assert!(soil.sample(Vector::new(x, 0.3, z)) < 0.0);
            assert!(soil.floor_below(Vector::new(x, 1.0, z)).abs() < 1e-3);
        }
    }

    #[test]
    fn digging_opens_a_hole_and_marks_it_for_drawing() {
        let mut soil = soil();
        soil.take_changed(usize::MAX);
        let at = Vector::new(1.0, -0.5, 1.0);
        let mut opened = 0;
        soil.dig(at, 1.0, |_| opened += 1);
        assert!(soil.sample(at) < 0.0 && opened > 100, "{opened}");
        assert!(soil.floor_below(Vector::new(1.0, 1.0, 1.0)) < -1.0);
        assert!(!soil.take_changed(usize::MAX).is_empty());
        assert!(soil.take_changed(usize::MAX).is_empty());
    }

    #[test]
    fn edge_of_the_plot_and_bedrock_stay_solid() {
        let mut soil = soil();
        let edge = soil.origin().x + 0.2;
        for at in [Vector::new(edge, -2.0, 0.0), Vector::new(0.0, -6.2, 0.0)] {
            soil.dig(at, 1.0, |_| {});
            assert!(soil.sample(at) > 0.0, "{at}");
        }
    }

    #[test]
    fn sight_is_blocked_by_soil_until_a_tunnel_is_dug() {
        let mut soil = soil();
        let (a, b) = (Vector::new(-2.0, -2.0, 0.0), Vector::new(2.0, -2.0, 0.0));
        assert!(!soil.clear_between(a, b));
        for i in 0..=8 {
            soil.dig(a + (b - a) * (i as f32 / 8.0), 1.0, |_| {});
        }
        assert!(soil.clear_between(a, b));
    }

    #[test]
    fn mud_holds_less() {
        let mut soil = soil();
        let at = Vector::new(0.0, -1.0, 3.0);
        assert_eq!(soil.hold(at), 1.0);
        assert!(soil.soak(at, 1.0) && !soil.soak(at, 1.0));
        assert_eq!(soil.hold(at), MUD_HOLDS);
        assert_eq!(soil.hold(at - Vector::Y * 2.0), 1.0);
    }
}
