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

/// Makes the sheet row by row, so that no frame waits for all of it. Two bytes for each texel: how
/// thick the clouds are, and the distance to the border between two cells. Both tile.
pub struct Sheet {
    cells: Vec<Cell>,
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
    fn new(at: usize) -> Self {
        let points = std::array::from_fn(|k| {
            // One turn more keeps the numbers positive.
            let wrap = |c: usize| (c + CELLS - 1) % CELLS;
            let (right, up) = (k % 3, k / 3);
            let (x, y) = (wrap(at % CELLS + right), wrap(at / CELLS + up));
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
            cells: (0..CELLS * CELLS).map(Cell::new).collect(),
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
                let near = (self.edge(u, v) / CELL_EDGE).min(1.0);
                let thick: f32 = self.heaps.iter().map(|(share, n)| share * n.at(u, v)).sum();
                out.extend([thick, near].map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8));
            }
        }
        out
    }

    /// Distance to the border between the two nearest points, in cells.
    fn edge(&self, u: f32, v: f32) -> f32 {
        let (x, y) = (u * CELLS as f32, v * CELLS as f32);
        let cell = &self.cells[y as usize * CELLS + x as usize];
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
    #[inline]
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

#[cfg(test)]
mod tests {
    #[test]
    fn the_sheet_tiles_and_has_clouds_and_cracks() {
        let sheet = super::Sheet::default();
        let n = super::SHEET;
        let (first, last) = (sheet.rows(0..1), sheet.rows(n - 1..n));
        let jump = |c: usize| {
            let pairs = first.iter().zip(&last).skip(c).step_by(2);
            pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap()
        };
        assert!(jump(0) < 25 && jump(1) < 25, "{} {}", jump(0), jump(1));
        let all: Vec<u8> = (0..n)
            .step_by(8)
            .flat_map(|y| sheet.rows(y..y + 1))
            .collect();
        let share = |c: usize, wanted: fn(u8) -> bool| {
            let hits = all.iter().skip(c).step_by(2).filter(|v| wanted(**v));
            hits.count() as f32 * 2.0 / all.len() as f32
        };
        let (clouds, cracks) = (share(0, |v| v > 143), share(1, |v| v < 10));
        assert!((0.08..0.45).contains(&clouds), "{clouds}");
        assert!((0.01..0.12).contains(&cracks), "{cracks}");
    }

    #[test]
    fn uses_the_whole_range() {
        let t = super::pattern();
        assert_eq!(t.len(), super::SIZE * super::SIZE * 4);
        for c in 0..4 {
            let ch: Vec<u8> = t.iter().skip(c).step_by(4).copied().collect();
            assert!(
                ch.iter().max().unwrap() - ch.iter().min().unwrap() > 120,
                "channel {c}"
            );
        }
    }
}
