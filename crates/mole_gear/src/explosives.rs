//! Charges: plant one, get away, bang.

use crate::balance::ExplosivesLevel;
use crate::geometry::Position;

/// A charge going off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blast {
    /// Where.
    pub position: Position,
    /// Size of the hole.
    pub radius_m: f32,
    /// Push on nearby pieces, where 1.0 is the level 1 charge.
    pub power: f32,
}

/// A planted charge that is still ticking.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Charge {
    /// Where it sits.
    pub position: Position,
    /// Time until the bang.
    pub fuse_left_s: f32,
}

/// The explosives during one attempt at a house.
#[derive(Debug, Clone)]
pub struct Explosives {
    level: ExplosivesLevel,
    charges_left: u8,
    planted: Vec<Charge>,
}

impl Explosives {
    pub(crate) fn new(level: ExplosivesLevel) -> Self {
        Self {
            charges_left: level.charges,
            level,
            planted: Vec::new(),
        }
    }

    /// Stats of the owned level.
    pub fn level(&self) -> &ExplosivesLevel {
        &self.level
    }

    /// Charges the mole still carries.
    pub fn charges_left(&self) -> u8 {
        self.charges_left
    }

    /// Charges that are still ticking.
    pub fn planted(&self) -> &[Charge] {
        &self.planted
    }

    /// Plants a charge. Returns false when none are left.
    pub(crate) fn plant(&mut self, position: Position) -> bool {
        let Some(left) = self.charges_left.checked_sub(1) else {
            return false;
        };
        self.charges_left = left;
        self.planted.push(Charge {
            position,
            fuse_left_s: self.level.fuse_s,
        });
        true
    }

    /// Burns the fuses down and reports each bang.
    pub(crate) fn update(&mut self, dt: f32, mut bang: impl FnMut(Blast)) {
        let level = &self.level;
        self.planted.retain_mut(|charge| {
            charge.fuse_left_s -= dt;
            if charge.fuse_left_s > 0.0 {
                return true;
            }
            bang(Blast {
                position: charge.position,
                radius_m: level.blast_radius_m,
                power: level.power,
            });
            false
        });
    }
}
