//! Puts two equal houses on one plot, front to front, with a fence between the gardens.
//!
//! The fence runs along x at z = 0. Your side is the one with positive z, so at the start you look
//! along -z, at the neighbour's front door.

use crate::{House, Part, Rules};

/// Whose house, garden or tool something is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Owner {
    You,
    Neighbour,
}

impl Owner {
    pub const BOTH: [Self; 2] = [Self::You, Self::Neighbour];

    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::You => Self::Neighbour,
            Self::Neighbour => Self::You,
        }
    }

    /// Whose garden a point is in, by its z.
    #[must_use]
    pub fn of_side(z: f32) -> Self {
        if z > 0.0 { Self::You } else { Self::Neighbour }
    }

    /// 1 on your side of the fence, -1 on the other.
    #[must_use]
    pub fn sign(self) -> f32 {
        match self {
            Self::You => 1.0,
            Self::Neighbour => -1.0,
        }
    }
}

/// Where both houses stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    /// From the middle of the fence to the edge of the plot, along x and z.
    pub half: [f32; 2],
    /// From the fence to the middle of each house, along z.
    pub middle: f32,
    pub soil_depth: f32,
    pub fence_height: f32,
}

impl Plot {
    #[must_use]
    pub fn new(house: &House, rules: &Rules) -> Self {
        let [west, back, east, front] = house.outline();
        let sizes = &rules.plot;
        let middle = sizes.between_houses / 2.0 + front;
        Self {
            // Whole metres suit the grid of the soil.
            half: [
                (east.max(-west) + sizes.beside_house).ceil(),
                (middle - back + sizes.behind_house).ceil(),
            ],
            middle,
            soil_depth: sizes.soil_depth,
            fence_height: sizes.fence_height,
        }
    }

    /// Moves a point from the space of the house to the plot. Your house is turned by half a turn.
    #[must_use]
    pub fn place(&self, owner: Owner, [x, y, z]: [f32; 3]) -> [f32; 3] {
        match owner {
            Owner::Neighbour => [x, y, z - self.middle],
            Owner::You => [-x, y, self.middle - z],
        }
    }

    /// The same for a box, given by its lowest and highest corner.
    #[must_use]
    pub fn place_box(&self, owner: Owner, min: [f32; 3], max: [f32; 3]) -> ([f32; 3], [f32; 3]) {
        let (a, b) = (self.place(owner, min), self.place(owner, max));
        (
            std::array::from_fn(|i| a[i].min(b[i])),
            std::array::from_fn(|i| a[i].max(b[i])),
        )
    }

    /// Every box of both houses: yours, then the neighbour's. Both have the same order as
    /// [`House::parts`].
    #[must_use]
    pub fn parts(&self, house: &House, rules: &Rules) -> Vec<(Owner, Part)> {
        let parts = house.parts(rules);
        let placed = |owner| {
            parts.iter().map(move |part| {
                let (min, max) = self.place_box(owner, part.min, part.max);
                let part = Part {
                    min,
                    max,
                    ..part.clone()
                };
                (owner, part)
            })
        };
        Owner::BOTH.into_iter().flat_map(placed).collect()
    }

    /// Where a person starts: on the lawn, halfway between the fence and the house.
    #[must_use]
    pub fn start(&self, owner: Owner, house: &House, rules: &Rules) -> [f32; 2] {
        let [west, _, east, _] = house.outline();
        // A little to the side, so that nothing in front of the door is in the way.
        let x = (east - west) * 0.25;
        [
            owner.sign() * x,
            owner.sign() * rules.plot.between_houses / 4.0,
        ]
    }
}
