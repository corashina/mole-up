//! Holds both houses up, and brings them down.
//!
//! Standing pieces do not move in the physics engine. Each has one number, `sag`: how far it
//! sinks under its load. Bonds act as springs between sags, which spreads the load of an
//! undermined corner over its neighbours. A house was built to carry itself, so only force
//! beyond the resting force strains a bond. An overloaded bond wears out, then breaks.
//! Pieces that nothing holds up become rigid bodies, and break further when they land.

mod blast;
mod burn;
mod burst;
mod doors;
mod furniture;
mod hit;
mod load;
mod people;
mod repair;
mod rooms;
mod rubble;
#[cfg(test)]
mod tests;
mod wet;
mod whirl;

pub use furniture::Furniture;
pub use repair::Hole;
pub use rooms::{RoomState, RoomStatus};
pub use whirl::Whirl;

use std::{ops::Range, sync::Mutex};

use rapier3d::prelude::*;
use wars_core::{GRAVITY, Owner};
use wars_levels::PartKind;

use crate::{
    Event, STEP, Strain,
    random::random,
    soil::{CELL, Soil},
    structure::{Piece, Structure},
};

/// Strength of a bond, as the height of a column of its own material that would hang from it,
/// for each metre of house height and each unit of `safety` in the level data.
const STRENGTH: f32 = 0.24;
/// Added to the height of a house, so that small ones are not too flimsy, in metres.
const EXTRA_HEIGHT: f32 = 2.4;
/// Sag difference at which a bond without damage reaches its strength, in metres.
const GIVE: f32 = 0.009;
/// Footings carry this many times their resting load before the soil gives way.
const BEARING: f32 = 5.0;
/// How far the house sinks into untouched soil, in metres.
const REST_SAG: f32 = 0.01;
/// A part of the house that sinks deeper than this is falling, in metres.
const SINK: f32 = 0.12;
/// Walls are strong when squeezed and weaker when pulled apart.
const SQUEEZE: f32 = 5.0;
const PULL: f32 = 0.8;
/// Share of the limit from which a bond wears out, and how fast it does.
const WEAR_FROM: f32 = 0.85;
const WEAR: f32 = 0.75;
/// Bond strength broken by each newton-second of impact.
const SHATTER: f32 = 16.0;
/// Bonds that may break in fallen parts in one step. This spreads a big crash over several frames.
const BREAKS_PER_STEP: usize = 25;
/// Above this many moving bodies, chunks stop breaking up until some come to rest.
const MOST_MOVING: usize = 250;
/// Fallen chunks with more pieces than this go on breaking under their own weight.
const CHUNK_PIECES: usize = 10;
const CHUNK_WEAKNESS: f32 = 6.0;
/// Sweeps of the load solver in each step.
const SWEEPS: usize = 14;
/// Probes below a footing, and the support lost when each finds nothing that holds.
const PROBES: [(f32, f32); 3] = [(0.3, 0.7), (0.55, 0.4), (0.8, 0.2)];
/// Marks colliders that are ground, where house pieces carry their index.
const NOT_A_PIECE: u128 = u128::MAX;
/// Nothing moves faster than this, in metres per second. The roof of the mansion lands at 17.
const MOST_SPEED: f32 = 20.0;
/// Speed that rubble can have beyond what its fall gave it, and its fastest spin.
const KICK: f32 = 4.0;
const MOST_SPIN: f32 = 10.0;
/// Share of the extra speed from a blast that is taken back in each step.
const KICK_FADES: f32 = 0.02;
/// Rubble that stays within this distance counts as still, and turns into ground after this many
/// steps. Its speed says little, because jammed pieces tremble at high speed in one place.
const TREMBLE: f32 = 0.05;
const STILL_STEPS: u16 = 30;
/// Anything that stayed there for fewer steps than this is falling, rolling or sliding.
const MOVING_STEPS: u16 = 6;
/// Even rubble that went too high may move this fast, so that it comes down again.
const SLOWEST_LIMIT: f32 = 1.0;
/// The strain is worked out once in this many steps, in this many levels.
const STRAIN_TURNS: usize = 6;
const STRAIN_LEVELS: usize = 32;
/// Seconds for a full warning to fade once the danger is gone.
const STRAIN_FADES: f32 = 1.0;
/// Parts of the house below this share of its mass are no reason for a warning.
const SMALL_PART: f32 = 0.05;
/// How deep the middle of a fallen piece can be pressed into the soil, in soil cells.
const SOIL_GIVES: f32 = 0.4;
/// Hits by moving things with this speed set still rubble in motion again, in metres per second.
const LOOSEN: f32 = 2.5;
/// Slower pieces touch down without a sound, in metres per second.
const LANDING_SPEED: f32 = 0.7;
/// Each step looks at one in this many bodies to see whether it can turn into ground.
const FREEZE_TURNS: usize = 8;
/// And at one in this many bodies to see whether what they lay on is still there.
const CHECK_TURNS: usize = 40;
/// Rubble with a smaller gap below it than this does not hang in the air, in metres.
const GAP: f32 = 0.03;
/// Rubble this close to fresh digging wakes up, because its floor may be gone.
const WAKE_RADIUS: f32 = 3.5;

#[derive(Clone, Copy)]
struct Link {
    other: usize,
    bond: usize,
    /// 0 once the bond is broken.
    stiffness: f32,
}

#[derive(Clone, Copy)]
struct BondState {
    strength: f32,
    stiffness: f32,
    /// Force the bond carries in the finished house.
    rest: f32,
    /// From 0 to 1. At 1 it breaks.
    damage: f32,
    /// Its load as a share of what it can carry.
    stress: f32,
    broken: bool,
    /// Joined again with nails.
    nailed: bool,
}

struct PieceState {
    body: RigidBodyHandle,
    collider: ColliderHandle,
    sag: f32,
    rest_sag: f32,
    /// Square metres of footing that still have soil below.
    footing: f32,
    /// Share of the footing lost because the soil gave way.
    sunk: f32,
    /// The turn of the door that it is part of, once somebody opened it.
    swing: Option<Pose>,
    /// Visual offset left over from sagging when the piece let go. Fades out.
    settle: f32,
    /// Seconds for which a fallen piece still counts as lying on something.
    touch: f32,
    /// How many pieces its body has, once it has fallen.
    group: usize,
    /// Planks have taken its place. It still counts as lost.
    patched: bool,
    /// Square metres of footing that a post below it stands for.
    post: f32,
    /// Share of its full size that its body has: 1 until it crumbles. `size` follows it slowly, for
    /// the eye.
    lump: f32,
    size: f32,
}

/// One side of a contact that pushes hard.
struct Hit {
    collider: ColliderHandle,
    other: ColliderHandle,
    impulse: f32,
}

struct Hits(Mutex<Vec<Hit>>);

impl EventHandler for Hits {
    fn handle_collision_event(
        &self,
        _: &RigidBodySet,
        _: &ColliderSet,
        _: CollisionEvent,
        _: Option<&ContactPair>,
    ) {
    }

    fn handle_contact_force_event(
        &self,
        dt: Real,
        _: &RigidBodySet,
        _: &ColliderSet,
        pair: &ContactPair,
        force: Real,
    ) {
        let mut hits = self.0.lock().expect("one thread");
        let sides = (pair.collider1, pair.collider2);
        for (collider, other) in [sides, (sides.1, sides.0)] {
            hits.push(Hit {
                collider,
                other,
                impulse: force * dt,
            });
        }
    }

    fn handle_soft_body_tear_event(&self, _: &SoftBodySet, _: &SoftBodyTearEvent) {}
}

/// A body as it was before the last physics step.
#[derive(Clone, Copy)]
struct Before {
    pose: Pose,
    speed: f32,
    /// Where its middle was when it last really moved, and how many steps ago that was.
    resting_place: Vector,
    still: u16,
    /// How many steps ago it let go of the house.
    age: u16,
    /// Speed it may have beyond what its fall gave it: [`KICK`], or more just after a blast.
    kick: f32,
}

/// Lifts a body back out when the middle of one of its pieces is inside solid soil.
fn push_out_of_soil(body: &mut RigidBody, colliders: &ColliderSet, soil: &Soil) {
    let middles = body.colliders().iter().filter_map(|c| {
        let middle = colliders[*c].position_wrt_parent()?.translation;
        let middle = body.position().transform_point(middle);
        Some((soil.sample(middle), middle))
    });
    let Some((depth, deepest)) = middles.max_by(|a, b| a.0.total_cmp(&b.0)) else {
        return;
    };
    if depth > SOIL_GIVES {
        let out = soil.normal(deepest);
        let velocity = body.linvel();
        body.set_translation(
            body.translation() + out * (depth - SOIL_GIVES) * CELL,
            false,
        );
        body.set_linvel(velocity - out * velocity.dot(out).min(0.0), false);
    }
}

/// Follows a chain of joined pieces to its end, and shortens it for the next time.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

fn halves(middle: usize, end: usize) -> [Range<usize>; 2] {
    [0..middle, middle..end]
}

/// Bodies are never removed, so the index alone names one.
fn index(body: RigidBodyHandle) -> usize {
    body.into_raw_parts().0 as usize
}

/// Drops a few boxes on a patch of soil. Browsers compile code when it first runs, which made
/// the first landing of a level stutter for 30 ms. This moves the stutter to the loading time.
fn warm_up() {
    let mut world = PhysicsWorld {
        gravity: Vector::new(0.0, -GRAVITY, 0.0),
        ..PhysicsWorld::default()
    };
    let cells: Vec<IVector> = (0..64).map(|i| IVector::new(i % 8, 0, i / 8)).collect();
    let soil = ColliderBuilder::voxels(Vector::splat(CELL), &cells);
    world.colliders.insert(soil);
    for i in 0..6 {
        let at = Vector::new(1.0 + 0.1 * i as f32, 0.45 + 0.22 * i as f32, 1.0);
        let body = world
            .bodies
            .insert(RigidBodyBuilder::dynamic().translation(at));
        for side in [-0.2, 0.2] {
            let shape = ColliderBuilder::cuboid(0.2, 0.1, 0.2)
                .translation(Vector::new(side, 0.0, 0.0))
                .active_events(ActiveEvents::CONTACT_FORCE_EVENTS);
            world
                .colliders
                .insert_with_parent(shape, body, &mut world.bodies);
        }
    }
    let hits = Hits(Mutex::new(Vec::new()));
    for _ in 0..30 {
        world.step_with_events(&(), &hits);
    }
}

/// Lets rubble move again after it came to rest.
fn loosen(body: &mut RigidBody) {
    if body.is_fixed() {
        body.set_body_type(RigidBodyType::Dynamic, true);
    } else if body.is_sleeping() {
        body.wake_up(true);
    }
}

/// Solid ground around and below the garden, so that rubble can't fall out of the world.
fn surroundings(soil: &Soil) -> impl Iterator<Item = ColliderBuilder> {
    const WIDE: f32 = 20.0;
    let (low, high) = soil.extent();
    let middle = (low + high) / 2.0;
    let half = (high - low) / 2.0;
    let sides = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)].map(|(x, z)| {
        let at = Vector::new(x * (half.x + WIDE), 0.0, z * (half.z + WIDE));
        let size = if x == 0.0 {
            Vector::new(half.x + 2.0 * WIDE, half.y, WIDE)
        } else {
            Vector::new(WIDE, half.y, half.z)
        };
        (middle + at, size)
    });
    let below = Vector::new(middle.x, low.y - WIDE, middle.z);
    let floor = (below, Vector::new(half.x, WIDE, half.z));
    sides.into_iter().chain([floor]).map(|(at, half)| {
        ColliderBuilder::cuboid(half.x, half.y, half.z)
            .translation(at)
            .friction(0.9)
            .user_data(NOT_A_PIECE)
    })
}

pub struct Collapse {
    pub structure: Structure,
    pub world: PhysicsWorld,
    pub soil: ColliderHandle,
    /// The shape of the soil before anybody dug, for building the level again.
    pub untouched: Voxels,
    base: RigidBodyHandle,
    pieces: Vec<PieceState>,
    bonds: Vec<BondState>,
    /// The first piece and the first bond of your neighbour's house. Those of yours come before.
    second_house: (usize, usize),
    /// Links of piece `i` are `links[first_link[i]..first_link[i + 1]]`.
    links: Vec<Link>,
    first_link: Vec<usize>,
    /// For each house, by `Owner::index`. Kept between steps, to save memory work.
    loads: [load::Loads; 2],
    rest: [load::Rest; 2],
    /// Counts for each house the steps in which a standing piece may have got new looks.
    pub looks: [u32; 2],
    /// These differ for each house, by `Owner::index`.
    soil_stiffness: [f32; 2],
    soil_bearing: [f32; 2],
    /// Weight of all of a house, and what counts as damage of it: everything but the footings.
    weight: [f32; 2],
    counted: [f32; 2],
    pub strain: Strain,
    strain_turn: usize,
    pub damage_share: [f32; 2],
    check_support: bool,
    objects: Vec<furniture::Object>,
    doors: Vec<doors::Door>,
    /// What furniture sounds like when it lands.
    furniture_material: Option<usize>,
    pub rooms: Vec<RoomState>,
    /// The room each piece belongs to now. A wall goes to the room that keeps it standing.
    room_of: Vec<usize>,
    /// Seconds for which a piece stays soft from water. Empty when everything is dry.
    wet: Vec<f32>,
    room_turn: u32,
    /// Seconds for which an undermined room does not take others along, by `Owner::index`.
    braced: [f32; 2],
    /// Too many bodies are moving to add more.
    crowded: bool,
    /// Every body before the last physics step, by [`index`].
    before: Vec<Before>,
    /// Which bodies [`Collapse::settle_rubble`] looks at next.
    turn: usize,
}

/// The world that the house comes to stand in: only the ground so far.
pub struct Ground {
    world: PhysicsWorld,
    soil: ColliderHandle,
    untouched: Voxels,
}

impl Ground {
    /// `untouched` is the shape of the same soil from an earlier level, if there is one. Making it
    /// takes longer than everything else.
    pub fn new(soil: &Soil, untouched: Option<Voxels>) -> Self {
        let untouched =
            untouched.unwrap_or_else(|| Voxels::new(Vector::splat(CELL), &soil.solid_cells()));
        let mut world = PhysicsWorld {
            gravity: Vector::new(0.0, -GRAVITY, 0.0),
            ..PhysicsWorld::default()
        };
        world.integration_parameters.num_solver_iterations = 3;
        // Continuous collision took up to 400 ms a step for a falling house. The ground is
        // metres thick, so nothing can pass through it between two steps. The build takes its code
        // out of the download, see xtask/src/unused.rs.
        world.integration_parameters.max_ccd_substeps = 0;
        world.integration_parameters.normalized_max_linear_velocity = MOST_SPEED;
        let ground = world.colliders.insert(
            ColliderBuilder::new(SharedShape::new(untouched.clone()))
                .translation(soil.origin() - Vector::splat(CELL * 0.5))
                .friction(0.9)
                .user_data(NOT_A_PIECE),
        );
        for block in surroundings(soil) {
            world.colliders.insert(block);
        }
        Self {
            world,
            soil: ground,
            untouched,
        }
    }
}

impl Collapse {
    /// The house without its load. Call [`Collapse::settle`] before the first step.
    pub fn new(structure: Structure, ground: Ground) -> Self {
        let Ground {
            mut world,
            soil: ground,
            untouched,
        } = ground;
        let base = world.bodies.insert(RigidBodyBuilder::fixed());
        let pieces: Vec<PieceState> = structure
            .pieces
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let shape = ColliderBuilder::cuboid(p.half.x, p.half.y, p.half.z)
                    .position(p.slab.pose)
                    .mass(p.mass)
                    .friction(0.7)
                    .restitution(0.05)
                    .user_data(i as u128)
                    .active_events(ActiveEvents::CONTACT_FORCE_EVENTS)
                    .contact_force_event_threshold(6.0 * p.mass);
                PieceState {
                    body: base,
                    collider: world
                        .colliders
                        .insert_with_parent(shape, base, &mut world.bodies),
                    sag: REST_SAG,
                    rest_sag: 0.0,
                    footing: p.foot_area,
                    sunk: 0.0,
                    swing: None,
                    settle: 0.0,
                    touch: 0.0,
                    group: 0,
                    patched: false,
                    post: 0.0,
                    lump: 1.0,
                    size: 1.0,
                }
            })
            .collect();

        let sum = |of: fn(&Piece) -> f32| {
            Owner::BOTH.map(|owner| {
                let pieces = structure.pieces.iter().filter(|p| p.owner == owner);
                pieces.map(of).sum::<f32>()
            })
        };
        let weight = sum(|p| p.mass);
        let area = sum(|p| p.foot_area);
        let counted = sum(|p| match p.kind {
            PartKind::Footing => 0.0,
            _ => p.mass,
        });
        // How hard each house presses on its soil.
        let pressure = [0, 1].map(|i| weight[i] * GRAVITY / area[i]);
        let bonds: Vec<BondState> = structure
            .bonds
            .iter()
            .map(|b| {
                let hold = |i: usize| {
                    let piece = &structure.pieces[i];
                    let m = &structure.materials[piece.material];
                    m.density * m.safety * piece.soundness
                };
                let owner = structure.pieces[b.a].owner;
                let height = structure.heights[owner.index()] + EXTRA_HEIGHT;
                let strength = STRENGTH * height * GRAVITY * hold(b.a).min(hold(b.b)) * b.area;
                BondState {
                    strength,
                    stiffness: strength / GIVE,
                    rest: 0.0,
                    damage: 0.0,
                    stress: 0.0,
                    broken: false,
                    nailed: false,
                }
            })
            .collect();
        let yours = |piece: usize| structure.pieces[piece].owner.index() == 0;
        let second_house = (
            (0..pieces.len()).filter(|&i| yours(i)).count(),
            structure.bonds.iter().filter(|b| yours(b.a)).count(),
        );
        debug_assert!((0..second_house.0).all(yours));
        debug_assert!(structure.bonds[..second_house.1].iter().all(|b| yours(b.a)));
        let mut first_link = vec![0; pieces.len() + 1];
        for b in &structure.bonds {
            first_link[b.a + 1] += 1;
            first_link[b.b + 1] += 1;
        }
        for i in 0..pieces.len() {
            first_link[i + 1] += first_link[i];
        }
        let mut next = first_link.clone();
        let mut links = vec![
            Link {
                other: 0,
                bond: 0,
                stiffness: 0.0
            };
            structure.bonds.len() * 2
        ];
        for (bond, b) in structure.bonds.iter().enumerate() {
            for (from, other) in [(b.a, b.b), (b.b, b.a)] {
                links[next[from]] = Link {
                    other,
                    bond,
                    stiffness: bonds[bond].stiffness,
                };
                next[from] += 1;
            }
        }
        let room_of = structure.pieces.iter().map(|p| p.room).collect();
        let mut house = Self {
            doors: doors::find(&structure),
            structure,
            world,
            soil: ground,
            untouched,
            base,
            pieces,
            bonds,
            second_house,
            links,
            first_link,
            loads: Default::default(),
            rest: Default::default(),
            looks: [0; 2],
            soil_stiffness: pressure.map(|p| p / REST_SAG),
            soil_bearing: pressure.map(|p| p * BEARING),
            weight,
            counted,
            strain: Strain::default(),
            strain_turn: 0,
            damage_share: [0.0; 2],
            check_support: true,
            objects: Vec::new(),
            furniture_material: None,
            rooms: Vec::new(),
            room_of,
            wet: Vec::new(),
            room_turn: 0,
            braced: [0.0; 2],
            crowded: false,
            before: vec![Before {
                pose: Pose::IDENTITY,
                speed: 0.0,
                resting_place: Vector::ZERO,
                still: 0,
                age: 0,
                kick: KICK,
            }],
            turn: 0,
        };
        house.rooms = house.standing_rooms();
        house
    }

    /// Puts the weight of the house on its footings.
    pub fn settle(&mut self, soil: &Soil) {
        self.measure_footing(soil);
        self.find_resting_load();
        self.find_leaning_rooms();
        warm_up();
        // The first step of a world is slow, so it is taken while the level loads.
        self.world.step();
    }

    fn find_resting_load(&mut self) {
        for _ in 0..400 {
            let before: Vec<f32> = self.pieces.iter().map(|p| p.sag).collect();
            self.solve(10);
            let moved = self
                .pieces
                .iter()
                .zip(&before)
                .map(|(p, b)| (p.sag - b).abs())
                .fold(0.0, f32::max);
            if moved < 1e-6 {
                break;
            }
        }
        for p in &mut self.pieces {
            p.rest_sag = p.sag;
        }
        for (state, b) in self.bonds.iter_mut().zip(&self.structure.bonds) {
            state.rest = state.stiffness * (self.pieces[b.a].sag - self.pieces[b.b].sag);
        }
    }

    fn links(&self, i: usize) -> &[Link] {
        &self.links[self.first_link[i]..self.first_link[i + 1]]
    }

    /// Which house a piece belongs to, as by `Owner::index`.
    fn house(&self, i: usize) -> usize {
        self.structure.pieces[i].owner.index()
    }

    /// All pieces of a house, by `Owner::index`.
    fn pieces_of(&self, house: usize) -> Range<usize> {
        halves(self.second_house.0, self.pieces.len())[house].clone()
    }

    fn bonds_of(&self, house: usize) -> Range<usize> {
        halves(self.second_house.1, self.bonds.len())[house].clone()
    }

    pub fn standing(&self, i: usize) -> bool {
        self.pieces[i].body == self.base
    }

    /// Tells the physics about cells of soil that were dug away.
    pub fn soil_opened(&mut self, soil: &Soil, cells: &[IVector], near: Vector) {
        if cells.is_empty() {
            return;
        }
        let shape = self.world.colliders.get_mut(self.soil).expect("soil stays");
        let shape = shape
            .shape_mut()
            .as_voxels_mut()
            .expect("soil is made of voxels");
        for cell in cells {
            shape.set_voxel(*cell, false);
        }
        let base = self.base;
        for (handle, body) in self.world.bodies.iter_mut() {
            // Everything above the hole may lose its hold too.
            let mut away = body.center_of_mass() - near;
            away.y = away.y.min(0.0);
            if handle != base && away.length() < WAKE_RADIUS {
                loosen(body);
            }
        }
        self.measure_footing(soil);
        self.check_support = true;
    }

    /// Measures how much soil is left under each footing.
    fn measure_footing(&mut self, soil: &Soil) {
        (0..self.rest.len()).for_each(|house| self.stir(house));
        for (state, piece) in self.pieces.iter_mut().zip(&self.structure.pieces) {
            if piece.feet.is_empty() || state.body != self.base {
                continue;
            }
            let held: f32 = piece
                .feet
                .iter()
                .map(|foot| {
                    let lost: f32 = PROBES
                        .iter()
                        .map(|(depth, share)| share * (1.0 - soil.hold(*foot - Vector::Y * *depth)))
                        .sum();
                    (1.0 - lost).max(0.0)
                })
                .sum();
            state.footing = piece.foot_area * held / piece.feet.len() as f32 * (1.0 - state.sunk);
        }
    }

    /// One step: loads, breaks, falling and landing.
    pub fn step(&mut self, soil: &Soil, events: &mut Vec<Event>) {
        self.dry();
        self.solve(SWEEPS);
        self.crowded = self.moving_bodies() >= MOST_MOVING;
        let broken = self.wear_bonds();
        self.measure_strain();
        let sank = self.sink_footings(soil);
        self.report_cracks(&broken, events);
        let sinks = |p: &PieceState| p.body == self.base && p.sag - p.rest_sag > SINK;
        let changed = !broken.is_empty()
            || sank
            || std::mem::take(&mut self.check_support)
            || self.pieces.iter().any(sinks);
        self.review_rooms(soil, changed, events);
        self.tip_furniture();
        let mut split = Vec::new();
        for &bond in &broken {
            let body = self.pieces[self.structure.bonds[bond].a].body;
            if body != self.base && !split.contains(&body) {
                split.push(body);
            }
        }
        self.split(&split);

        for (handle, body) in self.world.bodies.iter() {
            let before = &mut self.before[index(handle)];
            before.pose = *body.position();
            before.speed = body.linvel().length();
            before.age = before.age.saturating_add(1);
        }
        let hits = Hits(Mutex::new(Vec::new()));
        self.world.step_with_events(&(), &hits);
        let hits = hits.0.into_inner().expect("one thread");
        self.calm_rubble(soil);
        self.settle_rubble();
        self.land(&hits, events);
        self.crumble(events);
        for (looks, rest) in self.looks.iter_mut().zip(self.rest) {
            *looks += u32::from(rest != load::Rest::Quiet);
        }
        for p in &mut self.pieces {
            p.settle *= 0.93;
            // Bodies at rest report no contacts, but they still lie on what they lay on.
            if !self.world.bodies[p.body].is_sleeping() {
                p.touch -= STEP;
            }
        }
        self.measure_damage();
    }

    /// Slows rubble that moves faster than its fall explains. Without this, a footing that is
    /// squeezed between the soil and a house a hundred times its weight shoots away, or gets
    /// pressed through the soil.
    fn calm_rubble(&mut self, soil: &Soil) {
        for (handle, body) in self.world.bodies.iter_mut() {
            if !body.is_dynamic() || body.is_sleeping() {
                continue;
            }
            // Bodies start at the origin, so this is where the middle was in the finished house.
            let centre = body.center_of_mass();
            let start = body.position().inverse_transform_point(centre);
            let kick = &mut self.before[index(handle)].kick;
            *kick += (KICK - *kick) * KICK_FADES;
            let most_energy = GRAVITY * (start.y - centre.y) + *kick * *kick / 2.0;
            let most = (2.0 * most_energy).max(0.0).sqrt();
            let limit = |velocity: Vector| {
                let mut kept = velocity.clamp_length_max(most.max(SLOWEST_LIMIT));
                kept.y = kept.y.min(most);
                kept
            };
            // Rapier pushes overlapping pieces apart without counting that as speed. So limit
            // how far the body really went in this step too.
            let before = &mut self.before[index(handle)];
            let went = (centre - before.pose.transform_point(start)) / STEP;
            let too_far = (went - limit(went)) * STEP;
            if too_far != Vector::ZERO {
                body.set_translation(body.translation() - too_far, false);
            }
            let (velocity, spin) = (body.linvel(), body.angvel());
            if limit(velocity) != velocity {
                body.set_linvel(limit(velocity), false);
            }
            push_out_of_soil(body, &self.world.colliders, soil);
            // Rapier also counts the trembling of jammed pieces as movement, which never ends.
            if centre.distance(before.resting_place) > TREMBLE {
                before.resting_place = centre;
                before.still = 0;
            } else {
                before.still = before.still.saturating_add(1);
            }
            if spin.length() > MOST_SPIN {
                body.set_angvel(spin.clamp_length_max(MOST_SPIN), false);
            }
        }
    }

    /// Brings rubble to rest. A pile sleeps only as a whole, so a few pieces that still roll
    /// would keep hundreds awake. Still pieces that lie on the ground therefore turn into
    /// ground themselves, layer by layer, until something disturbs them.
    fn settle_rubble(&mut self) {
        self.turn = (self.turn + 1) % CHECK_TURNS;
        let mut resting = Vec::new();
        let mut hanging = Vec::new();
        for (handle, body) in self.world.bodies.iter() {
            if self.is_standing_furniture(handle) {
                continue;
            }
            if handle != self.base && body.is_fixed() {
                if index(handle) % CHECK_TURNS == self.turn && self.hangs(handle, body) {
                    hanging.push(handle);
                }
                continue;
            }
            let still = body.is_dynamic() && self.before[index(handle)].still > STILL_STEPS;
            let its_turn = index(handle) % FREEZE_TURNS == self.turn % FREEZE_TURNS;
            if its_turn && still && body.colliders().len() <= CHUNK_PIECES {
                let on_ground = body.colliders().iter().any(|c| self.lies_on_ground(*c));
                if on_ground {
                    resting.push(handle);
                }
            }
        }
        for handle in resting {
            self.world.bodies[handle].set_body_type(RigidBodyType::Fixed, false);
        }
        for handle in hanging {
            loosen(&mut self.world.bodies[handle]);
        }
    }

    /// Whether there is nothing below resting rubble any more. Bodies at rest have no contacts, so
    /// this looks at what is around them.
    fn hangs(&self, handle: RigidBodyHandle, body: &RigidBody) -> bool {
        let w = &self.world;
        // Planks can have taken the last piece out of a body.
        !body.colliders().is_empty()
            && !body.colliders().iter().any(|&piece| {
                let piece = &w.colliders[piece];
                let height = piece.position().translation.y;
                let holds = |_: ColliderHandle, other: &Collider| {
                    other.user_data == NOT_A_PIECE || other.position().translation.y < height
                };
                let others = QueryFilter::default()
                    .exclude_rigid_body(handle)
                    .predicate(&holds);
                let dispatcher = w.narrow_phase.query_dispatcher();
                let grown = piece.shape().as_cuboid().map(|c| c.half_extents + GAP);
                grown.is_some_and(|half| {
                    w.broad_phase
                        .as_query_pipeline(dispatcher, &w.bodies, &w.colliders, others)
                        .intersect_shape(*piece.position(), &Cuboid::new(half))
                        .next()
                        .is_some()
                })
            })
    }

    /// Whether a fallen piece rests on soil, or on rubble that is part of the ground by now.
    fn lies_on_ground(&self, collider: ColliderHandle) -> bool {
        let height = self.world.colliders[collider].position().translation.y;
        self.world
            .narrow_phase
            .contact_pairs_with(collider)
            .any(|pair| {
                let other = if pair.collider1 == collider {
                    pair.collider2
                } else {
                    pair.collider1
                };
                let other = &self.world.colliders[other];
                let ground = other.user_data == NOT_A_PIECE
                    || other
                        .parent()
                        .is_some_and(|b| b != self.base && self.world.bodies[b].is_fixed())
                        && other.position().translation.y < height;
                ground && pair.has_any_active_contact()
            })
    }

    fn break_bond(&mut self, bond: usize) {
        self.bonds[bond].broken = true;
        let b = self.structure.bonds[bond];
        self.stir(self.house(b.a));
        for i in [b.a, b.b] {
            for link in &mut self.links[self.first_link[i]..self.first_link[i + 1]] {
                if link.bond == bond {
                    link.stiffness = 0.0;
                }
            }
        }
    }

    /// Wears out overloaded bonds. Returns those that broke.
    fn wear_bonds(&mut self) -> Vec<usize> {
        let mut chunk_breaks = if self.crowded { 0 } else { BREAKS_PER_STEP };
        let mut broken = Vec::new();
        let braced = self.braced_rooms();
        let braced = |i: usize| braced.get(self.room_of[i]) == Some(&true);
        for house in 0..self.rest.len() {
            if self.rest[house] == load::Rest::Quiet {
                continue;
            }
            let mut overloaded = false;
            for i in self.bonds_of(house) {
                let (state, bond) = (&mut self.bonds[i], &self.structure.bonds[i]);
                let (a, b) = (&self.pieces[bond.a], &self.pieces[bond.b]);
                let standing = a.body == self.base;
                if state.broken || !(standing || a.group > CHUNK_PIECES) {
                    continue;
                }
                if !standing {
                    // A chunk out of true no longer carries itself the way it was built to.
                    state.rest *= 0.97;
                }
                let force = state.stiffness * (a.sag - b.sag) - state.rest;
                let across = 1.0 - bond.stacked.abs();
                let along = if force * bond.stacked > 0.0 {
                    SQUEEZE
                } else {
                    PULL
                };
                let limit = state.strength * (across + along * bond.stacked.abs());
                let stress = force.abs() / limit * if standing { 1.0 } else { CHUNK_WEAKNESS };
                state.stress = stress;
                overloaded |= stress > WEAR_FROM;
                if stress > WEAR_FROM && standing && braced(bond.a) && braced(bond.b) {
                    // It gives a little and carries its new load from then on.
                    state.rest += force - force.signum() * limit * WEAR_FROM;
                } else if stress > WEAR_FROM {
                    state.damage += (stress - 0.75).min(3.0) * WEAR * STEP;
                    if state.damage >= 1.0 && (standing || chunk_breaks > 0) {
                        chunk_breaks -= usize::from(!standing);
                        broken.push(i);
                    }
                }
            }
            if self.rest[house] == load::Rest::Balanced && !overloaded {
                self.rest[house] = load::Rest::Quiet;
            }
        }
        for &bond in &broken {
            self.break_bond(bond);
        }
        broken
    }

    /// Finds how close a large part of the house is to falling. One weak bond means little,
    /// because its neighbours carry the load. So this joins the pieces to the ground from the
    /// least strained bond upwards, until all but a small part of the house hangs together.
    fn measure_strain(&mut self) {
        self.strain.worst = (self.strain.worst - STEP / STRAIN_FADES).max(0.0);
        self.strain_turn = (self.strain_turn + 1) % STRAIN_TURNS;
        if self.strain_turn != 0 {
            return;
        }
        let ground = self.pieces.len();
        let mut levels: [Vec<(usize, usize)>; STRAIN_LEVELS] = Default::default();
        let level = |strain: f32| ((strain * STRAIN_LEVELS as f32) as usize).min(STRAIN_LEVELS - 1);
        for (state, bond) in self.bonds.iter().zip(&self.structure.bonds) {
            if !state.broken && self.standing(bond.a) {
                // By load and by damage together.
                let strain = state.stress.min(1.0) * 0.6 + state.damage * 0.4;
                levels[level(strain)].push((bond.a, bond.b));
            }
        }
        let mut hanging = 0.0;
        for (i, p) in self.pieces.iter().enumerate() {
            if self.standing(i) {
                hanging += self.structure.pieces[i].mass;
                if p.footing > 0.0 {
                    let stress = p.sag / (REST_SAG * BEARING);
                    levels[level(stress.clamp(0.0, 1.0) * 0.6)].push((i, ground));
                }
            }
        }
        let small_part = self.structure.pieces.iter().map(|p| p.mass).sum::<f32>() * SMALL_PART;
        let mut parent: Vec<usize> = (0..=ground).collect();
        let mut mass: Vec<f32> = self.structure.pieces.iter().map(|p| p.mass).collect();
        mass.push(0.0);
        let (creaking, at) = self.worst_room();
        let mut worst = Strain {
            worst: creaking,
            at,
        };
        for (level, pairs) in levels.iter().enumerate() {
            for &(a, b) in pairs {
                if hanging - mass[root(&mut parent, ground)] < small_part {
                    break;
                }
                let (from, to) = (root(&mut parent, a), root(&mut parent, b));
                if from != to {
                    parent[from] = to;
                    mass[to] += mass[from];
                    let strain = level as f32 / (STRAIN_LEVELS - 1) as f32;
                    if strain > worst.worst {
                        worst = Strain {
                            worst: strain,
                            at: self.structure.pieces[a].centre(),
                        };
                    }
                }
            }
        }
        if worst.worst > self.strain.worst {
            self.strain = worst;
        }
    }

    /// Notes that the joints of a standing piece have more or fewer cracks than before.
    fn repaint(&mut self, piece: usize) {
        self.looks[self.house(piece)] += 1;
    }

    /// Lets footings sink where the soil that is left carries too much.
    fn sink_footings(&mut self, soil: &Soil) -> bool {
        let mut sank = false;
        for p in &mut self.pieces {
            if p.footing > 0.0 && p.body == self.base {
                let stress = p.sag / (REST_SAG * BEARING);
                if stress > 1.0 {
                    p.sunk = (p.sunk + (stress - 0.9).min(3.0) * 0.5 * STEP).min(1.0);
                    sank = true;
                }
            }
        }
        if sank {
            self.measure_footing(soil);
        }
        sank
    }

    fn report_cracks(&self, broken: &[usize], events: &mut Vec<Event>) {
        for material in 0..self.structure.materials.len() {
            let mut count = 0;
            let mut middle = Vector::ZERO;
            for bond in broken.iter().map(|b| self.structure.bonds[*b]) {
                if self.structure.pieces[bond.a].material == material {
                    count += 1;
                    middle += self.position(bond.a).translation;
                }
            }
            if count > 0 {
                events.push(Event::Cracked {
                    at: middle / count as f32,
                    material,
                    count,
                });
            }
        }
    }

    /// Groups of pieces that still hang together, among those that `of` accepts.
    fn groups(&self, of: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
        self.groups_joined(of, |_, _| true)
    }

    /// The same, but only through bonds between pieces that `joined` accepts.
    fn groups_joined(
        &self,
        of: impl Fn(usize) -> bool,
        joined: impl Fn(usize, usize) -> bool,
    ) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.pieces.len()];
        let mut groups = Vec::new();
        for start in 0..self.pieces.len() {
            if seen[start] || !of(start) {
                continue;
            }
            seen[start] = true;
            let mut group = vec![start];
            let mut next = 0;
            while next < group.len() {
                let i = group[next];
                for link in self.links(i) {
                    let j = link.other;
                    if link.stiffness > 0.0 && !seen[j] && of(j) && joined(i, j) {
                        seen[j] = true;
                        group.push(j);
                    }
                }
                next += 1;
            }
            groups.push(group);
        }
        groups
    }

    /// Turns pieces that hang together into one falling body.
    fn let_go(&mut self, group: &[usize], events: &mut Vec<Event>) {
        self.braced[self.house(group[0])] = 0.0;
        let mass: f32 = group.iter().map(|&i| self.structure.pieces[i].mass).sum();
        let n = group.len() as f32;
        let sunk = |i: usize| self.pieces[i].sag - self.pieces[i].rest_sag;
        let mean = group.iter().map(|&i| sunk(i)).sum::<f32>() / n;
        for &i in group {
            self.pieces[i].settle = self.pieces[i].sag - self.pieces[i].rest_sag - mean;
            // A section that hung on has been strained already, so it comes down in chunks.
            for link in &self.links[self.first_link[i]..self.first_link[i + 1]] {
                let damage = &mut self.bonds[link.bond].damage;
                *damage = damage.max(0.45);
            }
        }
        let centre = group
            .iter()
            .map(|&i| self.structure.pieces[i].centre())
            .sum::<Vector>()
            / n;
        events.push(Event::Fell {
            at: centre,
            owner: self.structure.pieces[group[0]].owner,
            share: mass / self.weight[self.house(group[0])],
        });
        self.make_body(
            group,
            Pose::from_translation(Vector::new(0.0, -mean, 0.0)),
            None,
        );
    }

    fn make_body(&mut self, group: &[usize], pose: Pose, from: Option<RigidBodyHandle>) {
        self.stir(self.house(group[0]));
        let body = RigidBodyBuilder::dynamic()
            .pose(pose)
            .linear_damping(0.05)
            .angular_damping(0.4);
        let handle = self.world.bodies.insert(body);
        let fresh = Before {
            pose,
            speed: 0.0,
            resting_place: Vector::ZERO,
            still: 0,
            age: 0,
            kick: KICK,
        };
        let before = from.map_or(fresh, |from| Before {
            still: 0,
            ..self.before[index(from)]
        });
        self.before.push(before);
        let (mut centre, mut mass) = (Vector::ZERO, 0.0);
        for &i in group {
            let place = self.place_of(i);
            let piece = &self.structure.pieces[i];
            let collider = self.pieces[i].collider;
            self.world
                .colliders
                .set_parent(collider, Some(handle), &mut self.world.bodies);
            self.world.colliders[collider].set_position_wrt_parent(place);
            self.pieces[i].body = handle;
            self.pieces[i].group = group.len();
            centre += place.translation * piece.mass;
            mass += piece.mass;
        }
        let centre = pose.transform_point(centre / mass);
        let (velocity, spin) = if let Some(from) = from {
            let from = &self.world.bodies[from];
            (from.velocity_at_point(centre), from.angvel())
        } else {
            // A small uneven push, so sections do not all drop perfectly straight.
            let push = |k| random(group[0] as i32, k, group.len() as i32) - 0.5;
            (
                Vector::new(0.0, -0.3, 0.0),
                Vector::new(push(1), push(2) * 0.4, push(3)) * 0.5,
            )
        };
        let body = &mut self.world.bodies[handle];
        body.recompute_mass_properties_from_colliders(&self.world.colliders);
        // Rubble comes to rest early, which keeps the number of moving bodies low.
        body.activation_mut().normalized_linear_threshold = 0.6;
        body.activation_mut().time_until_sleep = 0.6;
        body.set_linvel(velocity, true);
        body.set_angvel(spin, true);
    }

    /// Breaks bonds outwards from each hard hit.
    fn land(&mut self, hits: &[Hit], events: &mut Vec<Event>) {
        // Decided before anything breaks, so that the order of the hits does not matter.
        let moving: Vec<bool> = hits.iter().map(|hit| self.is_moving(hit.other)).collect();
        let mut touched = Vec::new();
        // With too much in the air already, chunks land whole and break later.
        let mut breaks_left = if self.crowded { 0 } else { BREAKS_PER_STEP };
        let mut broken = Vec::new();
        for (hit, by_moving) in hits.iter().zip(moving) {
            let Some(shape) = self.world.colliders.get(hit.collider) else {
                continue;
            };
            if shape.user_data == NOT_A_PIECE {
                continue;
            }
            let start = shape.user_data as usize;
            let at = shape.position().translation;
            if let Some(object) = start.checked_sub(self.pieces.len()) {
                self.land_furniture(object, at, hit.impulse, by_moving, events);
                continue;
            }
            self.pieces[start].touch = 0.25;
            let mass = self.structure.pieces[start].mass;
            // Things at rest also press on each other. Only what goes beyond that is a hit.
            let (moving, resting) = if self.standing(start) {
                (mass, mass * 3.0)
            } else {
                let all = self.world.bodies[self.pieces[start].body].mass();
                (all, all * 2.0)
            };
            let push = hit.impulse - resting * GRAVITY * STEP;
            if push <= 0.0 || (self.standing(start) && push < mass) {
                continue;
            }
            // Jammed rubble presses just as hard. It would loosen itself in every step, for ever.
            if by_moving && !self.standing(start) && push > moving * LOOSEN {
                loosen(&mut self.world.bodies[self.pieces[start].body]);
            }
            // Rubble that lies under a pile is pressed hard, but it did not land on anything.
            let speed = match self.before.get(index(self.pieces[start].body)) {
                Some(before) if !self.standing(start) => before.speed,
                _ => 0.0,
            };
            if push > moving * 0.3 && speed > LANDING_SPEED {
                let material = self.structure.pieces[start].material;
                events.push(Event::Impact {
                    at,
                    material,
                    energy: (push * push / (2.0 * moving)).min(moving * speed * speed / 2.0),
                });
            }
            self.shatter_from(
                start,
                push * SHATTER,
                &mut breaks_left,
                &mut broken,
                &mut touched,
            );
        }
        self.report_cracks(&broken, events);
        self.split(&touched);
    }

    fn shatter_from(
        &mut self,
        start: usize,
        mut energy: f32,
        breaks_left: &mut usize,
        broken: &mut Vec<usize>,
        touched: &mut Vec<RigidBodyHandle>,
    ) {
        self.repaint(start);
        let mut front = std::collections::VecDeque::from([start]);
        let mut seen = vec![start];
        while let Some(i) = front.pop_front() {
            for l in self.first_link[i]..self.first_link[i + 1] {
                let Link {
                    other,
                    bond,
                    stiffness,
                } = self.links[l];
                if stiffness == 0.0 || *breaks_left == 0 {
                    continue;
                }
                let state = &mut self.bonds[bond];
                let cost =
                    state.strength * self.structure.bonds[bond].tough * (1.0 - state.damage * 0.8);
                if energy < cost {
                    state.damage = (state.damage + 0.2 * energy / cost).min(0.95);
                    continue;
                }
                energy -= cost;
                *breaks_left -= 1;
                self.break_bond(bond);
                broken.push(bond);
                if !seen.contains(&other) {
                    seen.push(other);
                    front.push_back(other);
                }
                let body = self.pieces[i].body;
                if body != self.base && !touched.contains(&body) {
                    touched.push(body);
                }
            }
        }
    }

    /// Gives each part of a broken body a body of its own.
    fn split(&mut self, bodies: &[RigidBodyHandle]) {
        for &body in bodies {
            let mut groups = self.groups(|i| self.pieces[i].body == body);
            if groups.len() < 2 {
                continue;
            }
            // The largest part keeps the old body, because moving colliders costs time. Rapier
            // finds its new weight in the next step.
            groups.sort_by_key(|g| std::cmp::Reverse(g.len()));
            let pose = *self.world.bodies[body].position();
            for group in &groups[1..] {
                self.make_body(group, pose, Some(body));
            }
            self.world.bodies[body].wake_up(true);
            for &i in &groups[0] {
                self.pieces[i].group = groups[0].len();
            }
        }
    }

    fn measure_damage(&mut self) {
        let mut down = [0.0; 2];
        for (i, piece) in self.structure.pieces.iter().enumerate() {
            if piece.kind == PartKind::Footing {
                continue;
            }
            if self.pieces[i].patched {
                down[piece.owner.index()] += piece.mass;
                continue;
            }
            if self.standing(i) {
                continue;
            }
            let body = self.world.bodies[self.pieces[i].body].position();
            let moved = (piece.centre() - body.transform_point(piece.centre())).length();
            let upright = (body.rotation * Vector::Y).y;
            // Ground floors have nowhere to fall, so breaking them up counts too.
            if moved > 0.35 || upright < 0.85 || self.pieces[i].group < 4 {
                down[piece.owner.index()] += piece.mass;
            }
        }
        for (i, share) in self.damage_share.iter_mut().enumerate() {
            *share = share.max(down[i] / self.counted[i]);
        }
    }

    /// Where a piece is now.
    pub fn position(&self, i: usize) -> Pose {
        let (state, rest) = (&self.pieces[i], self.place_of(i));
        if self.standing(i) {
            let sunk = Vector::Y * (state.rest_sag - state.sag);
            return Pose::from_parts(rest.translation + sunk, rest.rotation);
        }
        let mut pose = *self.world.bodies[state.body].position() * rest;
        pose.translation -=
            self.world.bodies[state.body].position().rotation * Vector::Y * state.settle;
        pose
    }

    /// Where a piece is on the way from the step before (0) to the last step (1).
    pub fn position_between(&self, i: usize, blend: f32) -> Pose {
        let now = self.position(i);
        if self.standing(i) {
            return self.leaf_between(i, blend).unwrap_or(now);
        }
        let handle = self.pieces[i].body;
        let body = self.world.bodies[handle].position();
        self.body_between(handle, blend) * body.inverse() * now
    }

    /// Where a body is on the way from the step before (0) to the last step (1).
    fn body_between(&self, handle: RigidBodyHandle, blend: f32) -> Pose {
        let before = &self.before[index(handle)].pose;
        let body = self.world.bodies[handle].position();
        Pose::from_parts(
            before.translation.lerp(body.translation, blend),
            before.rotation.slerp(body.rotation, blend),
        )
    }

    /// Whether planks stand where this piece was.
    pub fn patched(&self, i: usize) -> bool {
        self.pieces[i].patched && self.standing(i)
    }

    /// How cracked a piece looks, from 0 to 1.
    pub fn cracks(&self, i: usize) -> f32 {
        self.links(i)
            .iter()
            .map(|l| {
                if l.stiffness == 0.0 {
                    1.0
                } else {
                    self.bonds[l.bond].damage * 0.8
                }
            })
            .fold(0.0, f32::max)
    }

    /// Bodies that are falling, rolling or sliding.
    pub fn moving_bodies(&self) -> usize {
        let bodies = self.world.bodies.iter();
        bodies.filter(|(h, body)| self.moves(*h, body)).count()
    }

    fn moves(&self, handle: RigidBodyHandle, body: &RigidBody) -> bool {
        body.is_dynamic() && !body.is_sleeping() && self.before[index(handle)].still < MOVING_STEPS
    }

    /// Whether a piece is part of a moving body.
    fn is_moving(&self, piece: ColliderHandle) -> bool {
        let body = self.world.colliders.get(piece).and_then(|c| c.parent());
        body.is_some_and(|body| self.moves(body, &self.world.bodies[body]))
    }
}
