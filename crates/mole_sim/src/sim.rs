use mole_levels::{House, Rules, UtilityKind};
use rapier3d::math::{Pose, Vector};
use rapier3d::parry::shape::Voxels;

use crate::{
    Claws, Event, Flood, Intent, Mole, Piece, RoomState, STEP, SimBuilder, Soil, Strain, Utility,
    collapse::Collapse, hazards::Hazards, sand::Sand, structure::Structure,
};

/// A charge pushes the mole away with this speed at most, for each unit of power, and within this
/// many times the size of its hole. It never hurts.
const MOLE_PUSH: f32 = 5.0;
const MOLE_PUSH_REACH: f32 = 2.5;

/// One level while it is played: the garden, the house and the mole.
pub struct Sim {
    soil: Soil,
    house: Collapse,
    mole: Mole,
    claws: Claws,
    hazards: Hazards,
    sand: Sand,
    /// Charges that go off in the next step: where, size of the hole and power.
    charges: Vec<(Vector, f32, f32)>,
    /// What lands in the next step: where, which way it flies and its energy.
    hits: Vec<(Vector, Vector, f32)>,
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
            hazards: Hazards::new(house, rules),
            sand: Sand::default(),
            charges: Vec::new(),
            hits: Vec::new(),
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
        for (at, radius, power) in std::mem::take(&mut self.charges) {
            self.go_off(at, radius, power);
        }
        for (at, direction, energy) in std::mem::take(&mut self.hits) {
            self.house
                .hit(&self.soil, at, direction, energy, &mut self.events);
        }
        self.mole.dig(
            intent,
            &self.claws,
            &mut self.soil,
            &mut self.house,
            &mut self.events,
        );
        self.hazards.scratch(&mut self.events);
        let intent = self.wade(intent);
        self.mole.walk(&intent, &self.soil, &mut self.house);
        if self.hazards.step(&mut self.soil, &mut self.events) {
            self.house.soil_softened(&self.soil);
        }
        self.sand.step(
            &mut self.soil,
            &mut self.house,
            self.mole.position,
            &mut self.events,
        );
        self.house.step(&self.soil, &mut self.events);
    }

    fn go_off(&mut self, at: Vector, radius: f32, power: f32) {
        self.events.push(Event::Exploded { at, radius, power });
        let mut opened = Vec::new();
        self.soil.blast(at, radius, |cell| opened.push(cell));
        self.house.soil_opened(&self.soil, &opened, at);
        self.house
            .blast(&self.soil, at, radius, power, &mut self.events);
        self.hazards.strike(at, radius, &mut self.events);
        let away = self.mole.position - at;
        let near = 1.0 - away.length() / (radius * MOLE_PUSH_REACH);
        if near > 0.0 {
            self.mole.velocity += away.normalize_or(Vector::Y) * near * power * MOLE_PUSH;
        }
    }

    /// Slows the mole down where it wades through water.
    fn wade(&self, intent: &Intent) -> Intent {
        let pace = self.hazards.pace(self.mole.position);
        if pace >= 1.0 {
            return *intent;
        }
        let pace = pace / libm::hypotf(intent.forward, intent.right).max(1.0);
        Intent {
            forward: intent.forward * pace,
            right: intent.right * pace,
            ..*intent
        }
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

    /// Sets off a charge at the start of the next step, which also reports what it did. `radius`
    /// is the size of the hole in metres, and `power` is 1 for the first charge in the shop.
    pub fn explode(&mut self, at: Vector, radius: f32, power: f32) {
        self.charges.push((at, radius, power));
    }

    /// Something with this energy in joules lands on the house at the start of the next step, which
    /// also reports what it did. It makes a hole and pushes what it breaks along `direction`. A thrown
    /// rock has about 500 J.
    pub fn hit(&mut self, at: Vector, direction: Vector, energy: f32) {
        self.hits.push((at, direction, energy));
    }

    /// Lets water into the ground, as a burst pipe does. The gardener's hose can use this.
    pub fn flood(&mut self, at: Vector, radius: f32, seconds: f32) {
        self.hazards.flood(at, radius, seconds, None);
    }

    /// Pipes and cables, in the order of the level file.
    #[must_use]
    pub fn utilities(&self) -> &[Utility] {
        self.hazards.utilities()
    }

    /// The closest unbroken pipe or cable, and the point on it that is closest.
    #[must_use]
    pub fn nearest_utility(&self, kind: UtilityKind, from: Vector) -> Option<(usize, Vector)> {
        self.hazards.nearest(kind, from)
    }

    /// Water in the ground, for drawing and for the guards.
    #[must_use]
    pub fn floods(&self) -> &[Flood] {
        self.hazards.floods()
    }

    /// Seconds until the lights come back on. 0 while there is power.
    #[must_use]
    pub fn blackout(&self) -> f32 {
        self.hazards.blackout()
    }

    /// Multiplies how far guards see. 1 is normal, and a blackout lowers it.
    #[must_use]
    pub fn guard_sight(&self) -> f32 {
        self.hazards.guard_sight()
    }

    /// Whether the pest controller's scanner is without power.
    #[must_use]
    pub fn scanner_off(&self) -> bool {
        self.hazards.scanner_off()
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

    /// Every room, in the order that pieces and events use.
    #[must_use]
    pub fn rooms(&self) -> &[RoomState] {
        &self.house.rooms
    }

    /// The room that a point is in, as an index in [`Sim::rooms`]. Fallen rooms count too.
    #[must_use]
    pub fn room_at(&self, at: Vector) -> Option<usize> {
        self.house.room_at(at)
    }

    /// Puts a post under a room, which holds it up as long as something solid is below the post.
    /// Returns false if the room has fallen or nothing is there.
    pub fn prop(&mut self, room: usize, at: Vector) -> bool {
        self.house.prop(&self.soil, room, at)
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
