//! Soft shade on the lawn around everything that stands on it, worked out once at load. Without it
//! houses, trees and fences seem to float, because the lawn has too few corners to hold it.

use crate::mesh::Mesh;
use glam::{Vec2, Vec3};

/// Texels along x and z.
pub const SIZE: (usize, usize) = (160, 256);

/// Things that begin higher than this keep nothing off the lawn, such as the top of a tree.
const LOW: f32 = 1.1;
/// How far the shade reaches, in metres.
const REACH: f32 = 1.5;
/// Looks around each texel, then steps in each of these directions.
const TURNS: usize = 10;
const STEPS: usize = 5;
/// Empty texels around the plot, so that no look around leaves the map.
const EDGE: usize = 16;
/// The map of heights with its edge.
const WIDE: usize = SIZE.0 + 2 * EDGE;
const LONG: usize = SIZE.1 + 2 * EDGE;

/// One look at a place near a texel.
#[derive(Clone, Copy, Default)]
struct Look {
    /// Steps through the map of heights.
    to: isize,
    /// The square of the distance in metres.
    away: f32,
    /// How much it counts.
    weight: f32,
}

/// Two bytes for each texel, row by row along x: the shade of the garden and that of the houses,
/// which can fall. 255 is the darkest. `half` is half the size of the plot, and each house has its
/// middle on z and half its size.
pub fn bake(half: Vec2, garden: &Mesh, houses: &[(f32, Vec2)]) -> Vec<u8> {
    let (w, h) = SIZE;
    let cell = 2.0 * half / Vec2::new(w as f32, h as f32);
    let heights = heights(half, cell, garden);
    let around: [[Look; STEPS]; TURNS] = std::array::from_fn(|i| {
        let turn = Vec2::from_angle(i as f32 / TURNS as f32 * std::f32::consts::TAU + 0.2);
        std::array::from_fn(|k| {
            let away = REACH * ((k + 1) as f32 / STEPS as f32).powi(2);
            // From the middle of a texel, so that it is the same step from each.
            let edge = Vec2::splat(EDGE as f32);
            let to = (turn * away / cell + 0.5).floor().clamp(-edge, edge);
            Look {
                to: to.y as isize * WIDE as isize + to.x as isize,
                away: (away + 0.1).powi(2),
                weight: 1.0 - away / REACH * 0.8,
            }
        })
    });
    let near = near(&heights);
    let mut out = Vec::with_capacity(w * h * 2);
    for row in 0..h {
        for column in 0..w {
            let p = (Vec2::new(column as f32, row as f32) + 0.5) * cell - half;
            let at = (row + EDGE) * WIDE + column + EDGE;
            let mut hidden = 0.0;
            if near[row / BLOCK * BLOCKS.0 + column / BLOCK] {
                for looks in &around {
                    // The part of the sky that the highest thing in this direction hides.
                    let mut highest = 0.0f32;
                    for look in looks {
                        let top = heights[at.wrapping_add_signed(look.to)];
                        let hides = top / (top * top + look.away).sqrt() * look.weight;
                        highest = highest.max(hides);
                    }
                    hidden += highest / TURNS as f32;
                }
            }
            let house = houses
                .iter()
                .map(|(middle, size)| {
                    let away = ((p - Vec2::Y * *middle).abs() - *size)
                        .max(Vec2::ZERO)
                        .length();
                    0.8 * (-away * 1.3).exp()
                })
                .fold(0.0, f32::max);
            // The border fades out, because everything beyond the plot reads it.
            let edge = (half - p.abs()).min_element() / 0.4;
            let byte = |v: f32| ((v * edge.min(1.0)).clamp(0.0, 1.0) * 255.0) as u8;
            let border = row == 0 || column == 0 || row == h - 1 || column == w - 1;
            out.extend(if border {
                [0, 0]
            } else {
                [byte(hidden * 1.5), byte(house)]
            });
        }
    }
    out
}

/// Texels along each side of a block, and the blocks along x and z.
const BLOCK: usize = 16;
const BLOCKS: (usize, usize) = (SIZE.0 / BLOCK, SIZE.1 / BLOCK);

/// Whether anything can shade a block, because it stands there or in the blocks around it. Most of
/// the lawn is empty.
fn near(heights: &[f32]) -> Vec<bool> {
    const { assert!(EDGE == BLOCK, "the edge is one block wide") };
    let (w, h) = (BLOCKS.0 + 2, BLOCKS.1 + 2);
    let mut full = vec![false; w * h];
    for (row, tops) in heights.chunks_exact(WIDE).enumerate() {
        for (column, tops) in tops.chunks_exact(BLOCK).enumerate() {
            full[row / BLOCK * w + column] |= tops.iter().any(|top| *top > 0.0);
        }
    }
    let around = |i: usize| {
        let (x, y) = (i % BLOCKS.0, i / BLOCKS.0);
        (y..y + 3).any(|y| full[y * w + x..][..3].contains(&true))
    };
    (0..BLOCKS.0 * BLOCKS.1).map(around).collect()
}

/// The highest point over each texel and around the plot, of all that begins near the lawn.
fn heights(half: Vec2, cell: Vec2, garden: &Mesh) -> Vec<f32> {
    let (w, h) = SIZE;
    let mut out = vec![0.0f32; WIDE * LONG];
    let step = cell.min_element();
    for t in garden.indices.chunks_exact(3) {
        let corners = [0, 1, 2].map(|i| garden.vertices[t[i] as usize].position());
        let low = corners.iter().map(|c| c.y).fold(f32::MAX, f32::min);
        let high = corners.iter().map(|c| c.y).fold(f32::MIN, f32::max);
        // What lies flat, like a path, hides nothing.
        let away = |c: &Vec3| c.x.abs() > half.x + 1.0 || c.z.abs() > half.y + 1.0;
        if low > LOW || high < 0.05 || corners.iter().any(away) {
            continue;
        }
        let (ab, ac) = (corners[1] - corners[0], corners[2] - corners[0]);
        let longest = ab.length().max(ac.length()).max((ac - ab).length());
        let n = (longest / step).ceil().clamp(1.0, 64.0) as usize;
        for i in 0..=n {
            for j in 0..=n - i {
                let p = corners[0] + (ab * i as f32 + ac * j as f32) / n as f32;
                let at = (Vec2::new(p.x, p.z) + half) / cell;
                if at.cmpge(Vec2::ZERO).all() && at.x < w as f32 && at.y < h as f32 {
                    let top = &mut out[(at.y as usize + EDGE) * WIDE + at.x as usize + EDGE];
                    // Daisies and blades of grass leave no mark.
                    *top = top.max(p.y - 0.2);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Surface;
    use crate::palette;

    #[test]
    fn the_lawn_is_dark_next_to_things_and_houses_only() {
        let mut garden = Mesh::new();
        let paint = Surface::paint(palette::DOOR_RED);
        garden.block(Vec3::new(4.0, 0.5, 5.0), Vec3::ONE, 0.03, paint);
        // The top of a tree.
        garden.block(Vec3::new(-5.0, 4.0, 5.0), Vec3::ONE * 2.0, 0.03, paint);
        let half = Vec2::new(10.0, 16.0);
        let map = bake(half, &garden, &[(-8.0, Vec2::new(4.0, 3.0))]);
        let at = |x: f32, z: f32| {
            let p = (Vec2::new(x, z) + half) / (2.0 * half);
            let i = (p.y * SIZE.1 as f32) as usize * SIZE.0 + (p.x * SIZE.0 as f32) as usize;
            [map[2 * i], map[2 * i + 1]]
        };
        assert_eq!(map.len(), SIZE.0 * SIZE.1 * 2);
        assert!(at(4.0, 5.7)[0] > 60, "beside the block: {:?}", at(4.0, 5.7));
        assert!(at(4.0, 8.0)[0] < 5, "away from it");
        assert!(at(-5.0, 5.0)[0] < 5, "below the tree top");
        assert!(at(0.0, -4.8)[1] > 120 && at(0.0, 2.0)[1] < 5, "the house");
        assert_eq!(map[0..2], [0, 0], "the border");
    }
}
