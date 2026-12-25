//! The open shed at the back of every garden, where the machines wait before a fight.

use crate::House;

/// Middles of the places in a shed along its length, from its own middle. The first one is wider,
/// for a catapult.
const STALLS: [f32; 6] = [-3.0, -1.65, -0.5, 0.65, 1.8, 2.95];
/// How much farther back than the middle of the shed the machines stand, so that nobody bumps into
/// them on the way along its open side.
const DEEP: f32 = 0.05;

/// Where a shed stands in the space of its house. Its open side faces the house.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shed {
    pub middle: [f32; 2],
}

impl Shed {
    /// Outside, along x and z.
    pub const SIZE: [f32; 2] = [7.7, 2.1];

    /// x min, z min, x max, z max.
    #[must_use]
    pub fn footprint(&self) -> [f32; 4] {
        let ([x, z], [w, d]) = (self.middle, Self::SIZE);
        [x - w / 2.0, z - d / 2.0, x + w / 2.0, z + d / 2.0]
    }

    /// Where the machines wait, the widest place first.
    #[must_use]
    pub fn stalls(&self) -> [[f32; 2]; STALLS.len()] {
        let [x, z] = self.middle;
        STALLS.map(|along| [x + along, z - DEEP])
    }
}

impl House {
    /// The shed behind this house. It stands beside the back door, so that the way out stays free,
    /// and leaves room to carry a machine past the wall.
    #[must_use]
    pub fn shed(&self) -> Shed {
        let [_, back, _, _] = self.outline();
        Shed {
            middle: [5.0, back - 3.45],
        }
    }
}
