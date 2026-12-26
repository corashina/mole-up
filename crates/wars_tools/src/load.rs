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
    /// Full of paint. It breaks nothing.
    Balloon,
    /// From a hail cloud.
    Hailstone,
    /// From the vacuum cleaner.
    Furniture(Parcel),
}

/// How much a side gets for stopping something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Small,
    Medium,
    Large,
}

/// Lighter furniture, such as a chair, does less, in kilograms.
const LIGHT: u8 = 30;

// Whoever adds something that flies answers all of these, so that every defence knows it.
impl Load {
    /// Whether a leaf blower or a net can catch it: less than 5 kg.
    #[must_use]
    pub fn is_light(self) -> bool {
        match self {
            Self::Rock
            | Self::Potato
            | Self::Gnome
            | Self::Shard
            | Self::Rocket
            | Self::TennisBall
            | Self::Balloon
            | Self::Hailstone => true,
            // The pan is heavier, but it flies flat and has a handle.
            Self::FryingPan => true,
            Self::Stone
            | Self::Piano
            | Self::Bathtub
            | Self::BowlingBall
            | Self::FlowerPot
            | Self::Mower
            | Self::Furniture(_) => false,
        }
    }

    /// Whether it runs along the ground once it is on the lawn.
    #[must_use]
    pub fn runs(self) -> bool {
        match self {
            Self::BowlingBall | Self::Mower => true,
            Self::Rock
            | Self::Stone
            | Self::Piano
            | Self::Bathtub
            | Self::Potato
            | Self::Gnome
            | Self::Shard
            | Self::FlowerPot
            | Self::FryingPan
            | Self::Rocket
            | Self::TennisBall
            | Self::Balloon
            | Self::Hailstone
            | Self::Furniture(_) => false,
        }
    }

    #[must_use]
    pub fn size(self) -> Size {
        match self {
            Self::Rock
            | Self::Potato
            | Self::Shard
            | Self::TennisBall
            | Self::Balloon
            | Self::Hailstone => Size::Small,
            Self::Stone
            | Self::Gnome
            | Self::BowlingBall
            | Self::FlowerPot
            | Self::FryingPan
            | Self::Rocket
            | Self::Mower
            | Self::Furniture(_) => Size::Medium,
            Self::Piano | Self::Bathtub => Size::Large,
        }
    }

    /// Whether it goes through a shield. `wars_sim` has the same number of kilograms.
    pub(crate) fn ploughs(self) -> bool {
        match self {
            Self::Piano | Self::Bathtub | Self::Mower => true,
            Self::Furniture(parcel) => parcel.kilograms > 80,
            _ => false,
        }
    }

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
            Self::TennisBall | Self::Balloon => 0.0,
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
            Self::TennisBall | Self::Balloon => 0,
            Self::Furniture(parcel) if parcel.kilograms < LIGHT => 2,
            Self::Furniture(_) => 3,
        }
    }
}
