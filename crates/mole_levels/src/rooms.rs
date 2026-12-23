//! The rooms of a house as boxes, for breaking room by room.

use crate::{House, plan::planned_rooms};

/// One room. The box runs from the middle of one wall to the middle of the next, and from the
/// underside of its floor to the underside of the floor or roof above.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub id: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl House {
    #[must_use]
    pub fn rooms(&self) -> Vec<Room> {
        self.blocks.iter().flat_map(planned_rooms).collect()
    }
}
