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
}

impl Load {
    /// Within this distance of the place where it lands, it breaks machines and knocks people
    /// over, in metres.
    #[must_use]
    pub fn reach(self) -> f32 {
        match self {
            Self::Rock => 1.2,
            Self::Stone => 1.8,
            Self::Piano | Self::Bathtub => 3.0,
            Self::Potato => 1.2,
        }
    }

    /// What a machine loses when it is hit. A whole one has [`crate::Catapult::HEALTH`].
    #[must_use]
    pub fn harm(self) -> u32 {
        match self {
            Self::Rock => 1,
            Self::Stone => 3,
            Self::Piano | Self::Bathtub => 4,
            Self::Potato => 2,
        }
    }
}
