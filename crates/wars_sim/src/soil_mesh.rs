//! Turns the density field into a smooth surface, with the "surface nets" method: one corner
//! in each cell that the surface passes through, placed where the surface is on average.

use rapier3d::math::Vector;

use crate::soil::{CELL, CHUNK, Soil};

const NONE: u32 = u32::MAX;
/// Cells along a chunk, plus the last cell of the chunk before, so that seams match.
const SPAN: usize = CHUNK + 1;
/// Rows of grid points, by z and y. The first is the one before the chunk.
type Points = [[u32; CHUNK + 2]; CHUNK + 2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoilCorner {
    pub position: Vector,
    pub normal: Vector,
    /// It is mud.
    pub wet: bool,
}

/// Surface of one chunk. Keep one and fill it again, to save memory work.
#[derive(Clone, Debug, Default)]
pub struct SoilMesh {
    pub corners: Vec<SoilCorner>,
    /// Three for each triangle, anticlockwise seen from the air.
    pub indices: Vec<u32>,
}

impl Soil {
    #[must_use]
    pub fn chunk_count(&self) -> usize {
        self.chunks().iter().product()
    }

    /// Fills `mesh` with the surface inside a chunk.
    pub fn mesh_chunk(&self, chunk: usize, mesh: &mut SoilMesh) {
        mesh.corners.clear();
        mesh.indices.clear();
        let [across, up, _] = self.chunks();
        let base = [chunk % across, chunk / across % up, chunk / across / up].map(|c| c * CHUNK);
        // Grid points count from the one before the chunk, which the garden's edge does not have.
        let first = base.map(|b| usize::from(b == 0));
        let last = [0, 1, 2].map(|i| (self.size()[i] - base[i]).min(CHUNK + 1));
        let solid = self.solid_points(base, first, last);

        let slot = |[x, y, z]: [usize; 3]| (z * SPAN + y) * SPAN + x;
        let mut corners = [NONE; SPAN * SPAN * SPAN];
        let inside = bits(first[0], last[0]);
        for z in first[2]..last[2] {
            for y in first[1]..last[1] {
                let rows = [
                    solid[z][y],
                    solid[z][y + 1],
                    solid[z + 1][y],
                    solid[z + 1][y + 1],
                ];
                let some = rows.iter().fold(0, |all, row| all | row | row >> 1);
                let every = rows.iter().fold(u32::MAX, |all, row| all & row & row >> 1);
                for x in ones(some & !every & inside) {
                    let cell = [base[0] + x - 1, base[1] + y - 1, base[2] + z - 1];
                    corners[slot([x, y, z])] = mesh.corners.len() as u32;
                    mesh.corners.push(self.corner(cell));
                }
            }
        }

        // Which points of a row lie in the chunk, and which of those have a next one along x.
        let (here, next) = (bits(1, last[0].min(CHUNK) + 1), bits(1, last[0]));
        for z in 1..=last[2].min(CHUNK) {
            for y in 1..=last[1].min(CHUNK) {
                let row = solid[z][y];
                // The surface crosses the grid edges between solid points and open ones.
                let crossed = [
                    (row ^ row >> 1) & next,
                    if y < last[1] {
                        row ^ solid[z][y + 1]
                    } else {
                        0
                    } & here,
                    if z < last[2] {
                        row ^ solid[z + 1][y]
                    } else {
                        0
                    } & here,
                ];
                for x in ones(crossed[0] | crossed[1] | crossed[2]) {
                    for axis in (0..3).filter(|axis| crossed[*axis] >> x & 1 == 1) {
                        // The four cells around the edge form a square.
                        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                        let square = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| {
                            let mut cell = [x - 1, y - 1, z - 1];
                            cell[axis] += 1;
                            cell[u] += a;
                            cell[v] += b;
                            corners[slot(cell)]
                        });
                        if square.contains(&NONE) {
                            continue;
                        }
                        let [a, b, c, d] = square;
                        mesh.indices.extend(if row >> x & 1 == 1 {
                            [a, b, c, a, c, d]
                        } else {
                            [a, c, b, a, d, c]
                        });
                    }
                }
            }
        }
    }

    /// One bit for each grid point in and next to a chunk, in rows along x: whether it is solid.
    /// Most points are far from the surface, and whole rows of bits compare at once.
    fn solid_points(&self, base: [usize; 3], first: [usize; 3], last: [usize; 3]) -> Points {
        let mut points = Points::default();
        let length = last[0] + 1 - first[0];
        for (z, rows) in points
            .iter_mut()
            .enumerate()
            .take(last[2] + 1)
            .skip(first[2])
        {
            for (y, bits) in rows.iter_mut().enumerate().take(last[1] + 1).skip(first[1]) {
                let start = [first[0], y, z];
                let row = self.row([0, 1, 2].map(|i| base[i] + start[i] - 1), length);
                for (x, density) in row.iter().enumerate() {
                    *bits |= u32::from(*density > 0.0) << (first[0] + x);
                }
            }
        }
        points
    }

    /// The surface corner in the cell that starts at a grid point. The surface must pass the cell.
    fn corner(&self, cell: [usize; 3]) -> SoilCorner {
        let offset = |i: usize| [i & 1, i >> 1 & 1, i >> 2 & 1];
        let grid = |i: usize| {
            let o = offset(i);
            [cell[0] + o[0], cell[1] + o[1], cell[2] + o[2]]
        };
        let density: [f32; 8] = std::array::from_fn(|i| self.density_at(grid(i)));
        let place = |i: usize| Vector::from(offset(i).map(|o| o as f32));
        let (mut sum, mut crossings) = (Vector::ZERO, 0.0);
        for a in 0..8 {
            for b in [a | 1, a | 2, a | 4] {
                if (density[a] > 0.0) != (density[b] > 0.0) {
                    let t = density[a] / (density[a] - density[b]);
                    sum += place(a).lerp(place(b), t);
                    crossings += 1.0;
                }
            }
        }
        let position = self.point(cell) + sum / crossings * CELL;
        // Colour comes from the most solid corner: that is the soil you see.
        let deepest = (0..8)
            .max_by(|a, b| density[*a].total_cmp(&density[*b]))
            .unwrap_or(0);
        SoilCorner {
            position,
            normal: self.normal(position),
            wet: self.wet_at(grid(deepest)),
        }
    }
}

/// Bits from one place up to, but not including, another.
fn bits(from: usize, to: usize) -> u32 {
    (1 << to) - (1 << from)
}

/// Places of the bits that are set, lowest first.
fn ones(mut bits: u32) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let place = bits.trailing_zeros();
        bits &= bits.wrapping_sub(1);
        (place < u32::BITS).then_some(place as usize)
    })
}
