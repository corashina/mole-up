/// Something that goes off: in the air, at a wall, or inside a house. Each weapon has its own, so
/// that a player knows from the picture and the sound what hit them.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BurstKind {
    /// A gnome comes apart in the air. It only lets the little ones out.
    Pop,
    /// A little gnome with a lit fuse.
    LittleGnome,
    /// The bowling ball goes off where it has rolled to.
    Strike,
    /// The frying pan rings like a bell. Glass does not like that.
    Gong,
    /// The flower pot, full of pollen.
    Pollen,
    /// A stone of the catapult shakes the whole wall.
    Thud,
    /// A piano plays its last chord.
    Chord,
    /// A bathtub full of water.
    Splash,
    /// A rotten potato.
    Stink,
    /// A rocket of the fireworks.
    Stars,
    /// The mower's engine has had enough.
    Backfire,
    /// Too much washing powder.
    Foam,
    /// The magnet lets its lightning go.
    Lightning,
    /// The bag of the vacuum cleaner bursts at whatever it has shot.
    Dust,
    /// A balloon full of paint. It breaks nothing.
    Paint,
}

/// What a [`BurstKind`] does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    /// Joules that break the house, from the closest pieces outwards.
    pub energy: f32,
    /// How far it cracks walls and throws people and rubble, in metres.
    pub reach: f32,
    /// How badly it cracks the walls that stay, from 0 to 1.
    pub cracks: f32,
    /// How hard it throws. 1 is a piano that lands beside somebody. 0 throws nobody.
    pub power: f32,
    /// What a machine within reach loses.
    pub harm: u32,
}

impl BurstKind {
    pub const ALL: [Self; 15] = [
        Self::Pop,
        Self::LittleGnome,
        Self::Strike,
        Self::Gong,
        Self::Pollen,
        Self::Thud,
        Self::Chord,
        Self::Splash,
        Self::Stink,
        Self::Stars,
        Self::Backfire,
        Self::Foam,
        Self::Lightning,
        Self::Dust,
        Self::Paint,
    ];

    #[must_use]
    pub fn blast(self) -> Blast {
        let [energy, reach, cracks, power] = match self {
            Self::Pop | Self::Paint => [0.0, 0.0, 0.0, 0.0],
            Self::LittleGnome => [1_200.0, 1.4, 0.2, 0.4],
            Self::Strike => [20_000.0, 3.0, 0.23, 1.2],
            Self::Gong => [7_000.0, 2.6, 0.25, 0.5],
            Self::Pollen => [16_000.0, 2.4, 0.2, 0.4],
            Self::Thud => [13_000.0, 2.8, 0.25, 0.8],
            Self::Chord => [38_000.0, 3.6, 0.3, 1.0],
            Self::Splash => [34_000.0, 3.6, 0.25, 1.0],
            Self::Stink => [6_000.0, 1.4, 0.15, 0.3],
            Self::Stars => [2_600.0, 1.6, 0.2, 0.5],
            Self::Backfire => [18_000.0, 2.8, 0.3, 1.0],
            Self::Foam => [17_000.0, 2.6, 0.3, 0.5],
            Self::Lightning => [20_000.0, 2.8, 0.3, 0.7],
            Self::Dust => [14_000.0, 2.4, 0.15, 0.6],
        };
        // What flies does its harm where it lands. This is on top of it.
        let harm = match self {
            Self::LittleGnome => 1,
            Self::Lightning => 2,
            Self::Strike | Self::Backfire => 3,
            _ => 0,
        };
        Blast {
            energy,
            reach,
            cracks,
            power,
            harm,
        }
    }
}
