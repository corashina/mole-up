//! Splits a house into rooms. A house breaks room by room, so each room falls as one section.

use crate::{model::House, plan::planned_rooms};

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
        let blocks = self.blocks.iter().flat_map(planned_rooms);
        blocks.chain(chimneys).collect()
    }
}
