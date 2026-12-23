//! What a person can take into a fight.

/// Something to attack with. Rocks are always there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Rocks,
    Catapult,
    Phone,
    Gnomes,
    BowlingBall,
    FryingPan,
    Slingshot,
    Fireworks,
    Mower,
    Hose,
    LeafBlower,
}
