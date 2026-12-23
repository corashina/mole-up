use glam::Vec3;
use mole_core::Owner;

use crate::Item;

/// A box that things fly against. [`crate::Tools::solids`] gives each one a number. The caller
/// hands them to the simulation, and tells [`crate::Tools::bumped`] what bounced off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    /// The tool that it belongs to.
    pub item: Item,
    /// Things that this person sends fly past it.
    pub owner: Owner,
    /// The middle of the box.
    pub at: Vec3,
    /// Half the width, height and length.
    pub half: Vec3,
    /// Turn to the right, in radians.
    pub yaw: f32,
}
