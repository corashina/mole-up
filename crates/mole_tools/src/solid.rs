use glam::Vec3;
use mole_core::Owner;

/// A box that things fly against. The caller hands it to the simulation, and tells
/// [`crate::Tools::bumped`] what bounced off it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    /// Belongs to the same thing for as long as that is there.
    pub id: u32,
    /// Things that this person sends fly past it.
    pub owner: Owner,
    /// The middle of the box.
    pub at: Vec3,
    /// Half the width, height and length.
    pub half: Vec3,
    /// Turn to the right, in radians.
    pub yaw: f32,
}
