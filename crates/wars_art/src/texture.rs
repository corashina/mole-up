//! Tiling patterns, made at start-up: a small one for broad stains, wisps and dust, and a large one
//! for clouds and cracks. Close-up detail is in [`crate::detail`].

/// Width and height in texels.
pub const SIZE: usize = 128;

/// RGBA8 pattern that tiles in both directions. Red: soft blotches. Green:
/// fine speckle. Blue: streaks running along V, for wood. Alpha: pebbles.
/// Upload with mipmaps, trilinear filtering and repeat wrapping, as linear data.
pub fn pattern() -> Vec<u8> {
    let mut out = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (u, v) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);
            let blotch = 0.6 * noise(u, v, 4, 4, 1) + 0.4 * noise(u, v, 9, 9, 2);
            let speck = 0.35 * noise(u, v, 24, 24, 3) + 0.65 * noise(u, v, 64, 64, 4);
            let wave = u + 0.02 * (noise(u, v, 2, 3, 5) - 0.5);
            let streak =
                0.55 * noise(wave.rem_euclid(1.0), v, 16, 2, 6) + 0.45 * noise(u, v, 48, 3, 7);
            let texel = [blotch, speck, streak, pebbles(u, v, 9)];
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
    points: Vec<(f32, f32)>,
}

impl Default for Sheet {
    fn default() -> Self {
        let points = (0..CELLS * CELLS)
            .map(|i| {
                let (x, y) = ((i % CELLS) as u32, (i / CELLS) as u32);
                (0.15 + 0.7 * hash(x, y, 31), 0.15 + 0.7 * hash(x, y, 32))
            })
            .collect();
        Self { points }
    }
}

impl Sheet {
    pub fn rows(&self, rows: std::ops::Range<usize>) -> Vec<u8> {
        let mut out = Vec::with_capacity(rows.len() * SHEET * 2);
        for y in rows {
            for x in 0..SHEET {
                let (u, v) = (x as f32 / SHEET as f32, y as f32 / SHEET as f32);
                let near = (self.edge(u, v) / CELL_EDGE).min(1.0);
                out.extend([thick(u, v), near].map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8));
            }
        }
        out
    }

    /// Distance to the border between the two nearest points, in cells.
    fn edge(&self, u: f32, v: f32) -> f32 {
        let (x, y) = (u * CELLS as f32, v * CELLS as f32);
        let around: [(f32, f32); 9] = std::array::from_fn(|k| {
            let (cx, cy) = (x.floor() + (k % 3) as f32, y.floor() + (k / 3) as f32);
            // One cell more keeps the numbers positive.
            let wrap = |c: f32| (c as usize + CELLS - 1) % CELLS;
            let (px, py) = self.points[wrap(cy) * CELLS + wrap(cx)];
            (cx - 1.0 + px - x, cy - 1.0 + py - y)
        });
        let far = |p: &(f32, f32)| p.0 * p.0 + p.1 * p.1;
        let mut best = around[0];
        for p in around {
            if far(&p) < far(&best) {
                best = p;
            }
        }
        let mut edge = 9.0f32;
        for p in around {
            let gap = (p.0 - best.0, p.1 - best.1);
            let long = far(&gap).sqrt();
            if long > 1e-2 {
                let middle = ((p.0 + best.0) * 0.5, (p.1 + best.1) * 0.5);
                edge = edge.min((middle.0 * gap.0 + middle.1 * gap.1) / long);
            }
        }
        edge
    }
}

/// Large heaps with ragged edges. The mean is about a half.
fn thick(u: f32, v: f32) -> f32 {
    [
        (5, 0.42, 21),
        (11, 0.27, 22),
        (23, 0.16, 23),
        (47, 0.09, 24),
        (95, 0.06, 25),
    ]
    .into_iter()
    .map(|(n, share, seed)| share * noise(u, v, n, n, seed))
    .sum()
}

pub(crate) fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut h =
        x.wrapping_mul(0x8DA6_B343) ^ y.wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h = (h ^ (h >> 13)).wrapping_mul(0x5BD1_E995);
    h = (h ^ (h >> 15)).wrapping_mul(0x27D4_EB2D);
    ((h ^ (h >> 14)) & 0xFFFF) as f32 / 65535.0
}

pub(crate) fn noise(u: f32, v: f32, nx: u32, ny: u32, seed: u32) -> f32 {
    let (x, y) = (u * nx as f32, v * ny as f32);
    let (xi, yi) = (x as u32, y as u32);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (ease(x.fract()), ease(y.fract()));
    let at = |dx, dy| hash((xi + dx) % nx, (yi + dy) % ny, seed);
    let (a, b) = (
        at(0, 0) + (at(1, 0) - at(0, 0)) * fx,
        at(0, 1) + (at(1, 1) - at(0, 1)) * fx,
    );
    a + (b - a) * fy
}

/// Rounded stones of mixed size, bright in the middle.
pub(crate) fn pebbles(u: f32, v: f32, n: u32) -> f32 {
    let (x, y) = (u * n as f32, v * n as f32);
    let mut best = 0.0f32;
    for dy in 0..3 {
        for dx in 0..3 {
            let (cx, cy) = (x.floor() + dx as f32 - 1.0, y.floor() + dy as f32 - 1.0);
            let wrap = |c: f32| c.rem_euclid(n as f32) as u32;
            let (wx, wy) = (wrap(cx), wrap(cy));
            let r = 0.12 + 0.34 * hash(wx, wy, 10).powi(2);
            let px = cx + 0.2 + 0.6 * hash(wx, wy, 8);
            let py = cy + 0.2 + 0.6 * hash(wx, wy, 9);
            let d = ((x - px).powi(2) + (y - py).powi(2)).sqrt() / r;
            best = best.max(((1.0 - d) * 4.0).clamp(0.0, 1.0));
        }
    }
    best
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
