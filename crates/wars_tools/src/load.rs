use wars_core::Parcel;

/// Something that a tool sends through the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    Rock,
    /// The heavy stone of the catapult.
    Stone,
    Piano,
    Bathtub,
    /// From the cannon.
    Potato,
    Gnome,
    /// A part of a broken gnome.
    Shard,
    BowlingBall,
    /// From the slingshot.
    FlowerPot,
    FryingPan,
    Rocket,
    Mower,
    TennisBall,
    /// From a hail cloud.
    Hailstone,
    /// From the vacuum cleaner.
    Furniture(Parcel),
}

/// Lighter furniture, such as a chair, does less, in kilograms.
const LIGHT: u8 = 30;

impl Load {
    /// Within this distance of the place where it lands, it breaks machines and knocks people
    /// over, in metres.
    #[must_use]
    pub fn reach(self) -> f32 {
        match self {
            Self::Rock | Self::Gnome | Self::BowlingBall | Self::Rocket => 1.2,
            Self::Shard => 0.5,
            Self::FryingPan | Self::Hailstone => 1.0,
            Self::Mower => 1.3,
            Self::FlowerPot => 1.5,
            Self::Stone => 1.8,
            Self::Piano | Self::Bathtub => 3.0,
            Self::Potato => 1.2,
            Self::TennisBall => 0.0,
            Self::Furniture(parcel) if parcel.kilograms < LIGHT => 1.2,
            Self::Furniture(_) => 1.8,
        }
    }

    /// What a machine loses when it is hit. A whole one has [`crate::Catapult::HEALTH`].
    #[must_use]
    pub fn harm(self) -> u32 {
        match self {
            Self::Shard => 0,
            Self::Rock | Self::Gnome | Self::FryingPan | Self::Rocket | Self::Hailstone => 1,
            Self::BowlingBall | Self::FlowerPot => 2,
            Self::Stone | Self::Mower => 3,
            Self::Piano | Self::Bathtub => 4,
            Self::Potato => 2,
            Self::TennisBall => 0,
            Self::Furniture(parcel) if parcel.kilograms < LIGHT => 2,
            Self::Furniture(_) => 3,
        }
    }
}
