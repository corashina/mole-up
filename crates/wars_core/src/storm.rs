/// Bad weather that somebody orders over the other house. The sky itself never changes.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum StormKind {
    /// A funnel that walks through the house from one side to the other.
    Tornado,
    /// Rain that makes walls soft, and lightning that likes metal.
    Thunder,
    /// Balls of ice.
    Hail,
    /// A wide ring of wind around a calm middle.
    Cyclone,
}

impl StormKind {
    pub const ALL: [Self; 4] = [Self::Tornado, Self::Thunder, Self::Hail, Self::Cyclone];

    /// Metres from the middle of the cyclone to where its wind begins, and to where it ends.
    pub const RING: [f32; 2] = [2.4, 6.0];
}
