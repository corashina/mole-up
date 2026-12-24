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
    /// How hard both houses are to break in the fight against this neighbour. 1 is a strong house. It
    /// rises with the tools of the player, so that a later fight does not end in a minute.
    pub toughness: f32,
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
    /// How deep the footings under the walls go.
    pub footing_depth: f32,
    pub roof: Roof,
    /// The rooms, one entry for each storey from the ground up.
    pub plan: Vec<Storey>,
}

/// The rooms of one storey. All places are x and z, measured from the middle of the block.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Storey {
    pub rooms: Vec<PlanRoom>,
    pub doors: Vec<PlanDoor>,
    #[serde(default)]
    pub stairs: Option<Stairs>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlanRoom {
    pub id: String,
    /// x min, z min, x max, z max. Rooms touch and fill the block.
    pub area: [f32; 4],
    /// One entry for each window. Naming a side twice gives it two.
    #[serde(default)]
    pub windows: Vec<Side>,
    /// Material of its outer walls, if it is not the one of the block. A room with walls of glass
    /// needs no windows. They stay as thick as the others.
    #[serde(default)]
    pub walls: Option<String>,
}

/// An open doorway to the next room, or a door to the garden.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlanDoor {
    pub room: String,
    pub side: Side,
    /// Its middle along the wall: x in a north or south wall, z in the others.
    pub at: f32,
}

/// Straight stairs along z to the next storey.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stairs {
    /// Lowest and highest x.
    pub x: [f32; 2],
    /// z where the first step starts, and where the last one meets the floor above.
    pub foot: f32,
    pub top: f32,
    /// Rises, the last one onto the floor above included.
    pub steps: u32,
}

impl Block {
    /// Doors of a room plan that lead to the garden.
    pub fn garden_doors(&self) -> impl Iterator<Item = &PlanDoor> {
        let [w, d] = self.size.map(|s| s / 2.0 - 0.01);
        self.plan.first().into_iter().flat_map(move |storey| {
            storey.doors.iter().filter(move |door| {
                let room = storey.rooms.iter().find(|r| r.id == door.room);
                room.is_some_and(|r| match door.side {
                    Side::West => r.area[0] <= -w,
                    Side::North => r.area[1] <= -d,
                    Side::East => r.area[2] >= w,
                    Side::South => r.area[3] >= d,
                })
            })
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Z,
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
    /// Below this is bedrock. The moles dig 1.9 m deep. Every metre more makes a fight load about
    /// 8 ms longer, because the soil is made of small cells.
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
