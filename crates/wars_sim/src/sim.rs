use rapier3d::math::{Pose, Rotation, Vector};
use rapier3d::parry::shape::Voxels;
use wars_core::Owner;
use wars_levels::{House, Plot, Rules};

use crate::{
    Blow, Board, Build, Burst, Doll, Event, Flood, Flying, Furniture, Hole, Intent, Missile,
    MissileKind, Parcel, Person, Piece, RoomState, SimBuilder, Soil, Solid, Strain, Strike, Whirl,
    Who,
    collapse::Collapse,
    flood::Floods,
    missile,
    people::{People, Scratch, thrown_by, thrown_from},
    person,
    solid::Solids,
    structure::Structure,
};

/// Explosions knock people over within this many times the size of their hole.
const SHOCK_REACH: f32 = 2.5;
/// Falling walls throw people as if they weighed this much, in kilograms.
const FALLING: f32 = 25.0;
/// Furniture throws people into the air only if it lands with this much energy, in joules. A machine
/// gives a fridge about twice as much, and arms half of it.
const SHAKES: f32 = 4000.0;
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
    /// Everybody, you too. Other parts of the game walk the others.
    people: People,
    scratch: Scratch,
    launched: Vec<Missile>,
    flying: Vec<Flying>,
    strikes: Vec<Strike>,
    swings: Vec<(Vector, Vector, f32)>,
    /// Tornadoes of the next step.
    whirls: Vec<Whirl>,
    /// Leaf blowers of the next step: whose, from where, which way and how far.
    winds: Vec<(Owner, Vector, Vector, f32)>,
    next_id: u32,
    boards: Vec<Board>,
    /// Straight parts of the beams of the next step.
    beams: Vec<(Vector, Vector)>,
    /// What goes off in the next step, and what acid and embers eat in it. See `burst.rs`.
    pub(crate) bursts: Vec<Burst>,
    pub(crate) bites: Vec<(Vector, f32, f32)>,
    floods: Floods,
    /// Explosions of the next step: where, size of the hole and power.
    charges: Vec<(Vector, f32, f32)>,
    /// Blasts of the next step that break nothing: where, how far and how hard.
    shocks: Vec<(Vector, f32, f32)>,
    pub(crate) events: Vec<Event>,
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
        let start = Vector::new(x, 0.0, z);
        let mut people = People::default();
        people.stand_at(Who::You, Some(start), 0.0);
        Self {
            soil,
            house: collapse,
            solids: Solids::default(),
            handles: Vec::new(),
            start,
            person: Person::new(start, Owner::You),
            people,
            scratch: Scratch::default(),
            launched: Vec::new(),
            flying: Vec::new(),
            strikes: Vec::new(),
            swings: Vec::new(),
            whirls: Vec::new(),
            winds: Vec::new(),
            next_id: 0,
            boards: Vec::new(),
            beams: Vec::new(),
            bursts: Vec::new(),
            bites: Vec::new(),
            floods: Floods::default(),
            charges: Vec::new(),
            shocks: Vec::new(),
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
        self.go_off_all();
        self.people.tick();
        for door in std::mem::take(&mut self.handles) {
            self.house
                .use_door(door, self.person.feet, &mut self.events);
        }
        self.house.swing_doors(self.person.feet);
        self.move_people(intent);
        for blow in std::mem::take(&mut self.strikes) {
            let piece = self.house.touching(blow.at, TOUCH);
            missile::strike(&blow, piece, &mut self.house, &mut self.events);
            if let Some(kind) = blow.kind.goes_off() {
                self.burst(Burst {
                    kind,
                    owner: blow.owner,
                    at: blow.at,
                });
            }
        }
        for (at, direction, energy) in std::mem::take(&mut self.swings) {
            self.hit(at, direction, energy);
        }
        for whirl in std::mem::take(&mut self.whirls) {
            self.house.whirl(&whirl);
        }
        for (owner, from, direction, reach) in std::mem::take(&mut self.winds) {
            self.blow_back(owner, from, direction, reach);
        }
        self.fly();
        self.shine();
        self.shake_people();
        self.people.fall(&self.soil, &mut self.events);
        if self.floods.step(&mut self.soil) {
            self.house.soil_softened(&self.soil);
        }
        self.house.step(&self.soil, &mut self.events);
    }

    fn move_people(&mut self, intent: &Intent) {
        self.people
            .tumble(&self.soil, &mut self.house, &self.solids, &mut self.scratch);
        let you = Who::You;
        if let Some(doll) = self.people.doll(you) {
            let rises = doll.rises();
            let feet = self.people.feet(you).unwrap_or(self.person.feet);
            self.person.lie(feet, rises);
            self.people.stand_at(you, Some(feet), intent.yaw);
        } else {
            let fell_on = self
                .person
                .walk(intent, &self.soil, &mut self.house, &self.solids);
            self.people
                .stand_at(you, Some(self.person.feet), intent.yaw);
            if let Some(velocity) = fell_on {
                self.bury(you, velocity);
            }
        }
        for who in Who::ALL.into_iter().skip(1) {
            let stands = self.people.doll(who).is_none();
            let Some(feet) = self.people.feet(who).filter(|_| stands) else {
                continue;
            };
            let head = feet + Vector::Y * (person::HEIGHT - person::RADIUS);
            if let Some(velocity) = self.house.falls_on(head, person::RADIUS) {
                self.bury(who, velocity);
            }
        }
    }

    /// A part of a house fell on somebody.
    fn bury(&mut self, who: Who, velocity: Vector) {
        let Some(middle) = self.people.middle(who) else {
            return;
        };
        let from = middle + Vector::Y * 0.6 - velocity.with_y(0.0).normalize_or_zero() * 0.3;
        let blow = thrown_by(FALLING, velocity, from, middle);
        self.people.hit(who, blow);
    }

    /// Heavy things that come down close by throw people into the air.
    fn shake_people(&mut self) {
        let shock = |event: &Event| match *event {
            // A fridge that somebody only pushes away must not throw them over.
            Event::Hit {
                kind: MissileKind::Furniture(_),
                energy,
                ..
            } if energy < SHAKES => None,
            Event::Hit { kind, at, .. } => kind.shock().map(|(reach, power)| (at, reach, power)),
            _ => None,
        };
        let shocks: Vec<_> = self.events.iter().filter_map(shock).collect();
        for (at, reach, power) in shocks.into_iter().chain(std::mem::take(&mut self.shocks)) {
            self.throw_people(at, reach, power);
        }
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
        let people = self.people.targets();
        let mut flying = std::mem::take(&mut self.flying);
        for one in &mut flying {
            let hit = one.step(
                &people,
                &self.boards,
                &self.soil,
                &mut self.house,
                &mut self.events,
            );
            if let Some((who, blow)) = hit {
                self.people.hit(who, blow);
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
        self.bursts
            .extend(flying.iter_mut().filter_map(Flying::take_burst));
        flying.retain(|one| !one.is_over());
        for shard in shards {
            flying.push(Flying::new(self.next_id, shard));
            self.next_id += 1;
        }
        self.flying = flying;
    }

    fn shine(&mut self) {
        for (from, to) in std::mem::take(&mut self.beams) {
            let direction = (to - from).normalize_or_zero();
            for who in Who::ALL {
                let stands = self.people.doll(who).is_none();
                let feet = self.people.feet(who).filter(|_| stands);
                if let Some(feet) = feet.filter(|feet| person::on_line(*feet, from, to)) {
                    // A tickle more than a push.
                    let push = direction.with_y(0.0) * 1.8 + Vector::Y * 1.2;
                    let at = feet + Vector::Y;
                    self.people.hit(who, Blow { push, at });
                }
            }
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
                self.events.push(Event::BlownBack {
                    id: one.id,
                    kind,
                    owner,
                    at,
                });
            }
        }
    }

    fn go_off(&mut self, at: Vector, radius: f32, power: f32) {
        self.events.push(Event::Exploded { at, radius, power });
        self.dig_at(at, radius);
        self.house
            .blast(&self.soil, at, radius, power, &mut self.events);
        let power = (radius * power).clamp(0.3, 1.2);
        self.throw_people(at, radius * SHOCK_REACH, power);
    }

    fn throw_people(&mut self, at: Vector, reach: f32, power: f32) {
        for who in Who::ALL {
            let Some(feet) = self.people.feet(who) else {
                continue;
            };
            // What goes off on a roof throws nobody in the garden.
            let near = 1.0 - (feet + Vector::Y * 0.4).distance(at) / reach;
            if let Some(middle) = self.people.middle(who).filter(|_| near > 0.0) {
                self.people.hit(who, thrown_from(at, middle, near, power));
            }
        }
    }

    /// Knocks somebody over in the next step, unless they are still safe. `push` is the speed that it
    /// gives them, in metres per second. This is for things that find their own way.
    pub fn knock_over(&mut self, who: impl Into<Who>, push: Vector) {
        let who = who.into();
        if let Some(at) = self.people.middle(who) {
            // Higher than the middle, so that they fall over it.
            let at = at + Vector::Y * 0.3 - push.with_y(0.0).normalize_or_zero() * 0.3;
            self.people.hit(who, Blow { push, at });
        }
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
        let stands = self.down(Who::You) <= 0.0;
        if stands {
            self.person = Person::new(self.start, Owner::You);
        }
        stands
    }

    /// Says where somebody besides you stands and which way they look, so that things can hit them.
    /// `None` if nobody is there. While they are down it waits, and [`Sim::landed`] says where they
    /// are instead.
    pub fn stand_at(&mut self, who: impl Into<Who>, feet: Option<Vector>, yaw: f32) {
        self.people.stand_at(who.into(), feet, yaw);
    }

    /// Gives somebody the measurements of the model that is drawn for them.
    pub fn set_build(&mut self, who: impl Into<Who>, build: Build) {
        self.people.set_build(who.into(), build);
    }

    /// The body of somebody who is down.
    #[must_use]
    pub fn doll(&self, who: impl Into<Who>) -> Option<&Doll> {
        self.people.doll(who.into())
    }

    /// Where somebody is who is down: below their body, and then the place where they get up. The
    /// second is the way they look when they stand, once that is known. `None` while they stand.
    /// Whoever walks them must go on from there.
    #[must_use]
    pub fn landed(&self, who: impl Into<Who>) -> Option<(Vector, Option<f32>)> {
        self.people.landed(who.into())
    }

    /// Seconds that somebody still lies on the ground after a hit. 0 while they stand.
    #[must_use]
    pub fn down(&self, who: impl Into<Who>) -> f32 {
        self.people.down(who.into())
    }

    /// Seconds in which nothing knocks somebody over, counted from when they are up again.
    #[must_use]
    pub fn safe(&self, who: impl Into<Who>) -> f32 {
        self.people.safe(who.into())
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

    /// Lets a laser burn at `to` in the next step. It came straight from `from`, and knocks people
    /// on its way over. Call it in every step for as long as the beam is on.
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

    /// Sends something that flies on another way, by its [`Flying::id`]. It belongs to `owner` then.
    /// Nothing happens if it has come down already.
    pub fn send_back(&mut self, id: u32, owner: Owner, velocity: Vector) {
        let mut flying = self.flying.iter_mut();
        if let Some(one) = flying.find(|one| one.id == id && one.lies.is_none()) {
            one.send(owner, velocity);
        }
    }

    /// Takes something that flies away, such as into a net. It does not go off.
    pub fn take(&mut self, id: u32) {
        self.flying.retain(|one| one.id != id || one.lies.is_some());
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

    /// Lets a tornado take loose things along in the next step. Call it in every step for as long as
    /// it is there.
    pub fn whirl(&mut self, whirl: Whirl) {
        self.whirls.push(whirl);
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

    /// Throws people and loose things within `reach` metres, at the end of the next step. It digs no
    /// hole and breaks nothing. `power` is 1 for a piano that lands beside somebody.
    pub fn shock(&mut self, at: Vector, reach: f32, power: f32) {
        self.shocks.push((at, reach, power));
        self.house.throw(at, reach, power);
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
        let mut person = Person::new(from, Owner::You);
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

    /// A number that changes whenever the standing pieces of a house may have moved or cracked.
    /// While it stays the same, only fallen pieces and doors need another look.
    #[must_use]
    pub fn looks(&self, owner: Owner) -> u32 {
        self.house.looks[owner.index()]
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

    /// Whether any part of a house is less than `reach` metres away.
    #[must_use]
    pub fn beside_house(&self, at: Vector, reach: f32) -> bool {
        self.house.piece_close_to(at, reach).is_some()
    }

    /// Points where a house rests on soil. Digging below them brings it down.
    pub fn footings(&self, owner: Owner) -> impl Iterator<Item = Vector> + '_ {
        let pieces = self.pieces().iter().filter(move |p| p.owner == owner);
        pieces.flat_map(|p| p.feet.iter().copied())
    }
}
