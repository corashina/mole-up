/// A piece of furniture as something to carry and throw.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Parcel {
    /// Its number in the simulation.
    pub object: u16,
    /// Of a ball about as large, in centimetres.
    pub radius: u8,
    pub kilograms: u8,
}
