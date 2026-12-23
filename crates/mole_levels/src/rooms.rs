//! Splits a house into rooms. A house breaks room by room, so each room falls as one section.

use crate::{
    model::{Axis, Block, Foundation, House},
    plan::planned_rooms,
};

/// Rooms of blocks without a plan are about this wide, in metres.
const ACROSS: f32 = 4.0;
const ALONG: f32 = 5.0;

/// A box from the middle of one wall to the middle of the next, and from the underside of its
/// floor to the underside of the floor or roof above. The rooms of a storey cover its whole block.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    /// Starts with the id of its block or chimney and a dot, like the parts that belong to it.
    pub id: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl House {
    /// Every room of the house, in a fixed order. A chimney counts as a room of its own.
    #[must_use]
    pub fn rooms(&self) -> Vec<Room> {
        let chimneys = self.chimneys.iter().map(|c| Room {
            id: format!("{}.stack", c.id),
            min: [c.at[0] - c.size[0] / 2.0, 0.0, c.at[1] - c.size[1] / 2.0],
            max: [
                c.at[0] + c.size[0] / 2.0,
                c.height,
                c.at[1] + c.size[1] / 2.0,
            ],
        });
        let blocks = self.blocks.iter().flat_map(|b| {
            if b.plan.is_empty() {
                cut(b)
            } else {
                planned_rooms(b)
            }
        });
        blocks.chain(chimneys).collect()
    }
}

/// Cuts a block without a plan at its inner walls, and large rooms again along the bays.
fn cut(block: &Block) -> Vec<Room> {
    let [w, d] = block.size;
    let (length, span) = match block.span {
        Axis::Z => (w, d),
        Axis::X => (d, w),
    };
    let across: Vec<f32> = {
        let rooms = (length / ACROSS)
            .round()
            .clamp(1.0, block.bays.max(1) as f32) as u32;
        let bay = |i: u32| (i * block.bays) as f32 / rooms as f32;
        (0..=rooms)
            .map(|i| length * bay(i).round() / block.bays.max(1) as f32)
            .collect()
    };
    let mut walls = vec![0.0];
    walls.extend(&block.inner_walls);
    walls.push(span);
    let mut along = vec![0.0];
    for pair in walls.windows(2) {
        let rooms = ((pair[1] - pair[0]) / ALONG).round().max(1.0);
        along.extend((1..=rooms as u32).map(|i| pair[0] + (pair[1] - pair[0]) * i as f32 / rooms));
    }

    let mut storeys = Vec::new();
    let mut bottom = 0.0;
    match block.foundation {
        Foundation::Cellar { height, .. } => storeys.push(("c".to_owned(), -height, 0.0)),
        Foundation::Stilts { height, .. } => bottom = height,
        _ => {}
    }
    for storey in 0..block.storeys {
        let top = bottom + block.storey_height;
        storeys.push((storey.to_string(), bottom, top));
        bottom = top;
    }

    let corner = [block.at[0] - w / 2.0, block.at[1] - d / 2.0];
    let mut rooms = Vec::new();
    for (storey, low, high) in storeys {
        for (i, u) in across.windows(2).enumerate() {
            for (k, v) in along.windows(2).enumerate() {
                let (x, z) = match block.span {
                    Axis::Z => (u, v),
                    Axis::X => (v, u),
                };
                rooms.push(Room {
                    id: format!("{}.s{storey}.room{i}{k}", block.id),
                    min: [corner[0] + x[0], low, corner[1] + z[0]],
                    max: [corner[0] + x[1], high, corner[1] + z[1]],
                });
            }
        }
    }
    rooms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_cover_each_storey_without_overlap() {
        for house in crate::campaign().expect("levels load").houses {
            for block in &house.blocks {
                let area: f32 = cut(block)
                    .iter()
                    .filter(|r| r.id.contains(".s0."))
                    .map(|r| (r.max[0] - r.min[0]) * (r.max[2] - r.min[2]))
                    .sum();
                let floor = block.size[0] * block.size[1];
                assert!(
                    (area - floor).abs() < 0.01,
                    "{}: {area} of {floor}",
                    block.id
                );
            }
        }
    }

    #[test]
    fn no_room_id_is_used_twice() {
        for house in crate::campaign().expect("levels load").houses {
            let mut ids: Vec<String> = house.rooms().into_iter().map(|r| r.id).collect();
            let all = ids.len();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), all, "{}", house.id);
        }
    }
}
