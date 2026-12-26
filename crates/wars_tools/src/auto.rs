//! Machines that aim by themselves. They shoot at random places of the other house.

use glam::Vec3;
use wars_core::Owner;

use crate::{World, scramble};

/// The other house, seen from the middle of the fence: half its width, and where it begins and
/// ends, in metres.
const WIDTH: f32 = 4.8;
const DEPTH: [f32; 2] = [8.2, 15.8];
/// The heights that straight shots go for, in metres.
const HEIGHTS: [f32; 2] = [0.7, 5.6];
/// Higher than every roof, in metres.
const SKY: f32 = 14.0;
/// What lies lower than this is rubble, in metres.
const RUBBLE: f32 = 0.5;
const TRIES: u32 = 8;
/// Share of the shots that go for a cardboard house.
const FOOLED: f32 = 1.0 / 3.0;

/// How a shot reaches a house.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// From above, onto the roof or whatever is left below it.
    Above,
    /// Straight, into the first wall in the way.
    Straight,
    /// Over the lawn, into the foot of a wall.
    Low,
}

/// Gives random numbers that are the same in every run of a fight.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dice {
    seed: u32,
    rolls: u32,
    /// Where every machine shoots instead of at a random place, by the owner of the house.
    pub fixed: [Option<Vec3>; 2],
    /// Shots at one place before the next, and the last place with the shots so far. Also by the
    /// owner of the house.
    pub stares: [u32; 2],
    last: [Option<(Vec3, u32)>; 2],
    /// The cardboard houses, also by their owner.
    pub decoys: [Option<Vec3>; 2],
}

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self {
            // Another row of numbers than those that tools make from the same seed.
            seed: scramble(seed, 0x00d1_ce00),
            rolls: 0,
            fixed: [None; 2],
            stares: [1; 2],
            last: [None; 2],
            decoys: [None; 2],
        }
    }

    /// Whether every machine shoots at one place of this person's house.
    pub fn is_fixed(&self, foe: Owner) -> bool {
        self.fixed[foe.index()].is_some()
    }

    /// From 0 to 1.
    pub fn roll(&mut self) -> f32 {
        self.rolls += 1;
        (scramble(self.seed, self.rolls) >> 8) as f32 / 16_777_216.0
    }

    /// A random place of the house of `foe` that still stands, for a machine that shoots from
    /// `from`.
    pub fn place(
        &mut self,
        world: &(impl World + ?Sized),
        foe: Owner,
        from: Vec3,
        reach: Reach,
    ) -> Option<Vec3> {
        let side = foe.index();
        if let Some(place) = self.fixed[side] {
            return Some(place);
        }
        if let Some(decoy) = self.decoys[side]
            && self.roll() < FOOLED
        {
            return Some(decoy);
        }
        if let Some((place, shots)) = &mut self.last[side]
            && *shots < self.stares[side]
        {
            *shots += 1;
            if let Some(at) = again(world, foe, from, reach, *place) {
                return Some(at);
            }
        }
        let place = random_place(world, foe, from, reach, || self.roll())?;
        self.last[side] = Some((place, 1));
        Some(place)
    }
}

/// A random place of the house of `foe` that still stands, for a machine that shoots from `from`.
/// `roll` gives a new number from 0 to 1 each time.
fn random_place(
    world: &(impl World + ?Sized),
    foe: Owner,
    from: Vec3,
    reach: Reach,
    mut roll: impl FnMut() -> f32,
) -> Option<Vec3> {
    let mut between = |[low, high]: [f32; 2]| low + (high - low) * roll();
    (0..TRIES).find_map(|_| {
        let (x, z) = (between([-WIDTH, WIDTH]), between(DEPTH) * foe.sign());
        let (start, end) = match reach {
            Reach::Above => (Vec3::new(x, SKY, z), Vec3::new(x, 0.0, z)),
            Reach::Straight => (from, Vec3::new(x, between(HEIGHTS), z)),
            Reach::Low => (from.with_y(0.8), Vec3::new(x, 0.8, z)),
        };
        let at = world.ray(start, end)?;
        stands(at, foe).then_some(at)
    })
}

/// Whatever stands now where somebody has shot before.
fn again(
    world: &(impl World + ?Sized),
    foe: Owner,
    from: Vec3,
    reach: Reach,
    place: Vec3,
) -> Option<Vec3> {
    // From above, or into the first thing in the way.
    let (start, end) = match reach {
        Reach::Above => (place.with_y(SKY), place),
        Reach::Straight => (from, place),
        Reach::Low => (from.with_y(0.8), place.with_y(0.8)),
    };
    let on = end + (end - start).normalize_or_zero() * 8.0;
    world.ray(start, on).filter(|at| stands(*at, foe))
}

/// Something that stands no more than a few steps from a place.
pub(crate) fn close_to(
    world: &(impl World + ?Sized),
    foe: Owner,
    from: Vec3,
    reach: Reach,
    place: Vec3,
) -> Option<Vec3> {
    /// In metres.
    const CLOSE: f32 = 2.2;
    let sides = [
        Vec3::ZERO,
        Vec3::X,
        -Vec3::X,
        -Vec3::Y,
        Vec3::Z * foe.sign(),
    ];
    sides.into_iter().find_map(|aside| {
        let at = again(world, foe, from, reach, place + aside * 0.9)?;
        let way = at - place;
        // The roof is above a wall, and its foot below it.
        let far = match reach {
            Reach::Straight => way.length(),
            Reach::Above | Reach::Low => libm::hypotf(way.x, way.z),
        };
        (far < CLOSE).then_some(at)
    })
}

/// What stands closest to a place of the lawn below it, seen from above.
pub(crate) fn nearest_above(world: &dyn World, foe: Owner, place: Vec3) -> Option<Vec3> {
    /// Metres between two tries, and how many there are to each side.
    const STRIDE: f32 = 1.2;
    const TRIES: i32 = 8;
    let steps = || (-TRIES..=TRIES).map(|n| n as f32 * STRIDE);
    let mut places: Vec<_> = steps()
        .flat_map(|x| steps().map(move |z| Vec3::new(x, 0.0, z)))
        .collect();
    places.sort_by(|a, b| a.length().total_cmp(&b.length()));
    places.into_iter().find_map(|aside| {
        again(
            world,
            foe,
            Vec3::ZERO,
            Reach::Above,
            place.with_y(0.0) + aside,
        )
    })
}

/// The way out of a wall or a roof at a place, along the closest of the straight directions.
pub(crate) fn facing(world: &impl World, foe: Owner, at: Vec3) -> Vec3 {
    let front = Vec3::Z * -foe.sign();
    let far = |out: &Vec3| {
        let seen = world.ray(at + *out * 0.6, at - *out * 0.4);
        seen.map_or(f32::INFINITY, |seen| seen.distance(at))
    };
    let all = [front, Vec3::Y, Vec3::X, -Vec3::X];
    all.into_iter()
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .unwrap_or(front)
}

/// Whether a place is on the house and not on rubble or the lawn.
pub(crate) fn stands(at: Vec3, foe: Owner) -> bool {
    Owner::of_side(at.z) == foe && at.z.abs() > DEPTH[0] - 1.2 && at.y > RUBBLE
}
