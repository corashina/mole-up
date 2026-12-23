//! Diggable soil: a density field on a 25 cm grid with a soil type in every cell.

use mole_levels::{Ground, Rules};
use rapier3d::math::{IVector, Vector};

/// Size of a soil cell in metres.
pub const CELL: f32 = 0.25;
/// Cells along each side of a block that is meshed and redrawn as a unit.
pub const CHUNK: usize = 16;
/// Soil this close to the edge of the garden or to the bedrock can't be dug.
const MARGIN: f32 = 0.9;
/// Digging in a soil that takes 1 second for each cubic metre lowers the density this much
/// each second. It is set so that a 1 m tunnel keeps the promised time per cubic metre.
const DIG_RATE: f32 = 1.35;
/// Share of a load that soil still carries once water has turned it to mud.
const MUD_HOLDS: f32 = 0.35;

/// What the mole's claws can do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Claws {
    /// Multiplies digging speed.
    pub speed: f32,
    /// The hardest soil they can dig.
    pub hardness: u32,
    /// Radius of the tunnel in metres.
    pub radius: f32,
}

/// Soil numbers the simulation needs in every cell.
#[derive(Clone, Debug)]
pub struct Kind {
    pub name: String,
    pub hardness: u32,
    pub seconds_per_m3: f32,
    pub noise: f32,
    /// Seconds before a tunnel in it fills in again. `None` means never.
    pub caves_in_after: Option<f32>,
    /// What water turns it into, as an index in [`Soil::kinds`].
    pub flooded: Option<usize>,
    /// Water makes other soils into this one, so it carries less.
    pub soaked: bool,
}

/// Result of one bite of soil.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dug {
    /// Cubic metres removed.
    pub volume: f32,
    /// Index in [`Soil::kinds`] of the soil that gave the most.
    pub kind: usize,
    /// Soil that the claws could not scratch, if any was in reach.
    pub refused: Option<usize>,
}

pub struct Soil {
    size: [usize; 3],
    origin: Vector,
    density: Vec<f32>,
    kind: Vec<u8>,
    /// Soil that slid back into a hole. It fills the hole, but carries nothing.
    loose: Vec<bool>,
    kinds: Vec<Kind>,
    /// Cells that opened in soil that caves in, since [`Soil::take_unstable`].
    unstable: Vec<Cell>,
    chunks: [usize; 3],
    changed: Vec<bool>,
}

/// Place of a cell in the grid.
pub type Cell = [usize; 3];

/// A box in the ground without soil: a footing or a cellar room.
pub type Hollow = (Vector, Vector);

impl Soil {
    /// # Panics
    /// If a layer names a soil that `rules` does not have. `mole_levels::problems` finds that.
    #[must_use]
    pub fn new(ground: &Ground, rules: &Rules, hollows: &[Hollow]) -> Self {
        let depth = ground.layers.last().map_or(6.0, |l| l.to);
        let cells = |length: f32| (length / CELL).round() as usize;
        let size = [
            cells(ground.plot[0]) + 1,
            cells(depth) + 6,
            cells(ground.plot[1]) + 1,
        ];
        // The lawn lies halfway between two samples, which keeps it perfectly flat.
        let origin = Vector::new(
            -ground.plot[0] / 2.0,
            CELL * (3.5 - size[1] as f32),
            -ground.plot[1] / 2.0,
        );
        let kinds: Vec<Kind> = rules
            .soils
            .iter()
            .map(|(name, s)| Kind {
                name: name.clone(),
                hardness: s.hardness,
                seconds_per_m3: s.seconds_per_m3,
                noise: s.noise,
                caves_in_after: s.caves_in_after,
                flooded: s.flooded.as_ref().map(|to| {
                    let known = rules.soils.keys().position(|k| k == to);
                    known.expect("known soil")
                }),
                soaked: rules
                    .soils
                    .values()
                    .any(|other| other.flooded.as_ref() == Some(name)),
            })
            .collect();
        let find = |name: &str| {
            kinds
                .iter()
                .position(|k| k.name == name)
                .expect("known soil") as u8
        };
        let deepest = find(&ground.layers.last().expect("at least one layer").soil);

        let total = size.iter().product();
        let (mut density, mut kind) = (Vec::with_capacity(total), Vec::with_capacity(total));
        for z in 0..size[2] {
            for y in 0..size[1] {
                for x in 0..size[0] {
                    let p = origin + Vector::new(x as f32, y as f32, z as f32) * CELL;
                    density.push((-p.y / CELL).clamp(-1.0, 1.0));
                    // Above the lawn the name does not matter, but the surface blends into it.
                    let below = [p.x, p.y.min(-0.01), p.z];
                    kind.push(ground.soil_at(below).map_or(deepest, find));
                }
            }
        }
        let chunks = size.map(|n| (n - 1).div_ceil(CHUNK));
        let changed = vec![true; chunks.iter().product()];
        let mut soil = Self {
            size,
            origin,
            loose: vec![false; density.len()],
            density,
            kind,
            kinds,
            unstable: Vec::new(),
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

    pub(crate) fn kind_at(&self, cell: [usize; 3]) -> u8 {
        self.kind[self.index(cell)]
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

    /// Every soil in the game. Other parts name a soil by its index here.
    #[must_use]
    pub fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    /// Lowest and highest corner of all soil, up to the lawn.
    pub(crate) fn extent(&self) -> (Vector, Vector) {
        let far = self.point(self.size.map(|n| n - 1));
        (self.origin, Vector::new(far.x, 0.0, far.z))
    }

    /// The part of the garden the mole may enter: lowest and highest corner.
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

    /// Scrapes soil away for `seconds`. Calls `opened` for each cell that turned to air.
    pub fn dig(
        &mut self,
        at: Vector,
        claws: &Claws,
        seconds: f32,
        opened: impl FnMut(IVector),
    ) -> Dug {
        let kinds = &self.kinds;
        let rates: Vec<Option<f32>> = kinds
            .iter()
            .map(|k| {
                (k.hardness <= claws.hardness)
                    .then_some(DIG_RATE * claws.speed * seconds / k.seconds_per_m3)
            })
            .collect();
        self.remove(at, claws.radius, &rates, opened)
    }

    /// Blows a hole into every kind of soil. Calls `opened` for each cell that turned to air.
    pub(crate) fn blast(&mut self, at: Vector, radius: f32, opened: impl FnMut(IVector)) {
        const EVERYTHING: f32 = 3.0;
        let rates = vec![Some(EVERYTHING); self.kinds.len()];
        self.remove(at, radius, &rates, opened);
    }

    /// Turns the soil in a ball into what water makes of it. Returns whether anything changed.
    pub(crate) fn soak(&mut self, at: Vector, radius: f32) -> bool {
        let (from, to) = self.range(at - Vector::splat(radius), at + Vector::splat(radius));
        let mut changed = false;
        for z in from[2]..=to[2] {
            for y in from[1]..=to[1] {
                for x in from[0]..=to[0] {
                    let i = self.index([x, y, z]);
                    let Some(wet) = self.kinds[usize::from(self.kind[i])].flooded else {
                        continue;
                    };
                    if self.point([x, y, z]).distance(at) <= radius {
                        self.kind[i] = wet as u8;
                        self.mark([x, y, z]);
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// Cells that opened in soil that caves in, since the last call.
    pub(crate) fn take_unstable(&mut self) -> Vec<Cell> {
        std::mem::take(&mut self.unstable)
    }

    /// Where the soil from above an opened cell comes to lie: the lowest open cell below it, or
    /// the first one above if soil already slid in here. `None` if the hole is full.
    pub(crate) fn landing_place(&self, [x, mut y, z]: Cell) -> Option<Cell> {
        // A cell that is just filling up counts as full.
        let open = |y| {
            let i = self.index([x, y, z]);
            self.density[i] <= 0.0 && !self.loose[i]
        };
        if open(y) {
            while y > 0 && open(y - 1) {
                y -= 1;
            }
        } else {
            while !open(y) {
                if !self.loose[self.index([x, y, z])] {
                    return None;
                }
                y += 1;
            }
        }
        (self.point([x, y, z]).y < 0.0).then_some([x, y, z])
    }

    /// Marks an open cell as filling up with loose soil. [`Soil::fill`] then raises it.
    pub(crate) fn start_filling(&mut self, cell: Cell, kind: usize) {
        let i = self.index(cell);
        self.kind[i] = kind as u8;
        self.loose[i] = true;
    }

    /// Lets loose soil rise in a cell. Returns whether it just became solid, and whether it is
    /// full now.
    pub(crate) fn fill(&mut self, cell: Cell, amount: f32) -> (bool, bool) {
        let i = self.index(cell);
        let full = (-self.point(cell).y / CELL).clamp(0.0, 1.0);
        let old = self.density[i];
        let new = (old + amount).min(full);
        self.density[i] = new;
        self.mark(cell);
        (old <= 0.0 && new > 0.0, new >= full)
    }

    /// Index of the grid point closest to `p`.
    fn nearest(&self, p: Vector) -> usize {
        let g = (p - self.origin) / CELL;
        self.index([0, 1, 2].map(|i| (g[i].round().max(0.0) as usize).min(self.size[i] - 1)))
    }

    /// The soil at a point, as an index in [`Soil::kinds`]. In a tunnel it is what was there.
    #[must_use]
    pub fn kind_near(&self, p: Vector) -> usize {
        usize::from(self.kind[self.nearest(p)])
    }

    /// Share of a load that the soil at a point can carry, from 0 to 1.
    pub(crate) fn hold(&self, p: Vector) -> f32 {
        if self.sample(p) < 0.0 {
            return 0.0;
        }
        let i = self.nearest(p);
        if self.loose[i] {
            0.0
        } else if self.kinds[usize::from(self.kind[i])].soaked {
            MUD_HOLDS
        } else {
            1.0
        }
    }

    fn remove(
        &mut self,
        at: Vector,
        radius: f32,
        rates: &[Option<f32>],
        mut opened: impl FnMut(IVector),
    ) -> Dug {
        let (low, high) = self.bounds();
        let (from, to) = self.range(at - Vector::splat(radius), at + Vector::splat(radius));
        let mut taken = vec![0.0; self.kinds.len()];
        let mut refused = None;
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
                    let kind = usize::from(self.kind[i]);
                    let Some(rate) = rates[kind] else {
                        if old > 0.0 {
                            refused = Some(kind);
                        }
                        continue;
                    };
                    let new = (old - rate * reach).max(-1.0);
                    self.density[i] = new;
                    taken[kind] += old.max(0.0) - new.max(0.0);
                    if old > 0.0 && new <= 0.0 {
                        self.loose[i] = false;
                        opened(IVector::new(x as i32, y as i32, z as i32));
                        if self.kinds[kind].caves_in_after.is_some() {
                            self.unstable.push([x, y, z]);
                        }
                    }
                    self.mark([x, y, z]);
                }
            }
        }
        let kind = (0..taken.len())
            .max_by(|a, b| taken[*a].total_cmp(&taken[*b]))
            .unwrap_or(0);
        Dug {
            volume: taken.iter().sum::<f32>() * CELL.powi(3),
            kind,
            refused,
        }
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

    /// Whether air leads from one underground point to another without passing the lawn.
    /// It searches the tunnels, so call it a few times a second, not in every step.
    #[must_use]
    pub fn tunnels_connect(&self, from: Vector, to: Vector) -> bool {
        let (start, goal) = (self.nearest(from), self.nearest(to));
        let open = |i: usize| {
            let y = i / self.size[0] % self.size[1];
            self.density[i] <= 0.0 && self.origin.y + y as f32 * CELL < 0.0
        };
        if !open(start) || !open(goal) {
            return false;
        }
        let steps = [1, self.size[0], self.size[0] * self.size[1]];
        let mut seen = vec![false; self.density.len()];
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            if i == goal {
                return true;
            }
            for next in steps.iter().flat_map(|s| [i.wrapping_sub(*s), i + s]) {
                if next < seen.len() && !seen[next] && open(next) {
                    seen[next] = true;
                    stack.push(next);
                }
            }
        }
        false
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
    use mole_levels::campaign;

    use super::*;

    const CLAWS: Claws = Claws {
        speed: 1.0,
        hardness: 1,
        radius: 1.0,
    };

    fn soil(house: usize) -> Soil {
        let c = campaign().expect("levels load");
        Soil::new(&c.houses[house].ground, &c.rules, &[])
    }

    fn dig_for(soil: &mut Soil, at: Vector, claws: &Claws, seconds: f32) -> Dug {
        let mut total = Dug::default();
        for _ in 0..(seconds * 60.0) as usize {
            let bite = soil.dig(at, claws, 1.0 / 60.0, |_| {});
            total.volume += bite.volume;
            total.refused = total.refused.or(bite.refused);
        }
        total
    }

    #[test]
    fn lawn_is_flat_at_zero() {
        let soil = soil(0);
        for (x, z) in [(0.0, 0.0), (3.3, -7.1), (-9.9, 4.2)] {
            assert!(soil.sample(Vector::new(x, 0.0, z)).abs() < 1e-4);
            assert!(soil.sample(Vector::new(x, -0.3, z)) > 0.0);
            assert!(soil.sample(Vector::new(x, 0.3, z)) < 0.0);
        }
    }

    #[test]
    fn claws_open_a_hole_and_mark_it_for_drawing() {
        let mut soil = soil(0);
        soil.take_changed(usize::MAX);
        let at = Vector::new(1.0, -2.0, 1.0);
        assert!(soil.sample(at) > 0.0);
        let dug = dig_for(&mut soil, at, &CLAWS, 1.0);
        assert!(soil.sample(at) < 0.0);
        assert!(
            (2.0..4.5).contains(&dug.volume),
            "a 1 m ball is about 4 cubic metres: {}",
            dug.volume
        );
        assert!(!soil.take_changed(usize::MAX).is_empty());
        assert!(soil.take_changed(usize::MAX).is_empty());
    }

    #[test]
    fn harder_soil_needs_better_claws() {
        let mut soil = soil(9);
        let rock = Vector::new(0.0, -5.0, 15.0);
        let weak = dig_for(&mut soil, rock, &CLAWS, 1.0);
        assert_eq!(weak.volume, 0.0);
        assert_eq!(
            weak.refused
                .map(|k| soil.kinds()[k].name.clone())
                .as_deref(),
            Some("rock")
        );
        let strong = Claws {
            hardness: 3,
            ..CLAWS
        };
        assert!(dig_for(&mut soil, rock, &strong, 1.0).volume > 0.5);
    }

    #[test]
    fn edge_of_the_garden_and_bedrock_stay_solid() {
        let mut soil = soil(0);
        for at in [Vector::new(-11.8, -2.0, 0.0), Vector::new(0.0, -6.2, 0.0)] {
            dig_for(&mut soil, at, &CLAWS, 3.0);
            assert!(soil.sample(at) > 0.0, "{at}");
        }
    }

    #[test]
    fn sight_is_blocked_by_soil_until_a_tunnel_is_dug() {
        let mut soil = soil(0);
        let (a, b) = (Vector::new(-2.0, -2.0, 0.0), Vector::new(2.0, -2.0, 0.0));
        assert!(!soil.clear_between(a, b));
        for i in 0..=8 {
            dig_for(&mut soil, a + (b - a) * (i as f32 / 8.0), &CLAWS, 0.6);
        }
        assert!(soil.clear_between(a, b));
        assert!(soil.tunnels_connect(a, b));
        let apart = Vector::new(6.0, -2.0, 6.0);
        dig_for(&mut soil, apart, &CLAWS, 0.6);
        assert!(!soil.tunnels_connect(a, apart));
    }
}
