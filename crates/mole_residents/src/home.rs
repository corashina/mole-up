//! What the residents know about their house: its walls, its doors and where to wait outside.

use glam::Vec2;
use mole_levels::{Block, Foundation, House, Opening, Part, PartKind, Rules};

use crate::garden::{Ground, Way};
use crate::random::Random;

/// Half the width of a person, in metres.
pub const BODY: f32 = 0.25;
/// Height of the walking surface above the bottom of a floor.
const FLOOR: f32 = 0.2;
/// Narrower walls have no real door, only a mark. The same as in the simulation.
const NARROW: f32 = 1.4;
/// Half the width of a door.
const DOOR: f32 = 0.5;
/// People live at most this far from the door, in metres of walking. The door is their only way out.
const NEAREST_DOOR: f32 = 1.0;
const FURTHEST_DOOR: f32 = 4.5;
/// Metres between two people when the level starts, and when they stand outside.
const APART: f32 = 1.1;
/// Metres from the fence, where trees and hedges stand.
const FENCE: f32 = 2.6;
/// Metres that the residents keep from places that others need.
const FROM_PATROL: f32 = 1.5;
const FROM_MOLE_START: f32 = 5.0;
const FROM_VIEWPOINT: f32 = 2.5;
/// A door that is wide open, in radians.
const WIDE: f32 = 1.9;

/// A door of the house. It opens when someone runs through it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Doorway {
    /// The wall with this door, as an index in `House::parts`.
    pub part: usize,
    /// The upright line that the door turns around, at its lowest point.
    pub hinge: [f32; 3],
    /// How far it has turned around `y`, in radians. 0 is shut.
    pub turned: f32,
    pub(crate) middle: Vec2,
    /// The sign of the turn that opens it to the outside.
    side: f32,
}

impl Doorway {
    pub(crate) fn is_shut(&self) -> bool {
        self.turned == 0.0
    }

    pub(crate) fn swing(&mut self, by: f32) {
        self.turned = self.side * (self.turned.abs() + by).min(WIDE);
    }
}

pub struct Home {
    pub ground: Ground,
    pub doors: Vec<Doorway>,
    /// Outlines of the parts of the house, and the height of their ground floor.
    floors: Vec<(Vec2, Vec2, f32)>,
    /// Where everybody goes, and the way there.
    pub meeting: Vec2,
    pub way: Way,
}

fn outline(block: &Block) -> (Vec2, Vec2) {
    let (at, half) = (Vec2::from(block.at), Vec2::from(block.size) / 2.0);
    (at - half, at + half)
}

/// Height of the ground floor above the lawn.
fn floor(block: &Block) -> f32 {
    match block.foundation {
        Foundation::Stilts { height, .. } => height + FLOOR,
        _ => FLOOR,
    }
}

fn flat([x, _, z]: [f32; 3]) -> Vec2 {
    Vec2::new(x, z)
}

/// Metres from a point to a box, 0 inside it.
fn gap(at: Vec2, (min, max): (Vec2, Vec2)) -> f32 {
    at.distance(at.clamp(min, max))
}

fn distance_to_line(at: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    let t = (at - a).dot(along) / along.length_squared().max(1e-6);
    at.distance(a + along * t.clamp(0.0, 1.0))
}

impl Home {
    /// `None` if the house has no door.
    pub fn new(house: &House, rules: &Rules) -> Option<Self> {
        let parts = house.parts(rules);
        let floors: Vec<_> = house
            .blocks
            .iter()
            .map(|b| {
                let (min, max) = outline(b);
                (min, max, floor(b))
            })
            .collect();
        let mut home = Self {
            ground: ground(house, &parts, &floors),
            doors: Vec::new(),
            floors,
            meeting: Vec2::ZERO,
            way: Way::default(),
        };
        for (index, part) in parts.iter().enumerate() {
            home.doors.extend(home.doorway(index, part));
        }
        for door in &home.doors {
            // The door is the one gap in the wall. Its edges stay closed, so nobody clips the frame.
            let through = Vec2::splat(DOOR - BODY);
            let deep = Vec2::splat(0.8);
            let (a, b) = if door.runs_along_x() {
                (Vec2::new(through.x, deep.y), door.middle)
            } else {
                (Vec2::new(deep.x, through.y), door.middle)
            };
            home.ground.set(b - a, b + a, true);
        }
        let front = home.front_step()?;
        home.meeting = home.meeting_place(house, front);
        home.way = home.ground.way_to(home.meeting);
        Some(home)
    }

    /// How high feet are at a point, while the house stands.
    pub fn height(&self, at: Vec2) -> f32 {
        let inside = self.floors.iter().find(|f| gap(at, (f.0, f.1)) == 0.0);
        inside.map_or(0.0, |f| f.2)
    }

    pub fn is_inside(&self, at: Vec2) -> bool {
        self.height(at) > 0.0
    }

    /// Metres from the outer walls.
    pub fn away(&self, at: Vec2) -> f32 {
        let gaps = self.floors.iter().map(|f| gap(at, (f.0, f.1)));
        gaps.fold(f32::INFINITY, f32::min)
    }

    /// The middle of the nearest part of the house.
    pub fn house_from(&self, at: Vec2) -> Vec2 {
        let nearest = self
            .floors
            .iter()
            .min_by(|a, b| gap(at, (a.0, a.1)).total_cmp(&gap(at, (b.0, b.1))));
        nearest.map_or(Vec2::ZERO, |f| f.0.midpoint(f.1))
    }

    fn doorway(&self, index: usize, part: &Part) -> Option<Doorway> {
        let (min, max) = (flat(part.min), flat(part.max));
        let size = max - min;
        if part.opening != Some(Opening::Door) || size.max_element() < NARROW {
            return None;
        }
        let middle = min.midpoint(max);
        let along = if size.x > size.y { Vec2::X } else { Vec2::Y };
        let across = Vec2::new(along.y, along.x);
        let outward = if self.is_inside(middle + across) {
            -across
        } else {
            across
        };
        let hinge = middle - along * DOOR;
        // A turn around y takes x to -z, and z to x.
        let side = Vec2::new(along.y, -along.x).dot(outward);
        Some(Doorway {
            part: index,
            hinge: [hinge.x, part.min[1], hinge.y],
            turned: 0.0,
            middle,
            side,
        })
    }

    /// Just outside the first door that has open lawn before it.
    fn front_step(&self) -> Option<Vec2> {
        let around = |door: &Doorway| {
            let ways = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
            let steps = ways.map(|way| door.middle + way);
            let mut out = steps.into_iter().filter(|at| !self.is_inside(*at));
            out.find(|at| self.ground.is_clear(door.middle, *at))
        };
        self.doors.iter().find_map(around)
    }

    /// A safe spot with a good view, not far from the door and not in anybody's way.
    fn meeting_place(&self, house: &House, front: Vec2) -> Vec2 {
        let height = |b: &Block| b.storeys as f32 * b.storey_height + b.roof.height;
        let tallest = house.blocks.iter().map(height).fold(0.0, f32::max);
        let safe = 4.0 + 0.6 * tallest;
        let edge = Vec2::from(house.ground.plot) / 2.0 - FENCE;
        let way = self.ground.way_to(front);
        let start = Vec2::from(house.start);
        let score = |at: Vec2| {
            let walk = self.ground.metres(&way, at)?;
            let short = |distance: f32, wanted: f32| (wanted - distance).max(0.0);
            let patrols = house.guards.iter().flat_map(|g| {
                let next = g.patrol.iter().cycle().skip(1);
                g.patrol.iter().zip(next)
            });
            let patrol = patrols
                .map(|(a, b)| distance_to_line(at, Vec2::from(*a), Vec2::from(*b)))
                .fold(f32::INFINITY, f32::min);
            let views = house.viewpoints.iter();
            let view = views
                .map(|v| at.distance(Vec2::from(*v)))
                .fold(f32::INFINITY, f32::min);
            Some(
                -walk * 0.3
                    - short(self.away(at), safe) * 3.0
                    - short(patrol, FROM_PATROL) * 2.0
                    - short(view, FROM_VIEWPOINT)
                    - short(at.distance(start), FROM_MOLE_START) * 2.0,
            )
        };
        let places = self.ground.open_places();
        let lawn = places.filter(|at| at.abs().cmplt(edge).all() && !self.is_inside(*at));
        lawn.filter_map(|at| Some((score(at)?, at)))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(front, |best| best.1)
    }

    /// Places outside for this many people, in a loose group with a view of the house.
    pub fn standing_places(&self, count: usize) -> Vec<Vec2> {
        let view = (self.house_from(self.meeting) - self.meeting).normalize_or(Vec2::Y);
        let side = view.perp();
        // The first stand in front, side by side, and the others look over their shoulders.
        let spots = (0..60).map(|i| {
            let (row, column) = (i / 3, i % 3);
            let column = [0.0, 1.0, -1.0][column] + if row % 2 == 0 { 0.0 } else { 0.5 };
            self.meeting + (side * column * 1.15 - view * row as f32) * APART
        });
        let mut places: Vec<Vec2> = spots
            .filter(|at| self.ground.is_clear(self.meeting, *at))
            .take(count)
            .collect();
        places.resize(count, self.meeting);
        places
    }

    /// Rooms with a door to the garden, a few steps from it. Everybody starts there.
    pub fn living_places(&self, count: usize, random: &mut Random) -> Vec<Vec2> {
        let Some(door) = self.doors.first() else {
            return Vec::new();
        };
        let way = self.ground.way_to(door.middle);
        let near = NEAREST_DOOR..FURTHEST_DOOR;
        let mut free: Vec<Vec2> = self
            .ground
            .open_places()
            .filter(|at| self.is_inside(*at))
            .filter(|at| {
                self.ground
                    .metres(&way, *at)
                    .is_some_and(|m| near.contains(&m))
            })
            .collect();
        let mut places = Vec::new();
        while places.len() < count && !free.is_empty() {
            let place = free[random.below(free.len())];
            places.push(place);
            free.retain(|at| at.distance(place) > APART);
        }
        places
    }
}

impl Doorway {
    fn runs_along_x(&self) -> bool {
        self.hinge[2] == self.middle.y
    }
}

/// Everything that stands in the way of a person, but with the doors still closed.
fn ground(house: &House, parts: &[Part], floors: &[(Vec2, Vec2, f32)]) -> Ground {
    let plot = Vec2::from(house.ground.plot);
    let mut ground = Ground::new(plot - 2.0 * Vec2::splat(BODY));
    let body = Vec2::splat(BODY);
    for part in parts {
        let (min, max) = (flat(part.min), flat(part.max));
        let middle = min.midpoint(max);
        let floor = floors.iter().find(|f| gap(middle, (f.0, f.1)) == 0.0);
        let knee = floor.map_or(FLOOR, |f| f.2) + 0.5;
        let stands = matches!(part.kind, PartKind::Wall | PartKind::Chimney);
        if stands && part.min[1] < knee && part.max[1] > knee {
            ground.close(min - body, max + body);
        }
    }
    for [west, north, east, south] in &house.obstacles {
        let (min, max) = (Vec2::new(*west, *north), Vec2::new(*east, *south));
        ground.close(min - body, max + body);
    }
    ground
}
