//! Turns the density field into a smooth surface, with the "surface nets" method: one corner
//! in each cell that the surface passes through, placed where the surface is on average.

use rapier3d::math::Vector;

use crate::soil::{CELL, CHUNK, Soil};

const NONE: u32 = u32::MAX;
/// Cells along a chunk, plus the last cell of the chunk before, so that seams match.
const SPAN: usize = CHUNK + 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoilCorner {
    pub position: Vector,
    pub normal: Vector,
    /// Index in [`Soil::kinds`].
    pub kind: u8,
    /// Open sky above, from 0 in a tunnel to 1 on the lawn. Use it to darken tunnels.
    pub sky: f32,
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
        let size = self.size();
        let slot = |[x, y, z]: [usize; 3]| (z * SPAN + y) * SPAN + x;
        let rows = self.solid_rows(base);
        // Points of the chunk along each axis that the garden has.
        let span = [0, 1, 2].map(|i| (size[i] - base[i]).min(SPAN));

        // Most cells are all soil or all air. Comparing whole rows skips those at once.
        let mut corners = [NONE; SPAN * SPAN * SPAN];
        let first = base.map(|b| usize::from(b == 0));
        let inside = (1u32 << span[0]) - (1 << first[0]);
        for z in first[2]..span[2] {
            for y in first[1]..span[1] {
                let four = [
                    rows[z][y],
                    rows[z][y + 1],
                    rows[z + 1][y],
                    rows[z + 1][y + 1],
                ];
                let any = four.iter().fold(0, |sum, row| sum | row);
                let all = four.iter().fold(u32::MAX, |sum, row| sum & row);
                let mixed = (any | any >> 1) & !(all & all >> 1);
                for x in bits(mixed & inside) {
                    let cell = [x, y, z];
                    if let Some(corner) = self.corner([0, 1, 2].map(|i| base[i] + cell[i] - 1)) {
                        corners[slot(cell)] = mesh.corners.len() as u32;
                        mesh.corners.push(corner);
                    }
                }
            }
        }

        let inside = (1u32 << span[0].min(CHUNK)) - 1;
        let has_next = (1u32 << (span[0] - 1)) - 1;
        for z in 0..span[2].min(CHUNK) {
            for y in 0..span[1].min(CHUNK) {
                // The bit of a point is one higher than its place in the chunk.
                let here = rows[z + 1][y + 1] >> 1;
                let crossed = [
                    (here ^ here >> 1) & has_next,
                    if y + 1 < span[1] {
                        here ^ rows[z + 1][y + 2] >> 1
                    } else {
                        0
                    },
                    if z + 1 < span[2] {
                        here ^ rows[z + 2][y + 1] >> 1
                    } else {
                        0
                    },
                ];
                for x in bits((crossed[0] | crossed[1] | crossed[2]) & inside) {
                    let solid = here >> x & 1 == 1;
                    for axis in (0..3).filter(|axis| crossed[*axis] >> x & 1 == 1) {
                        // The surface crosses this grid edge. The four cells around it form a square.
                        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                        let square = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| {
                            let mut cell = [x, y, z];
                            cell[axis] += 1;
                            cell[u] += a;
                            cell[v] += b;
                            corners[slot(cell)]
                        });
                        if square.contains(&NONE) {
                            continue;
                        }
                        let [a, b, c, d] = square;
                        mesh.indices.extend(if solid {
                            [a, b, c, a, c, d]
                        } else {
                            [a, c, b, a, d, c]
                        });
                    }
                }
            }
        }
    }

    /// Which points in and around a chunk are soil. Each row along x is one number, with a bit for
    /// each point. All three axes start one point before the chunk. Outside the garden is air.
    fn solid_rows(&self, base: [usize; 3]) -> [[u32; SPAN + 1]; SPAN + 1] {
        let size = self.size();
        let from = base[0].saturating_sub(1);
        let to = (base[0] + SPAN).min(size[0]);
        let shift = from + 1 - base[0];
        let mut rows = [[0; SPAN + 1]; SPAN + 1];
        for (z, layer) in (base[2]..).zip(&mut rows) {
            for (y, row) in (base[1]..).zip(layer) {
                // Here y and z are one too high, to stay above zero.
                if (1..=size[1]).contains(&y) && (1..=size[2]).contains(&z) {
                    let bits = self
                        .densities([from, y - 1, z - 1], to - from)
                        .iter()
                        .rfold(0, |bits, density| bits << 1 | u32::from(*density > 0.0));
                    *row = bits << shift;
                }
            }
        }
        rows
    }

    /// The surface corner in the cell that starts at a grid point, if the surface passes it.
    fn corner(&self, cell: [usize; 3]) -> Option<SoilCorner> {
        let offset = |i: usize| [i & 1, i >> 1 & 1, i >> 2 & 1];
        let grid = |i: usize| {
            let o = offset(i);
            [cell[0] + o[0], cell[1] + o[1], cell[2] + o[2]]
        };
        let density: [f32; 8] = std::array::from_fn(|i| self.density_at(grid(i)));
        let solid = density.iter().filter(|d| **d > 0.0).count();
        if solid == 0 || solid == 8 {
            return None;
        }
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
        Some(SoilCorner {
            position,
            normal: self.normal(position),
            kind: self.kind_at(grid(deepest)),
            sky: self.sky(position),
        })
    }

    /// Share of five upward probes that reach the open air.
    fn sky(&self, p: Vector) -> f32 {
        const PROBES: [(f32, f32); 5] = [
            (0.0, 0.0),
            (0.55, 0.0),
            (-0.55, 0.0),
            (0.0, 0.55),
            (0.0, -0.55),
        ];
        let open = PROBES.iter().filter(|(x, z)| {
            let steps = ((0.4 - p.y) / CELL).ceil().max(0.0) as usize;
            (1..=steps).all(|i| self.sample(p + Vector::new(*x, 0.05 + i as f32 * CELL, *z)) <= 0.1)
        });
        open.count() as f32 / PROBES.len() as f32
    }
}

/// The places of the ones in a number, lowest first.
fn bits(mut number: u32) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let place = number.trailing_zeros();
        number &= number.wrapping_sub(1);
        (place < u32::BITS).then_some(place as usize)
    })
}

#[cfg(test)]
mod tests {
    use mole_levels::campaign;

    use super::*;
    use crate::soil::Claws;

    fn garden() -> Soil {
        let c = campaign().expect("levels load");
        Soil::new(&c.houses[0].ground, &c.rules, &[])
    }

    fn whole(soil: &Soil) -> Vec<SoilMesh> {
        (0..soil.chunk_count())
            .map(|i| {
                let mut mesh = SoilMesh::default();
                soil.mesh_chunk(i, &mut mesh);
                mesh
            })
            .collect()
    }

    fn area_facing(meshes: &[SoilMesh], direction: Vector) -> f32 {
        let mut area = 0.0;
        for mesh in meshes {
            for t in mesh.indices.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.corners[i as usize].position);
                area += (b - a).cross(c - a).dot(direction).max(0.0) / 2.0;
            }
        }
        area
    }

    #[test]
    fn untouched_lawn_is_one_flat_sheet_facing_up() {
        let soil = garden();
        let meshes = whole(&soil);
        let area = area_facing(&meshes, Vector::Y);
        assert!((area - 23.75 * 23.75).abs() < 15.0, "{area}");
        assert_eq!(area_facing(&meshes, -Vector::Y), 0.0);
        let corners = meshes.iter().flat_map(|m| &m.corners);
        assert!(
            corners
                .clone()
                .all(|c| c.position.y.abs() < 1e-3 && c.sky == 1.0)
        );
    }

    #[test]
    fn a_hidden_cave_has_a_dark_closed_wall() {
        let mut soil = garden();
        let claws = Claws {
            speed: 20.0,
            hardness: 9,
            radius: 1.0,
        };
        let at = Vector::new(0.3, -3.0, 0.2);
        for _ in 0..10 {
            soil.dig(at, &claws, 1.0 / 60.0, |_| {});
        }
        let meshes = whole(&soil);
        let (up, down) = (
            area_facing(&meshes, Vector::Y) - 23.75 * 23.75,
            area_facing(&meshes, -Vector::Y),
        );
        assert!((up - down).abs() < 15.0 && down > 1.5, "{up} {down}");
        let mut cave = meshes
            .iter()
            .flat_map(|m| &m.corners)
            .filter(|c| c.position.y < -1.0)
            .peekable();
        assert!(cave.peek().is_some());
        for corner in cave {
            assert_eq!(corner.sky, 0.0);
            assert!(
                corner.normal.dot(at - corner.position) > 0.0,
                "the wall faces the cave"
            );
        }
    }
}
