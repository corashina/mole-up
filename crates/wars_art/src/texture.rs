//! Tiling patterns, made at start-up: a small one for broad stains, wisps and dust, and a large one
//! for clouds and cracks. Close-up detail is in [`crate::detail`].

/// Width and height in texels.
pub const SIZE: usize = 128;

/// RGBA8 pattern that tiles in both directions. Red: soft blotches. Green:
/// fine speckle. Blue: streaks running along V, for wood. Alpha: pebbles.
/// Upload with mipmaps, trilinear filtering and repeat wrapping, as linear data.
pub fn pattern() -> Vec<u8> {
    let blotches = [Noise::new(4, 4, 1), Noise::new(9, 9, 2)];
    let specks = [Noise::new(24, 24, 3), Noise::new(64, 64, 4)];
    let waves = Noise::new(2, 3, 5);
    let streaks = [Noise::new(16, 2, 6), Noise::new(48, 3, 7)];
    let stones = Pebbles::new(9);
    let mut out = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (u, v) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);
            let blotch = 0.6 * blotches[0].at(u, v) + 0.4 * blotches[1].at(u, v);
            let speck = 0.35 * specks[0].at(u, v) + 0.65 * specks[1].at(u, v);
            let wave = (u + 0.02 * (waves.at(u, v) - 0.5)).rem_euclid(1.0);
            let streak = 0.55 * streaks[0].at(wave, v) + 0.45 * streaks[1].at(u, v);
            let texel = [blotch, speck, streak, stones.at(u, v)];
            out.extend(texel.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
    out
}

/// Width and height of the sheet in texels.
pub const SHEET: usize = 512;
/// The sheet has this many cells across. Cracks run between them.
pub const CELLS: usize = 5;
/// The distance to the next crack that 255 stands for, in cells.
pub const CELL_EDGE: f32 = 0.25;

/// Small cracks branch off the large ones between this many cells.
const SMALL_CELLS: usize = 16;

/// Makes the sheet row by row, so that no frame waits for all of it. Two bytes for each texel: how
/// thick the clouds are, and the distance to the nearest crack. Both tile.
pub struct Sheet {
    cells: Vec<Cell>,
    small: Vec<Cell>,
    /// Bends the cracks, in large and in small, across and up.
    bends: [Noise; 4],
    /// Where the small cracks open first.
    weak: Noise,
    /// Large heaps with ragged edges, each with its share. The mean of the sum is about a half.
    heaps: [(f32, Noise); 5],
}

/// What a cell of the sheet and the eight around it hold, row by row.
struct Cell {
    /// A point in each, from the corner of the middle cell.
    points: [(f32, f32); 9],
    /// 0.5 over the distance between each two of them, and nothing for a point and itself.
    halves: [[f32; 9]; 9],
}

impl Cell {
    /// All of a sheet with `n` cells across and up.
    fn all(n: usize) -> Vec<Self> {
        (0..n * n).map(|at| Self::new(at, n)).collect()
    }

    fn new(at: usize, n: usize) -> Self {
        let points = std::array::from_fn(|k| {
            // One turn more keeps the numbers positive.
            let wrap = |c: usize| (c + n - 1) % n;
            let (right, up) = (k % 3, k / 3);
            let (x, y) = (wrap(at % n + right), wrap(at / n + up));
            let own = |seed| 0.15 + 0.7 * hash(x as u32, y as u32, seed);
            (right as f32 - 1.0 + own(31), up as f32 - 1.0 + own(32))
        });
        let half = |a: usize, b: usize| {
            let gap = (points[a].0 - points[b].0, points[a].1 - points[b].1);
            0.5 / (gap.0 * gap.0 + gap.1 * gap.1).sqrt()
        };
        Self {
            points,
            halves: std::array::from_fn(|a| {
                std::array::from_fn(|b| if a == b { 0.0 } else { half(a, b) })
            }),
        }
    }
}

impl Default for Sheet {
    fn default() -> Self {
        let heaps = [
            (5, 0.42, 21),
            (11, 0.27, 22),
            (23, 0.16, 23),
            (47, 0.09, 24),
            (95, 0.06, 25),
        ];
        Self {
            cells: Cell::all(CELLS),
            small: Cell::all(SMALL_CELLS),
            bends: [(13, 41), (13, 42), (52, 43), (52, 44)].map(|(n, seed)| Noise::new(n, n, seed)),
            weak: Noise::new(7, 7, 45),
            heaps: heaps.map(|(n, share, seed)| (share, Noise::new(n, n, seed))),
        }
    }
}

impl Sheet {
    pub fn rows(&self, rows: std::ops::Range<usize>) -> Vec<u8> {
        let mut out = Vec::with_capacity(rows.len() * SHEET * 2);
        for y in rows {
            for x in 0..SHEET {
                let (u, v) = (x as f32 / SHEET as f32, y as f32 / SHEET as f32);
                let near = (self.crack(u, v) / CELL_EDGE).min(1.0);
                let thick: f32 = self.heaps.iter().map(|(share, n)| share * n.at(u, v)).sum();
                out.extend([thick, near].map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8));
            }
        }
        out
    }

    /// Distance to the nearest crack, in cells of the large ones.
    fn crack(&self, u: f32, v: f32) -> f32 {
        let bend = |large: &Noise, small: &Noise| {
            0.060 * (large.at(u, v) - 0.5) + 0.018 * (small.at(u, v) - 0.5)
        };
        let [a, b, c, d] = &self.bends;
        let (x, y) = (
            (u + bend(a, c)).rem_euclid(1.0),
            (v + bend(b, d)).rem_euclid(1.0),
        );
        // A crack is drawn as wide as the damage says, so what lies farther away opens later.
        let late = 0.006 + 0.05 * self.weak.at(u, v);
        let small = edge(&self.small, SMALL_CELLS, x, y) * (CELLS as f32 / SMALL_CELLS as f32);
        edge(&self.cells, CELLS, x, y).min(small + late)
    }
}

/// Distance to the border between the two nearest points, in cells. There are `n` across and up.
fn edge(cells: &[Cell], n: usize, u: f32, v: f32) -> f32 {
    let (x, y) = (u * n as f32, v * n as f32);
    let cell = &cells[(y as usize).min(n - 1) * n + (x as usize).min(n - 1)];
    let (x, y) = (x.fract(), y.fract());
    let far = cell
        .points
        .map(|(px, py)| (px - x) * (px - x) + (py - y) * (py - y));
    let mut best = 0;
    for k in 1..9 {
        if far[k] < far[best] {
            best = k;
        }
    }
    // The border is halfway between two points, and squares of distances grow evenly across it.
    let mut edge = 9.0f32;
    for k in 0..9 {
        if k != best {
            edge = edge.min((far[k] - far[best]) * cell.halves[best][k]);
        }
    }
    edge
}

pub(crate) fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut h =
        x.wrapping_mul(0x8DA6_B343) ^ y.wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h = (h ^ (h >> 13)).wrapping_mul(0x5BD1_E995);
    h = (h ^ (h >> 15)).wrapping_mul(0x27D4_EB2D);
    ((h ^ (h >> 14)) & 0xFFFF) as f32 / 65535.0
}

/// Soft bumps that tile. Their heights are worked out once, because each texel needs four of them
/// and most need the same ones as the texel before.
pub(crate) struct Noise {
    size: [f32; 2],
    /// Two more than there are across and up, so that nothing has to wrap around.
    bumps: Vec<f32>,
    across: usize,
}

impl Noise {
    /// `nx` bumps across and `ny` up.
    pub(crate) fn new(nx: u32, ny: u32, seed: u32) -> Self {
        let row = |y| (0..nx + 2).map(move |x| hash(x % nx, y % ny, seed));
        Self {
            size: [nx as f32, ny as f32],
            bumps: (0..ny + 2).flat_map(row).collect(),
            across: nx as usize + 2,
        }
    }

    /// The height from 0 to 1. `u` and `v` go from 0 to 1 too.
    pub(crate) fn at(&self, u: f32, v: f32) -> f32 {
        let (x, y) = (u * self.size[0], v * self.size[1]);
        let (xi, yi) = (x as i32, y as i32);
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let (fx, fy) = (ease(x - xi as f32), ease(y - yi as f32));
        let first = yi as usize * self.across + xi as usize;
        let row = |i: usize| {
            let [a, b] = self.bumps[i..i + 2] else {
                return 0.0;
            };
            a + (b - a) * fx
        };
        let (a, b) = (row(first), row(first + self.across));
        a + (b - a) * fy
    }
}

/// Rounded stones of mixed size, bright in the middle.
pub(crate) struct Pebbles {
    across: usize,
    /// The middle of each stone inside its cell, and its size.
    stones: Vec<[f32; 3]>,
}

impl Pebbles {
    /// `n` cells across and up, with a stone in each.
    pub(crate) fn new(n: u32) -> Self {
        let stone = |i: u32| {
            let own = |seed| hash(i % n, i / n, seed);
            [
                0.2 + 0.6 * own(8),
                0.2 + 0.6 * own(9),
                0.12 + 0.34 * own(10).powi(2),
            ]
        };
        Self {
            across: n as usize,
            stones: (0..n * n).map(stone).collect(),
        }
    }

    /// `u` and `v` go from 0 to 1.
    pub(crate) fn at(&self, u: f32, v: f32) -> f32 {
        let n = self.across;
        let (x, y) = (u * n as f32, v * n as f32);
        let mut best = 0.0f32;
        for dy in 0..3 {
            for dx in 0..3 {
                let (cx, cy) = (x.floor() + dx as f32 - 1.0, y.floor() + dy as f32 - 1.0);
                // One more turn keeps the numbers positive.
                let wrap = |c: usize| (c + n - 1) % n;
                let [px, py, r] = self.stones[wrap(y as usize + dy) * n + wrap(x as usize + dx)];
                let d = ((x - cx - px).powi(2) + (y - cy - py).powi(2)).sqrt() / r;
                best = best.max(((1.0 - d) * 4.0).clamp(0.0, 1.0));
            }
        }
        best
    }
}

/// Small round marks, at most one in each cell and never across its border. That makes them ten
/// times as cheap as [`Pebbles`], and they do not show the grid as the bumps of [`Noise`] do.
pub(crate) struct Dots {
    size: [f32; 2],
    across: usize,
    /// The middle of each mark inside its cell, and its size. Most cells stay empty.
    marks: Vec<[f32; 3]>,
}

impl Dots {
    /// `nx` cells across and `ny` up, of which `share` have a mark.
    pub(crate) fn new(nx: u32, ny: u32, share: f32, seed: u32) -> Self {
        let mark = |i: u32| {
            let own = |k| hash(i % nx, i / nx, seed + k);
            let size = if own(900) < share {
                0.12 + 0.26 * own(903) * own(903)
            } else {
                1e-3
            };
            let place = |k| size + (1.0 - 2.0 * size) * own(k);
            [place(901), place(902), size]
        };
        Self {
            size: [nx as f32, ny as f32],
            across: nx as usize,
            marks: (0..nx * ny).map(mark).collect(),
        }
    }

    /// 1 inside a mark and 0 outside. `rough`, about -0.5 to 0.5, bends the outline.
    pub(crate) fn at(&self, u: f32, v: f32, rough: f32) -> f32 {
        let (x, y) = (u * self.size[0], v * self.size[1]);
        let [mx, my, size] = self.marks[y as usize * self.across + x as usize];
        let (dx, dy) = (x.fract() - mx, y.fract() - my);
        let d = (dx * dx + dy * dy) / (size * size);
        ((1.0 - d + 0.8 * rough) * 1.6).clamp(0.0, 1.0)
    }
}
