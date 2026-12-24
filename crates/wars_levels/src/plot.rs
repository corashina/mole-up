//! Puts two houses on one plot, front to front, with a fence between the gardens. See [`Owner`] for
//! which side is which.

use wars_core::Owner;

use crate::{House, Part, Rules};

/// Where both houses stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    /// From the middle of the fence to the edge of the plot, along x and z.
    pub half: [f32; 2],
    /// From the fence to the middle of each house along z, by [`Owner::index`].
    pub middle: [f32; 2],
    /// From the fence to the front of each house.
    pub garden: f32,
    pub soil_depth: f32,
    pub fence_height: f32,
}

impl Plot {
    /// `houses` are yours and the neighbour's, as by [`Owner::index`].
    #[must_use]
    pub fn new(houses: [&House; 2], rules: &Rules) -> Self {
        let sizes = &rules.plot;
        let garden = sizes.between_houses / 2.0;
        let outlines = houses.map(House::outline);
        let middle = outlines.map(|[_, _, _, front]| garden + front);
        let most = |sides: [f32; 2]| sides[0].max(sides[1]);
        let wide = most(outlines.map(|[west, _, east, _]| east.max(-west)));
        let deep = most([0, 1].map(|i| middle[i] - outlines[i][1]));
        Self {
            // Whole metres suit the grid of the soil.
            half: [
                (wide + sizes.beside_house).ceil(),
                (deep + sizes.behind_house).ceil(),
            ],
            middle,
            garden,
            soil_depth: sizes.soil_depth,
            fence_height: sizes.fence_height,
        }
    }

    /// Moves a point from the space of a house to the plot. Your house is turned by half a turn.
    #[must_use]
    pub fn place(&self, owner: Owner, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let middle = self.middle[owner.index()];
        match owner {
            Owner::Neighbour => [x, y, z - middle],
            Owner::You => [-x, y, middle - z],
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

    /// Every box of a house in the order of [`House::parts`], but where it stands on the plot.
    #[must_use]
    pub fn parts(&self, owner: Owner, house: &House, rules: &Rules) -> Vec<Part> {
        let mut parts = house.parts(rules);
        for part in &mut parts {
            (part.min, part.max) = self.place_box(owner, part.min, part.max);
        }
        parts
    }

    /// Where a person starts: x and z on the lawn, halfway between the fence and the house.
    #[must_use]
    pub fn start(&self, owner: Owner) -> [f32; 2] {
        // A little to the side, so that nothing in front of the door is in the way.
        [owner.sign() * 2.5, owner.sign() * self.garden / 2.0]
    }

    /// Where the machines of one side wait in the shed behind `house`, the widest place first.
    #[must_use]
    pub fn stalls(&self, owner: Owner, house: &House) -> [[f32; 3]; 6] {
        let stalls = house.shed().stalls();
        stalls.map(|[x, z]| self.place(owner, [x, 0.0, z]))
    }

    /// Where a person stands before a fight: behind the house, across from the shed.
    #[must_use]
    pub fn back(&self, owner: Owner) -> [f32; 2] {
        /// From the edge of the plot, in metres. The fence takes the first part of it.
        const FROM_EDGE: f32 = 1.5;
        [
            owner.sign() * 3.6,
            owner.sign() * (self.half[1] - FROM_EDGE),
        ]
    }
}
