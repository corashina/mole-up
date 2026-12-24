use rapier3d::math::{Pose, Rotation, Vector};
use rapier3d::parry::shape::Voxels;
use wars_core::Owner;
use wars_levels::{House, Plot, Rules};

use crate::{
    Board, Event, Flood, Flying, Furniture, Hole, Intent, Missile, MissileKind, Parcel, Person,
    Piece, RoomState, STEP, SimBuilder, Soil, Solid, Strain, Strike, collapse::Collapse,
    flood::Floods, missile, person, solid::Solids, structure::Structure,
};

/// Seconds on the ground after a hit, and seconds after that in which nothing knocks you over.
const DOWN: f32 = 3.0;
const SAFE: f32 = 3.0;
/// Explosions knock people over within this many times the size of their hole.
const SHOCK_REACH: f32 = 2.5;
/// A [`Strike`] breaks what is this close to its place, in metres.
const TOUCH: f32 = 0.35;
/// Half the width of the leaf blower's wind, as the cosine of an angle. Close by it is wider.
const WIND: f32 = 0.85;
const CLOSE: f32 = 1.2;
/// How far you reach for a door, and how thick your reach is, in metres.
const DOOR_REACH: f32 = 1.9;
const HAND: f32 = 0.12;

/// What a straight look meets first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    pub at: Vector,
    /// Out of the wall or the ground.
    pub normal: Vector,
    /// Whose house it is. `None` for the ground.
    pub owner: Option<Owner>,
}

/// How long somebody still sits on the ground, and is safe after that.
#[derive(Clone, Copy, Debug, Default)]
struct Knock {
    down: f32,
    safe: f32,
}

/// One fight: two houses, their gardens, you, and everything that flies.
pub struct Sim {
    soil: Soil,
    pub(crate) house: Collapse,
    solids: Solids,
    /// Doors that somebody opens or closes in the next step.
    handles: Vec<usize>,
    /// Where you begin, and where you come back to.
    start: Vector,
    person: Person,
    /// Where the neighbour stands. Another part of the game walks them.
    neighbour: Option<Vector>,
    knocks: [Knock; 2],
    launched: Vec<Missile>,
    flying: Vec<Flying>,
    strikes: Vec<Strike>,
    swings: Vec<(Vector, Vector, f32)>,
    knocked: [bool; 2],
    /// Leaf blowers of the next step: whose, from where, which way and how far.
    winds: Vec<(Owner, Vector, Vector, f32)>,
    next_id: u32,
    boards: Vec<Board>,
    /// Straight parts of the beams of the next step.
    beams: Vec<(Vector, Vector)>,
    floods: Floods,
    /// Explosions of the next step: where, size of the hole and power.
    charges: Vec<(Vector, f32, f32)>,
    events: Vec<Event>,
}

impl Sim {
    /// Builds a whole fight at once, from your house and the neighbour's. A large one takes a third
    /// of a second in a browser, so use [`SimBuilder`] there.
    ///
    /// # Panics
    /// If a house names a material that `rules` does not have. `wars_levels::problems` finds that.
    #[must_use]
    pub fn new(houses: [&House; 2], rules: &Rules) -> Self {
        let mut builder = SimBuilder::default();
        loop {
            if let Some(sim) = builder.step(houses, rules) {
                return sim;
            }
        }
    }

    pub(crate) fn from_parts(soil: Soil, collapse: Collapse, plot: &Plot) -> Self {
        let [x, z] = plot.start(Owner::You);
        Self {
            soil,
            house: collapse,
            solids: Solids::default(),
            handles: Vec::new(),
            start: Vector::new(x, 0.0, z),
            person: Person::new(Vector::new(x, 0.0, z)),
            neighbour: None,
            knocks: [Knock::default(); 2],
            launched: Vec::new(),
            flying: Vec::new(),
            strikes: Vec::new(),
            swings: Vec::new(),
            knocked: [false; 2],
            winds: Vec::new(),
            next_id: 0,
            boards: Vec::new(),
            beams: Vec::new(),
            floods: Floods::default(),
            charges: Vec::new(),
            events: Vec::new(),
        }
    }

    /// The houses and the shape of the soil as they were at the start.
    pub(crate) fn into_start(self) -> (Structure, Voxels) {
        (self.house.structure, self.house.untouched)
    }

    /// Moves everything on by [`STEP`] seconds.
    pub fn step(&mut self, intent: &Intent) {
        self.events.clear();
        for (at, radius, power) in std::mem::take(&mut self.charges) {
            self.go_off(at, radius, power);
        }
        for knock in &mut self.knocks {
            // Safety only starts to run out once they are up again.
            if knock.down > 0.0 {
                knock.down = (knock.down - STEP).max(0.0);
            } else {
                knock.safe = (knock.safe - STEP).max(0.0);
            }
        }
        let down = self.down(Owner::You) > 0.0;
        for door in std::mem::take(&mut self.handles) {
            self.house
                .use_door(door, self.person.feet, &mut self.events);
        }
        self.house.swing_doors(self.person.feet);
        let hit = self
            .person
            .walk(intent, down, &self.soil, &mut self.house, &self.solids);
        if hit {
            self.sit_down(Owner::You);
        }
        for owner in Owner::BOTH {
            if std::mem::take(&mut self.knocked[owner.index()]) {
                self.sit_down(owner);
            }
        }
        for blow in std::mem::take(&mut self.strikes) {
            let piece = self.house.touching(blow.at, TOUCH);
            missile::strike(&blow, piece, &mut self.house, &mut self.events);
        }
        for (at, direction, energy) in std::mem::take(&mut self.swings) {
            self.hit(at, direction, energy);
        }
        for (owner, from, direction, reach) in std::mem::take(&mut self.winds) {
            self.blow_back(owner, from, direction, reach);
        }
        self.fly();
        self.shine();
        if self.floods.step(&mut self.soil) {
            self.house.soil_softened(&self.soil);
        }
        self.house.step(&self.soil, &mut self.events);
    }

    fn fly(&mut self) {
        for missile in std::mem::take(&mut self.launched) {
            self.events.push(Event::Threw {
                kind: missile.kind,
                owner: missile.owner,
                at: missile.at,
            });
            self.flying.push(Flying::new(self.next_id, missile));
            self.next_id += 1;
        }
        let people = [Some(self.person.feet), self.neighbour];
        let mut flying = std::mem::take(&mut self.flying);
        for one in &mut flying {
            let hit = one.step(
                people,
                &self.boards,
                &self.soil,
                &mut self.house,
                &mut self.events,
            );
            if let Some(owner) = hit {
                self.sit_down(owner);
            }
        }
        let shards: Vec<Missile> = flying.iter().flat_map(Flying::shards).collect();
        for one in &flying {
            if let MissileKind::Furniture(parcel) = one.missile.kind {
                let object = usize::from(parcel.object);
                self.house
                    .hold_furniture(object, one.missile.at, one.rotation());
                if one.is_over() {
                    self.house.drop_furniture(object, one.missile.velocity);
                }
            }
        }
        flying.retain(|one| !one.is_over());
        for shard in shards {
            flying.push(Flying::new(self.next_id, shard));
            self.next_id += 1;
        }
        self.flying = flying;
    }

    fn shine(&mut self) {
        for (from, to) in std::mem::take(&mut self.beams) {
            for owner in Owner::BOTH {
                let feet = self.feet(owner);
                if feet.is_some_and(|feet| person::on_line(feet, from, to)) {
                    self.sit_down(owner);
                }
            }
            let direction = (to - from).normalize_or_zero();
            self.house.burn(to, direction, &mut self.events);
        }
    }

    fn blow_back(&mut self, owner: Owner, from: Vector, direction: Vector, reach: f32) {
        for one in &mut self.flying {
            let Missile { kind, at, .. } = one.missile;
            let way = at - from;
            let far = way.length();
            let caught = far < reach && (way.dot(direction) > far * WIND || far < CLOSE);
            if caught && kind.is_light() && one.missile.owner != owner && one.lies.is_none() {
                one.blow(owner, direction);
                self.events.push(Event::BlownBack { kind, owner, at });
            }
        }
    }

    fn go_off(&mut self, at: Vector, radius: f32, power: f32) {
        self.events.push(Event::Exploded { at, radius, power });
        self.dig_at(at, radius);
        self.house
            .blast(&self.soil, at, radius, power, &mut self.events);
        for owner in Owner::BOTH {
            let feet = self.feet(owner);
            if feet.is_some_and(|feet| feet.distance(at) < radius * SHOCK_REACH) {
                self.sit_down(owner);
            }
        }
    }

    fn feet(&self, owner: Owner) -> Option<Vector> {
        match owner {
            Owner::You => Some(self.person.feet),
            Owner::Neighbour => self.neighbour,
        }
    }

    /// Knocks somebody over at the start of the next step, unless they sit already or are still
    /// safe. This is for things that find their own way.
    pub fn knock_over(&mut self, owner: Owner) {
        self.knocked[owner.index()] = true;
    }

    fn sit_down(&mut self, owner: Owner) {
        let knock = &mut self.knocks[owner.index()];
        if knock.down > 0.0 || knock.safe > 0.0 {
            return;
        }
        *knock = Knock {
            down: DOWN,
            safe: SAFE,
        };
        let at = self.feet(owner).unwrap_or_default();
        self.events.push(Event::KnockedOver { owner, at });
    }

    /// What happened in the last step.
    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    #[must_use]
    pub fn person(&self) -> &Person {
        &self.person
    }

    /// Puts you back where you began, for a player who is stuck. Not while you sit on the ground.
    /// Returns whether it did.
    pub fn go_home(&mut self) -> bool {
        let stands = self.down(Owner::You) <= 0.0;
        if stands {
            self.person = Person::new(self.start);
        }
        stands
    }

    /// Puts you somewhere else before a fight. [`Sim::go_home`] still leads to the front garden.
    pub fn stand_at(&mut self, feet: Vector) {
        self.person = Person::new(feet);
    }

    /// Says where the neighbour stands, so that things can hit them. `None` if nobody is there.
    pub fn set_neighbour(&mut self, feet: Option<Vector>) {
        self.neighbour = feet;
    }

    /// Seconds that somebody still sits on the ground after a hit. 0 while they stand.
    #[must_use]
    pub fn down(&self, owner: Owner) -> f32 {
        self.knocks[owner.index()].down
    }

    /// Seconds in which nothing knocks somebody over, counted from when they are up again.
    #[must_use]
    pub fn safe(&self, owner: Owner) -> f32 {
        self.knocks[owner.index()].safe
    }

    /// Sends something on its way at the start of the next step.
    pub fn launch(&mut self, missile: Missile) {
        self.launched.push(missile);
    }

    /// Says which shields stand in the gardens from now on.
    pub fn set_boards(&mut self, boards: impl IntoIterator<Item = Board>) {
        self.boards.clear();
        self.boards.extend(boards);
    }

    /// Lets a laser burn at `to` in the next step. It came straight from `from`, and makes people
    /// on its way sit down. Call it in every step for as long as the beam is on.
    pub fn burn(&mut self, from: Vector, to: Vector) {
        self.beams.push((from, to));
    }

    /// Breaks what something runs into that finds its own way, at the start of the next step.
    pub fn strike(&mut self, blow: Strike) {
        self.strikes.push(blow);
    }

    /// Makes the walls around a point soft for some seconds, so that hits break more of them.
    pub fn soak(&mut self, at: Vector, radius: f32, seconds: f32) {
        self.house.soak(at, radius, seconds);
    }

    /// Seconds until a piece is dry again, for drawing.
    #[must_use]
    pub fn piece_wet(&self, piece: usize) -> f32 {
        self.house.wet(piece)
    }

    /// In the next step, the leaf blower of `owner` sends back light things of the other side that
    /// are in its wind. `direction` has length 1.
    pub fn blow(&mut self, owner: Owner, from: Vector, direction: Vector, reach: f32) {
        self.winds.push((owner, from, direction, reach));
    }

    /// Everything that flies, or lies where it came down for a moment.
    #[must_use]
    pub fn flying(&self) -> &[Flying] {
        &self.flying
    }

    /// Does what [`Sim::hit`] does in the next step, which then also reports it.
    pub fn swing(&mut self, at: Vector, direction: Vector, energy: f32) {
        self.swings.push((at, direction, energy));
    }

    /// Breaks a house where something hits it, as [`Missile`]s do. `energy` is in joules. Returns
    /// whether the piece came loose.
    pub fn hit(&mut self, at: Vector, direction: Vector, energy: f32) -> bool {
        self.house.hit(at, direction, energy, &mut self.events)
    }

    /// Takes the soil out of a ball. The moles use this, and so do tests.
    pub fn dig_at(&mut self, at: Vector, radius: f32) {
        let mut opened = Vec::new();
        self.soil.dig(at, radius, |cell| opened.push(cell));
        self.house.soil_opened(&self.soil, &opened, at);
    }

    /// Sets off an explosion at the start of the next step, which also reports what it did.
    /// `radius` is the size of the hole in metres, and `power` is 1 for a small charge.
    pub fn explode(&mut self, at: Vector, radius: f32, power: f32) {
        self.charges.push((at, radius, power));
    }

    /// Lets water into the ground, which turns it to mud.
    pub fn flood(&mut self, at: Vector, radius: f32, seconds: f32) {
        self.floods.start(at, radius, seconds);
    }

    /// Turns the soil in a ball to mud at once.
    pub fn turn_to_mud(&mut self, at: Vector, radius: f32) {
        if self.soil.soak(at, radius) {
            self.house.soil_softened(&self.soil);
        }
        // More water on old mud counts too.
        self.house.puddle(at, radius);
    }

    /// Water in the ground, for drawing.
    #[must_use]
    pub fn floods(&self) -> &[Flood] {
        &self.floods.all
    }

    #[must_use]
    pub fn soil(&self) -> &Soil {
        &self.soil
    }

    /// Soil chunks that must be drawn again, at most `limit` of them.
    /// Everything is new at the start of a fight.
    pub fn take_changed_chunks(&mut self, limit: usize) -> Vec<usize> {
        self.soil.take_changed(limit)
    }

    /// Share of a house that has come down, from 0 to 1. Footings do not count.
    #[must_use]
    pub fn damage_share(&self, owner: Owner) -> f32 {
        self.house.damage_share[owner.index()]
    }

    /// Puts large furniture into both houses, once and before the first step.
    pub fn furnish(&mut self, all: &[Furniture]) {
        self.house.furnish(all);
    }

    /// Puts things into the houses and gardens that only people run into, once and before the first
    /// step.
    pub fn stand(&mut self, all: &[Solid]) {
        self.solids.add(all, &self.house);
    }

    /// Says which machines stand in the way of people from now on.
    pub fn set_machines(&mut self, all: impl IntoIterator<Item = Solid>) {
        self.solids.machines.clear();
        self.solids.machines.extend(all);
    }

    /// The door of your house that you can reach along your look, and whether it is open.
    #[must_use]
    pub fn door_ahead(&self, look: Vector) -> Option<(usize, bool)> {
        let wall = self
            .house
            .sweep(self.person.eye(), look * DOOR_REACH, HAND)?;
        let door = self.house.door_of(wall.piece)?;
        let yours = self.pieces()[wall.piece].owner == Owner::You;
        yours.then(|| (door, self.house.door_is_open(door)))
    }

    /// The doors of a house, for [`Sim::use_door`].
    pub fn doors(&self, owner: Owner) -> impl Iterator<Item = usize> + '_ {
        self.house.doors_of(owner)
    }

    /// Opens or closes a door in the next step.
    pub fn use_door(&mut self, door: usize) {
        self.handles.push(door);
    }

    /// Where somebody ends up who tries to walk from one place straight to another one close by.
    pub fn try_step(&mut self, from: Vector, to: Vector) -> Vector {
        let mut person = Person::new(from);
        person.go(to, &self.soil, &mut self.house, &self.solids);
        person.feet
    }

    /// The furniture as it stood at the start, in the order of [`Sim::furnish`].
    pub fn furniture(&self) -> impl ExactSizeIterator<Item = Furniture> + '_ {
        self.house.furniture()
    }

    /// Where the middle of an object is now.
    #[must_use]
    pub fn furniture_pose(&self, object: usize) -> Pose {
        self.house.furniture_pose(object)
    }

    /// Like [`Sim::furniture_pose`], but on the way between two steps as in
    /// [`Sim::piece_pose_between`].
    #[must_use]
    pub fn furniture_pose_between(&self, object: usize, blend: f32) -> Pose {
        self.house.furniture_pose_between(object, blend)
    }

    /// Every room of both houses, in the order that pieces and events use.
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

    /// Whether [`Sim::prop`] would put a post here.
    #[must_use]
    pub fn can_prop(&self, room: usize, at: Vector) -> bool {
        self.house.can_prop(&self.soil, room, at)
    }

    /// The place that is closest to breaking.
    #[must_use]
    pub fn strain(&self) -> Strain {
        self.house.strain
    }

    /// Everything the houses are made of, in their finished state. The list never changes.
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

    /// Where a piece is now, for drawing the mesh of its [`crate::Slab`].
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

    /// How large a piece is now, as a share of its full size. Fallen pieces crumble, and the mesh of
    /// the [`crate::Slab`] shrinks around its middle.
    #[must_use]
    pub fn piece_size(&self, piece: usize) -> f32 {
        self.house.size(piece)
    }

    /// Whether a piece is still where it was built.
    #[must_use]
    pub fn piece_stands(&self, piece: usize) -> bool {
        self.house.standing(piece)
    }

    /// How cracked a piece looks, from 0 to 1.
    #[must_use]
    pub fn piece_cracks(&self, piece: usize) -> f32 {
        self.house.cracks(piece)
    }

    /// Gaps in both houses that planks can close. This looks at the whole house, so ask a few times
    /// a second and not in every step.
    #[must_use]
    pub fn holes(&self) -> Vec<Hole> {
        self.house.holes()
    }

    /// Closes the hole with this [`Hole::id`]. The damage stays as it is. Returns false when that
    /// hole is not there any more.
    pub fn patch(&mut self, hole: usize) -> bool {
        self.house.patch(hole)
    }

    /// Whether a piece was lost and planks stand in its place now. Draw it as planks.
    #[must_use]
    pub fn piece_patched(&self, piece: usize) -> bool {
        self.house.patched(piece)
    }

    /// The piece of furniture whose middle is closest to a place, up to `reach` metres away. Walls do
    /// not matter, and neither does what somebody holds or throws.
    #[must_use]
    pub fn furniture_near(&self, at: Vector, reach: f32) -> Option<usize> {
        self.house.furniture_near(at, reach)
    }

    /// Where a piece of furniture is now, as something to throw.
    /// `None` if it is broken.
    #[must_use]
    pub fn parcel(&self, object: usize) -> Option<(Parcel, Vector)> {
        let furniture = self.furniture().nth(object)?;
        if self.house.furniture_broken(object) {
            return None;
        }
        let half = furniture.half;
        let radius = libm::cbrtf(half.x * half.y * half.z) * 100.0;
        let parcel = Parcel {
            object: u16::try_from(object).ok()?,
            radius: radius.clamp(15.0, 70.0) as u8,
            kilograms: furniture.mass.clamp(1.0, 250.0) as u8,
            flat: (furniture.flat() * 100.0).clamp(2.0, 120.0) as u8,
        };
        Some((parcel, self.furniture_pose(object).translation))
    }

    /// The piece of furniture that a straight look meets first, up to `reach` metres away, if somebody
    /// could take it. `direction` has length 1. Walls hide what is behind them.
    #[must_use]
    pub fn furniture_ahead(&self, from: Vector, direction: Vector, reach: f32) -> Option<usize> {
        /// Pictures and lamps are partly inside their wall or ceiling, in metres.
        const IN_WALL: f32 = 0.15;
        let (object, far) = self.house.furniture_ahead(from, direction, reach)?;
        let hidden = self.look_at(from, direction, (far - IN_WALL).max(0.01));
        hidden.is_none().then_some(object)
    }

    /// Whether somebody could take a piece of furniture: it is whole, and nobody holds or throws it.
    #[must_use]
    pub fn furniture_usable(&self, object: usize) -> bool {
        self.house.usable(object)
    }

    /// Whether a piece of furniture broke, so that nobody can use it any more.
    #[must_use]
    pub fn furniture_broken(&self, object: usize) -> bool {
        self.house.furniture_broken(object)
    }

    /// How large a piece of furniture looks, as a share of its full size. Broken ones shrink.
    #[must_use]
    pub fn furniture_size(&self, object: usize) -> f32 {
        self.house.furniture_size(object)
    }

    /// Takes a piece of furniture out of the house and holds its middle at a place, for as long as
    /// somebody carries it. `yaw` is the turn to the right of whoever does. A [`Missile`] with its
    /// [`Parcel`] throws it.
    pub fn hold_furniture(&mut self, object: usize, at: Vector, yaw: f32) {
        self.house
            .hold_furniture(object, at, Rotation::from_rotation_y(-yaw));
    }

    /// Lets go of what somebody holds.
    pub fn drop_furniture(&mut self, object: usize) {
        if self.house.holds_furniture(object) {
            self.house.drop_furniture(object, Vector::ZERO);
        }
    }

    /// Number of bodies that fall, roll or slide.
    #[must_use]
    pub fn moving_bodies(&self) -> usize {
        self.house.moving_bodies()
    }

    /// What a straight look meets first, up to `reach` metres away. `direction` has length 1.
    #[must_use]
    pub fn look_at(&self, from: Vector, direction: Vector, reach: f32) -> Option<Aim> {
        let wall = self.house.look_at(from, direction, reach);
        let far = wall.map_or(reach, |(_, distance, _)| distance);
        if let Some(distance) = self.soil.first_ground(from, direction, far) {
            let at = from + direction * distance;
            return Some(Aim {
                at,
                normal: self.soil.normal(at),
                owner: None,
            });
        }
        wall.map(|(piece, distance, normal)| Aim {
            at: from + direction * distance,
            normal,
            owner: Some(self.pieces()[piece].owner),
        })
    }

    /// Points where a house rests on soil. Digging below them brings it down.
    pub fn footings(&self, owner: Owner) -> impl Iterator<Item = Vector> + '_ {
        let pieces = self.pieces().iter().filter(move |p| p.owner == owner);
        pieces.flat_map(|p| p.feet.iter().copied())
    }
}
