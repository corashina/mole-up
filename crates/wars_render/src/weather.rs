//! Rain, snow and the storms that somebody orders.

/// A storm over one house.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storm {
    /// The lawn below the middle of the cloud.
    pub at: [f32; 3],
    /// How far the cloud has gathered, from 0 to 1.
    pub cloud: f32,
    /// How hard it rains below it, from 0 to 1.
    pub rain: f32,
    /// Where the last bolt struck, and the seconds since then.
    pub bolt: Option<([f32; 3], f32)>,
    /// Where the foot of the tornado is, and how much of it there is, from 0 to 1.
    pub tornado: Option<([f32; 3], f32)>,
}
