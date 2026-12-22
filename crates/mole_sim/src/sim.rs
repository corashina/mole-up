use mole_levels::{House, Rules};
use rapier3d::math::{Pose, Vector};
use rapier3d::parry::shape::Voxels;

use crate::{
    Claws, Event, Intent, Mole, Piece, STEP, SimBuilder, Soil, Strain, collapse::Collapse,
    structure::Structure,
};

/// One level while it is played: the garden, the house and the mole.
pub struct Sim {
    soil: Soil,
    house: Collapse,
    mole: Mole,
    claws: Claws,
    events: Vec<Event>,
}

impl Sim {
    /// Builds a whole level at once. A large one takes a third of a second in a browser, so use
    /// [`SimBuilder`] there.
    ///
    /// # Panics
    /// If the house names a soil or material that `rules` does not have.
    /// `mole_levels::problems` finds that.
    #[must_use]
    pub fn new(house: &House, rules: &Rules) -> Self {
        let mut builder = SimBuilder::default();
        loop {
            if let Some(sim) = builder.step(house, rules) {
                return sim;
            }
        }
    }

    pub(crate) fn from_parts(soil: Soil, collapse: Collapse, house: &House, rules: &Rules) -> Self {
        let start = Vector::new(house.start[0], crate::mole::RADIUS, house.start[1]);
        Self {
            soil,
            house: collapse,
            mole: Mole::new(start),
            claws: Claws {
                speed: 1.0,
                hardness: 1,
                radius: rules.tunnel_radius,
            },
            events: Vec::new(),
        }
    }

    /// The house and the shape of the soil as they were at the start.
    pub(crate) fn into_start(self) -> (Structure, Voxels) {
        (self.house.structure, self.house.untouched)
    }

    /// Moves everything on by [`STEP`] seconds.
    pub fn step(&mut self, intent: &Intent) {
        self.events.clear();
        self.mole.dig(
            intent,
            &self.claws,
            &mut self.soil,
            &mut self.house,
            &mut self.events,
        );
        self.mole.walk(intent, &self.soil, &mut self.house);
        self.house.step(&self.soil, &mut self.events);
    }

    /// What happened in the last step.
    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn set_claws(&mut self, claws: Claws) {
        self.claws = claws;
    }

    /// Digs somewhere for one step, without the mole. The dog uses this, and so do tests.
    pub fn dig_at(&mut self, at: Vector, claws: &Claws) {
        let mut opened = Vec::new();
        self.soil.dig(at, claws, STEP, |cell| opened.push(cell));
        self.house.soil_opened(&self.soil, &opened, at);
    }

    #[must_use]
    pub fn mole(&self) -> &Mole {
        &self.mole
    }

    #[must_use]
    pub fn soil(&self) -> &Soil {
        &self.soil
    }

    /// Soil chunks that must be drawn again, at most `limit` of them.
    /// Everything is new at the start of a level.
    pub fn take_changed_chunks(&mut self, limit: usize) -> Vec<usize> {
        self.soil.take_changed(limit)
    }

    /// Share of the house that has come down, from 0 to 1. Footings do not count.
    #[must_use]
    pub fn damage_share(&self) -> f32 {
        self.house.damage_share
    }

    /// The place that is closest to breaking.
    #[must_use]
    pub fn strain(&self) -> Strain {
        self.house.strain
    }

    /// Everything the house is made of, in its finished state. The list never changes.
    #[must_use]
    pub fn pieces(&self) -> &[Piece] {
        &self.house.structure.pieces
    }

    /// Names of the materials, in the order that pieces and events use.
    pub fn materials(&self) -> impl Iterator<Item = &str> {
        self.house
            .structure
            .materials
            .iter()
            .map(|m| m.name.as_str())
    }

    /// Where a piece is now, for drawing the mesh from [`Piece::mesh`].
    #[must_use]
    pub fn piece_pose(&self, piece: usize) -> Pose {
        self.house.position(piece)
    }

    /// Like [`Sim::piece_pose`], but `blend` of the way from the step before to the last one.
    /// Use it with `FixedStep::blend`, so motion is smooth on screens faster than 60 Hz.
    #[must_use]
    pub fn piece_pose_between(&self, piece: usize, blend: f32) -> Pose {
        self.house.position_between(piece, blend)
    }

    /// How cracked a piece looks, from 0 to 1.
    #[must_use]
    pub fn piece_cracks(&self, piece: usize) -> f32 {
        self.house.cracks(piece)
    }

    /// Number of bodies that fall, roll or slide.
    #[must_use]
    pub fn moving_bodies(&self) -> usize {
        self.house.moving_bodies()
    }

    /// Whether neither soil nor house lies between two points.
    #[must_use]
    pub fn line_of_sight(&self, a: Vector, b: Vector) -> bool {
        self.soil.clear_between(a, b) && !self.house.blocks_sight(a, b)
    }

    /// Points where the house rests on soil. Digging below them brings it down.
    pub fn footings(&self) -> impl Iterator<Item = Vector> + '_ {
        self.pieces().iter().flat_map(|p| p.feet.iter().copied())
    }
}
