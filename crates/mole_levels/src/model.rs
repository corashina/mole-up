//! The shapes of the data files. Units are metres, y is up, the lawn is y = 0
//! and every house is centred near x = 0, z = 0, with its front to the south. [`crate::Plot`] puts
//! two of them into the world.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The house of one neighbour. In a fight you get the same one.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct House {
    /// Stable id used in saved games. Never change one after release.
    pub id: String,
    pub name: String,
    /// Coins for winning with just the winning share of damage.
    pub payout: u32,
    pub blocks: Vec<Block>,
    #[serde(default)]
    pub chimneys: Vec<Chimney>,
    /// Parts that are rotten or badly built, and so give way sooner.
    #[serde(default)]
    pub soft_spots: Vec<SoftSpot>,
}

/// A rectangular piece of a house. [`crate::House::parts`] turns it into walls,
/// floors, roof sections and footings.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub id: String,
    /// Centre: x, z.
    pub at: [f32; 2],
    /// Width (x) and length (z).
    pub size: [f32; 2],
    pub storeys: u32,
    pub storey_height: f32,
    pub walls: String,
    pub floors: String,
    /// Direction the floor planks and roof sections span.
    pub span: Axis,
    /// Number of plank-wide sections across the other direction.
    pub bays: u32,
    /// Inner supporting walls, as distances from the block's low edge along `span`.
    #[serde(default)]
    pub inner_walls: Vec<f32>,
    pub foundation: Foundation,
    pub roof: Roof,
    #[serde(default)]
    pub doors: Vec<Door>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Z,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Foundation {
    /// Separate blocks under the ends of every floor section.
    Pads { size: f32, depth: f32 },
    /// Pads that carry the house on posts above the lawn.
    Stilts { size: f32, depth: f32, height: f32 },
    /// A continuous footing under every wall.
    Strip { depth: f32 },
    /// The ground floor is a concrete plate lying on the soil.
    Slab,
    /// An underground room. The footings sit below its floor.
    Cellar { height: f32, depth: f32 },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Roof {
    pub shape: RoofShape,
    pub height: f32,
    pub material: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoofShape {
    Flat,
    /// Two slopes, with the ridge across the span.
    Gable,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Door {
    pub side: Side,
    pub bay: u32,
}

/// North is towards negative z.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    North,
    South,
    West,
    East,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Chimney {
    pub id: String,
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub height: f32,
    pub depth: f32,
    pub material: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SoftSpot {
    /// Id of a part made by [`crate::House::parts`].
    pub part: String,
    /// Share of the normal strength that is left, above 0 and below 1.
    pub strength: f32,
}

/// Numbers shared by every house.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Share of the other house's mass that must fall to win.
    pub win_share: f32,
    /// Payout multiplier when everything falls. It grows evenly from 1 at `win_share`.
    pub full_collapse_bonus: f32,
    /// Share of the payout for beating a neighbour again without a better result.
    pub repeat_share: f32,
    pub plot: PlotRules,
    pub materials: BTreeMap<String, Material>,
}

/// Sizes of the gardens, in metres.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlotRules {
    /// From the front of one house to the front of the other. The fence is in the middle.
    pub between_houses: f32,
    pub beside_house: f32,
    pub behind_house: f32,
    /// Below this is bedrock.
    pub soil_depth: f32,
    pub fence_height: f32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    /// Kilograms per cubic metre, lowered to allow for hollow construction.
    pub density: f32,
    /// How many times its normal load a part carries before it breaks.
    pub safety: f32,
    pub wall_thickness: f32,
}
