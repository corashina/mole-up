//! What clouds are made of: a block of round billows and soft heaps that repeats on all sides.

/// Voxels along each side.
pub const SIZE: usize = 64;
/// Layers in one part of the work. The largest cells are as high.
const PART: usize = 16;
/// Billows along each side: large, middle and small, with their shares. All add up to 1.
const BILLOWS: [(usize, f32); 3] = [(4, 0.627), (8, 0.263), (16, 0.110)];
/// The same for heaps.
const HEAPS: [(usize, f32); 4] = [(4, 0.533), (8, 0.267), (16, 0.133), (32, 0.067)];

fn hash([x, y, z]: [usize; 3], seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x1656_67b1)
        ^ (y as u32).wrapping_mul(0x27d4_eb2f)
        ^ (z as u32).wrapping_mul(0x9e37_79b1)
        ^ seed.wrapping_mul(0x4bf1_9f77);
    h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae3d);
    ((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.0
}

/// Makes the block in parts, because all of it at once takes too long for one frame.
#[derive(Debug, Default)]
pub struct Billows {
    made: usize,
}

impl Billows {
    /// The next layers and the number of the first one: two bytes for each voxel, billows and
    /// heaps. None once all are made.
    pub fn more(&mut self) -> Option<(usize, Vec<u8>)> {
        let first = self.made;
        if first >= SIZE {
            return None;
        }
        self.made += PART;
        let mut sums = vec![[0.0f32; 2]; SIZE * SIZE * PART];
        for (cells, share) in BILLOWS {
            billow(&mut sums, first, cells, share);
        }
        for (cells, share) in HEAPS {
            heap(&mut sums, first, cells, share);
        }
        let bytes = sums.iter().flatten().map(|v| (v * 255.0) as u8);
        Some((first, bytes.collect()))
    }
}

/// Adds how near the middle of a billow each voxel is.
fn billow(sums: &mut [[f32; 2]], first: usize, cells: usize, share: f32) {
    let wide = SIZE / cells;
    let point = |cell: [usize; 3], axis: u32| 0.1 + 0.8 * hash(cell, axis + cells as u32);
    for cz in first / wide..(first + PART) / wide {
        for cy in 0..cells {
            for cx in 0..cells {
                // The middles in the 27 cells around, from the corner of this one.
                let near: [[f32; 3]; 27] = std::array::from_fn(|i| {
                    let step = [i % 3, i / 3 % 3, i / 9];
                    let cell = [cx, cy, cz];
                    let other = std::array::from_fn(|k| (cell[k] + step[k] + cells - 1) % cells);
                    std::array::from_fn(|k| step[k] as f32 - 1.0 + point(other, k as u32))
                });
                for z in 0..wide {
                    for y in 0..wide {
                        let row = ((cz * wide + z - first) * SIZE + cy * wide + y) * SIZE;
                        for x in 0..wide {
                            let at = [x, y, z].map(|v| (v as f32 + 0.5) / wide as f32);
                            let far = near.iter().map(|p| {
                                let d = [p[0] - at[0], p[1] - at[1], p[2] - at[2]];
                                d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
                            });
                            let least = far.fold(1.0, f32::min);
                            sums[row + cx * wide + x][0] += share * (1.0 - least.sqrt());
                        }
                    }
                }
            }
        }
    }
}

/// Adds soft bumps.
fn heap(sums: &mut [[f32; 2]], first: usize, cells: usize, share: f32) {
    let wide = SIZE / cells;
    let ease = |v: usize| {
        let t = (v % wide) as f32 / wide as f32;
        t * t * (3.0 - 2.0 * t)
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    for (z, layer) in sums.chunks_mut(SIZE * SIZE).enumerate() {
        let z = z + first;
        for (y, row) in layer.chunks_mut(SIZE).enumerate() {
            // The bumps along this row, mixed across it.
            let bump = |x: usize| {
                let at = |j: usize, k: usize| {
                    let cell = [x % cells, (y / wide + j) % cells, (z / wide + k) % cells];
                    hash(cell, 77 + cells as u32)
                };
                let [low, high] = [0, 1].map(|k| mix(at(0, k), at(1, k), ease(y)));
                mix(low, high, ease(z))
            };
            let bumps: Vec<f32> = (0..=cells).map(bump).collect();
            for (x, sum) in row.iter_mut().enumerate() {
                let i = x / wide;
                sum[1] += share * mix(bumps[i], bumps[i + 1], ease(x));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_has_no_edges_and_uses_its_range() {
        let mut billows = Billows::default();
        let mut all = Vec::new();
        while let Some((first, part)) = billows.more() {
            assert_eq!(first * SIZE * SIZE * 2, all.len());
            all.extend(part);
        }
        assert_eq!(all.len(), SIZE * SIZE * SIZE * 2);
        for kind in 0..2 {
            let at = |x: usize, y: usize, z: usize| {
                i32::from(all[((z * SIZE + y) * SIZE + x) * 2 + kind])
            };
            let every = |f: &dyn Fn(usize, usize) -> i32| {
                (0..SIZE * SIZE).map(|i| f(i % SIZE, i / SIZE)).max()
            };
            let last = SIZE - 1;
            let steps = [
                every(&|a, b| (at(0, a, b) - at(last, a, b)).abs()),
                every(&|a, b| (at(a, 0, b) - at(a, last, b)).abs()),
                every(&|a, b| (at(a, b, 0) - at(a, b, last)).abs()),
            ];
            assert!(steps.iter().all(|s| *s < Some(40)), "{kind}: {steps:?}");
            let (low, high) = all
                .iter()
                .skip(kind)
                .step_by(2)
                .fold((255, 0), |(l, h), v| (*v.min(&l), *v.max(&h)));
            assert!(low < 90 && high > 190, "{kind}: {low} to {high}");
        }
    }
}
