//! The shapes of the data files. Units are metres, y is up, the lawn is y = 0
//! and every house is centred near x = 0, z = 0.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One level: a house, the ground under it and whoever protects it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct House {
    /// Stable id used in saved games. Never change one after release.
    pub id: String,
    pub name: String,
    /// The one new thing this house teaches, in the player's words.
    pub teaches: String,
    /// Money for just reaching the winning collapse share.
    pub payout: u32,
    /// Claw level the player must own before the house can be brought down.
    /// Level 1 is what the mole starts with.
    #[serde(default = "first_level")]
    pub claws_needed: usize,
    pub ground: Ground,
    pub blocks: Vec<Block>,
    #[serde(default)]
    pub chimneys: Vec<Chimney>,
    /// Parts that are rotten or badly built, and so give way sooner.
    #[serde(default)]
    pub soft_spots: Vec<SoftSpot>,
    #[serde(default)]
    pub utilities: Vec<Utility>,
    #[serde(default)]
    pub guards: Vec<Guard>,
    /// Ponds and hedges guards walk around: x min, z min, x max, z max.
    #[serde(default)]
    pub obstacles: Vec<[f32; 4]>,
    /// Multiplies how far guards hear in this house.
    #[serde(default = "one")]
    pub hearing: f32,
    /// Where the mole starts, on the lawn: x, z.
    pub start: [f32; 2],
    /// Lawn spots with a good view of the collapse: x, z.
    pub viewpoints: Vec<[f32; 2]>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ground {
    /// Width (x) and length (z) of the garden, centred on the origin.
    pub plot: [f32; 2],
    /// Layers from the lawn down. Below the last one is solid bedrock.
    pub layers: Vec<Layer>,
    /// Boxes of another soil inside the layers. Later ones win.
    #[serde(default)]
    pub pockets: Vec<Pocket>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub soil: String,
    /// Depth of the bottom of this layer below the lawn.
    pub to: f32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pocket {
    pub soil: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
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

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UtilityKind {
    WaterPipe,
    PowerCable,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Utility {
    pub id: String,
    pub kind: UtilityKind,
    /// Corners of the run, underground.
    pub path: Vec<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardKind {
    Homeowner,
    Dog,
    Gardener,
    PestController,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Guard {
    pub kind: GuardKind,
    /// x, z.
    pub spawn: [f32; 2],
    /// Lawn points walked in a loop: x, z.
    pub patrol: Vec<[f32; 2]>,
    /// Alertness from 0 to 1 at which this guard comes out. 0 is from the start.
    #[serde(default)]
    pub joins_at: f32,
}

/// Numbers shared by every house.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Share of the building's mass that must fall to win.
    pub win_share: f32,
    /// Payout multiplier when everything falls. It grows evenly from 1 at `win_share`.
    pub full_collapse_bonus: f32,
    /// Share of the payout for beating a house again without a better result.
    pub repeat_share: f32,
    /// Half the width of a tunnel dug with the starting claws, in metres.
    pub tunnel_radius: f32,
    pub soils: BTreeMap<String, Soil>,
    pub materials: BTreeMap<String, Material>,
    pub utilities: BTreeMap<UtilityKind, Break>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Soil {
    /// Claws dig soil up to their own hardness.
    pub hardness: u32,
    /// Seconds to dig one cubic metre with the starting claws.
    pub seconds_per_m3: f32,
    /// Multiplies digging noise.
    pub noise: f32,
    /// Seconds before an unsupported tunnel roof falls in. Absent means never.
    #[serde(default)]
    pub caves_in_after: Option<f32>,
    /// What it becomes when flooded. Absent means water changes nothing.
    #[serde(default)]
    pub flooded: Option<String>,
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

/// What happens when a pipe or cable is broken.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Break {
    /// Seconds the flood or blackout lasts.
    pub seconds: f32,
    /// Metres around the break that are flooded. 0 for a blackout.
    pub flood_radius: f32,
    /// Multiplies how far guards see while it lasts.
    pub guard_sight: f32,
    /// Whether the pest controller's scanner stops working.
    pub scanner_off: bool,
    /// Which guard leaves the hunt to deal with it.
    pub distracts: GuardKind,
    /// Multiplies the mole's speed inside the flood.
    pub mole_speed: f32,
}

/// The part of `data/equipment.json` that levels depend on. The equipment crate
/// reads the whole file through [`crate::EQUIPMENT_JSON`].
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shop {
    /// The first entry is what the mole starts with.
    pub claws: Vec<Claws>,
    pub sonar: Vec<Priced>,
    pub map: Vec<Priced>,
    pub vibration_sensor: Vec<Priced>,
    pub quiet_paws: Vec<Priced>,
    pub explosives: Vec<Priced>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Claws {
    pub price: u32,
    pub dig_speed: f32,
    pub max_hardness: u32,
}

/// One level of an item, ignoring what it does.
#[derive(Clone, Debug, Deserialize)]
pub struct Priced {
    pub price: u32,
}

fn first_level() -> usize {
    1
}

fn one() -> f32 {
    1.0
}
