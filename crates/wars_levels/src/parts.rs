//! Turns the short house descriptions into the boxes the game builds.

use crate::{
    model::{Axis, Chimney, House, Rules},
    plan,
};

pub(crate) const FLOOR: f32 = 0.2;
/// Extra footing width on each side of the wall it carries.
pub(crate) const FOOTING_LIP: f32 = 0.15;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PartKind {
    Footing,
    Floor,
    Wall,
    Roof,
    Chimney,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Opening {
    Door,
    Window,
    /// An inner doorway without a door in it.
    Passage,
}

/// One box of a house. Boxes touch but never overlap.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub id: String,
    pub kind: PartKind,
    pub material: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub opening: Option<Opening>,
    /// Set on gable roof sections: the direction the slope runs.
    pub gable: Option<Axis>,
    /// Lies on soil, so it falls when the soil goes.
    pub on_soil: bool,
}

/// The narrowest wall with a door or window in it.
pub(crate) const OPENING: f32 = 1.4;

impl Part {
    /// The hole for the door or window, as the lowest and the highest corner. It goes all the way
    /// through the wall.
    #[must_use]
    pub fn hole(&self) -> Option<([f32; 3], [f32; 3])> {
        let opening = self.opening?;
        let size: [f32; 3] = std::array::from_fn(|i| self.max[i] - self.min[i]);
        let along = if size[0] > size[2] { 0 } else { 2 };
        if size[along] < OPENING {
            return None;
        }
        let (floor, top) = (self.min[1], self.max[1]);
        let (half, low, high) = match opening {
            Opening::Door | Opening::Passage => (0.5, floor, (floor + 2.0).min(top - 0.2)),
            Opening::Window => (
                (size[along] * 0.22).min(0.8),
                floor + size[1] * 0.33,
                floor + size[1] * 0.78,
            ),
        };
        let middle = f32::midpoint(self.min[along], self.max[along]);
        let (mut min, mut max) = (self.min, self.max);
        (min[along], max[along]) = (middle - half, middle + half);
        (min[1], max[1]) = (low, high);
        Some((min, max))
    }

    /// Solid volume, allowing for openings and sloping roofs.
    #[must_use]
    pub fn volume(&self) -> f32 {
        let full: f32 = (0..3).map(|i| self.max[i] - self.min[i]).product();
        let filled = match (self.kind, self.opening) {
            // A roof is a shell, not a solid block.
            (PartKind::Roof, _) => {
                let area = (self.max[0] - self.min[0]) * (self.max[2] - self.min[2]);
                let slope = if self.gable.is_some() { 1.25 } else { 1.0 };
                return area * 0.15 * slope;
            }
            (_, Some(Opening::Door | Opening::Passage)) => 0.6,
            (_, Some(Opening::Window)) => 0.75,
            _ => 1.0,
        };
        full * filled
    }
}

impl House {
    /// Every box of the house, in a fixed order.
    ///
    /// # Panics
    /// If a material is missing from `rules`. [`crate::problems`] reports that first.
    #[must_use]
    pub fn parts(&self, rules: &Rules) -> Vec<Part> {
        let mut parts = Vec::new();
        for block in &self.blocks {
            let thickness = rules.materials[&block.walls].wall_thickness;
            plan::build(block, thickness, &mut parts);
        }
        for chimney in &self.chimneys {
            push_chimney(chimney, &mut parts);
        }
        parts
    }

    /// The ground that each block and chimney stands on: x min, z min, x max, z max.
    #[must_use]
    pub fn footprints(&self) -> Vec<[f32; 4]> {
        let around = |[x, z]: [f32; 2], [w, d]: [f32; 2]| {
            [x - w / 2.0, z - d / 2.0, x + w / 2.0, z + d / 2.0]
        };
        let blocks = self.blocks.iter().map(|b| around(b.at, b.size));
        let chimneys = self.chimneys.iter().map(|c| around(c.at, c.size));
        blocks.chain(chimneys).collect()
    }

    /// The box around all of [`House::footprints`].
    #[must_use]
    pub fn outline(&self) -> [f32; 4] {
        let start = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        self.footprints().iter().fold(start, |all, one| {
            [
                all[0].min(one[0]),
                all[1].min(one[1]),
                all[2].max(one[2]),
                all[3].max(one[3]),
            ]
        })
    }
}

pub(crate) fn snap(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

fn push_chimney(chimney: &Chimney, parts: &mut Vec<Part>) {
    let [x, z] = chimney.at;
    let [w, d] = chimney.size;
    let mut push = |name: &str, kind, material: &str, bottom, top, on_soil| {
        parts.push(Part {
            id: format!("{}.{name}", chimney.id),
            kind,
            material: material.into(),
            min: [snap(x - w / 2.0), bottom, snap(z - d / 2.0)],
            max: [snap(x + w / 2.0), top, snap(z + d / 2.0)],
            opening: None,
            gable: None,
            on_soil,
        });
    };
    push(
        "footing",
        PartKind::Footing,
        "concrete",
        -chimney.depth,
        0.0,
        true,
    );
    push(
        "stack",
        PartKind::Chimney,
        &chimney.material,
        0.0,
        chimney.height,
        false,
    );
}
