//! Both houses as pieces joined by bonds, before anything moves.

use rapier3d::math::Vector;
use wars_levels::{House, Opening, Owner, Part, PartKind, Plot, Room, Rules};

use crate::{
    random::random,
    slab::{DOOR_THICKNESS, Faces, Slab, cut},
};

/// About how many pieces two large houses are cut into together. Small houses get fewer.
const MOST_PIECES: f32 = 1100.0;
/// Smallest and largest width of a piece, in metres.
const PIECE_SIZE: [f32; 2] = [0.55, 2.4];
/// Pieces this close together touch.
const REACH: f32 = 0.07;
/// Distance between the points that look for neighbours.
const PROBE: f32 = 0.17;
/// A piece this close to the border of a second room is part of the wall between them.
const SHARED: f32 = 0.2;

/// A fragment of a house. It keeps its shape for the whole fight.
#[derive(Clone, Debug)]
pub struct Piece {
    /// Whose house it belongs to.
    pub owner: Owner,
    pub slab: Slab,
    /// Index in [`crate::Sim::materials`].
    pub material: usize,
    pub kind: PartKind,
    /// The wall, floor or other part it was cut from, as an index in `House::parts`
    /// of that house.
    pub part: usize,
    /// The room it belongs to, as an index in [`crate::Sim::rooms`].
    pub room: usize,
    /// Rooms on the other side, if it is part of a wall between rooms.
    pub shared: Vec<usize>,
    /// The leaf of a door.
    pub door: bool,
    /// Kilograms.
    pub mass: f32,
    /// Half sizes of the box that stands in for it in the physics.
    pub half: Vector,
    /// Share of its normal strength, below 1 where the house is rotten or badly built.
    pub soundness: f32,
    /// Points on the underside that rest on soil, and the area each stands for.
    pub feet: Vec<Vector>,
    pub foot_area: f32,
}

impl Piece {
    pub fn centre(&self) -> Vector {
        self.slab.pose.translation
    }
}

/// Two pieces that hold on to each other.
#[derive(Clone, Copy, Debug)]
pub struct Bond {
    pub a: usize,
    pub b: usize,
    /// The middle of the area where they touch.
    pub at: Vector,
    pub area: f32,
    /// How much `a` lies above `b`: 1 on top, -1 below, 0 side by side.
    pub stacked: f32,
    /// Bonds inside a cluster are harder to break, which gives chunks of mixed sizes.
    pub tough: f32,
}

#[derive(Clone, Debug)]
pub struct Material {
    pub name: String,
    pub density: f32,
    pub safety: f32,
}

pub struct Structure {
    pub pieces: Vec<Piece>,
    pub bonds: Vec<Bond>,
    pub materials: Vec<Material>,
    /// The rooms of both houses, where they stand on the plot.
    pub rooms: Vec<(Owner, Room)>,
    /// Boxes in the ground that hold no soil.
    pub hollows: Vec<(Vector, Vector)>,
    /// Height of the roof of each house, by `Owner::index`.
    pub heights: [f32; 2],
}

impl Structure {
    /// `houses` are yours and the neighbour's.
    pub fn new(houses: [&House; 2], plot: &Plot, rules: &Rules) -> Self {
        let materials: Vec<Material> = rules
            .materials
            .iter()
            .map(|(name, m)| Material {
                name: name.clone(),
                density: m.density,
                safety: m.safety,
            })
            .collect();
        let parts = Owner::BOTH.map(|owner| plot.parts(owner, houses[owner.index()], rules));
        let size = piece_size(parts.iter().flatten());
        let mut pieces = Vec::new();
        let mut rooms = Vec::new();
        for (owner, (house, parts)) in Owner::BOTH.into_iter().zip(houses.iter().zip(&parts)) {
            let first = rooms.len();
            rooms.extend(house.rooms().into_iter().map(|mut room| {
                (room.min, room.max) = plot.place_box(owner, room.min, room.max);
                (owner, room)
            }));
            for (i, part) in parts.iter().enumerate() {
                let near = rooms_of(&part.id, &rooms, first);
                let soft = house.soft_spots.iter().find(|s| s.part == part.id);
                let soundness = soft.map_or(1.0, |s| s.strength);
                for slab in cut(i, parts, size) {
                    let material = materials
                        .iter()
                        .position(|m| m.name == slab.material)
                        .expect("known material");
                    let (room, shared) = find_room(slab.pose.translation, &near, &rooms);
                    let mut piece = Piece {
                        room,
                        shared,
                        owner,
                        mass: slab.volume() * materials[material].density,
                        half: slab.half_size(),
                        material,
                        kind: part.kind,
                        part: i,
                        door: part.opening == Some(Opening::Door)
                            && slab.thickness < DOOR_THICKNESS + 1e-3,
                        soundness,
                        feet: Vec::new(),
                        foot_area: 0.0,
                        slab,
                    };
                    if part.on_soil {
                        find_feet(&mut piece, part.min[1]);
                    }
                    pieces.push(piece);
                }
            }
        }
        let hollows = parts.iter().flat_map(|parts| hollows(parts));
        Self {
            hollows: hollows.collect(),
            bonds: find_bonds(&pieces),
            pieces,
            materials,
            rooms,
            heights: parts
                .each_ref()
                .map(|parts| parts.iter().map(|p| p.max[1]).fold(0.0, f32::max)),
        }
    }
}

/// Rooms in the same block or chimney as a part, among those from `first` on.
fn rooms_of(part: &str, rooms: &[(Owner, Room)], first: usize) -> Vec<usize> {
    let block = |id: &str| id.split('.').next().map(str::to_owned);
    (first..rooms.len())
        .filter(|&r| block(&rooms[r].1.id) == block(part))
        .collect()
}

/// The room closest to a point, and the others that are about as close. A roof lies on the room
/// below it, and a footing below the room it carries.
fn find_room(at: Vector, among: &[usize], rooms: &[(Owner, Room)]) -> (usize, Vec<usize>) {
    let distance = |r: usize| {
        let room = &rooms[r].1;
        at.distance(at.clamp(Vector::from(room.min), Vector::from(room.max)))
    };
    let floor = |r: usize| rooms[r].1.min[1];
    let nearest = among
        .iter()
        .copied()
        .min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
        .expect("every part is in a block or chimney with rooms");
    // Only sideways: the floor above belongs to one room alone.
    let shared = among.iter().copied().filter(|&r| {
        r != nearest && floor(r) == floor(nearest) && distance(r) < distance(nearest) + SHARED
    });
    (nearest, shared.collect())
}

/// Where the footings take the place of soil.
fn hollows(parts: &[Part]) -> Vec<(Vector, Vector)> {
    parts
        .iter()
        .filter(|p| p.min[1] < 0.0)
        .map(|p| (Vector::from(p.min), Vector::from(p.max)))
        .collect()
}

/// Picks a piece width that keeps the number of pieces within bounds.
fn piece_size<'a>(parts: impl Iterator<Item = &'a Part>) -> f32 {
    let area: f32 = parts
        .map(|p| {
            let mut size = [0, 1, 2].map(|i| p.max[i] - p.min[i]);
            size.sort_by(|a, b| b.total_cmp(a));
            size[0] * size[1]
        })
        .sum();
    (area / MOST_PIECES)
        .sqrt()
        .clamp(PIECE_SIZE[0], PIECE_SIZE[1])
}

/// Spreads points over the underside of a piece that stands on soil.
fn find_feet(piece: &mut Piece, bottom: f32) {
    let c = piece.centre();
    let reach = piece
        .slab
        .outline
        .iter()
        .map(|p| libm::hypotf(p[0], p[1]))
        .fold(0.0, f32::max)
        + piece.slab.thickness;
    let faces = piece.slab.faces();
    let step = 0.125;
    let n = (reach / step).ceil() as i32;
    let mut area = 0.0;
    for x in -n..=n {
        for z in -n..=n {
            let foot = Vector::new(
                c.x + (x as f32 + 0.5) * step,
                bottom,
                c.z + (z as f32 + 0.5) * step,
            );
            if !faces.contains(foot + Vector::Y * 0.02) {
                continue;
            }
            area += step * step;
            // A quarter of the points is enough to see the soil, which has 25 cm cells.
            if (x + z).rem_euclid(4) == 0 {
                piece.feet.push(foot);
            }
        }
    }
    if piece.feet.is_empty() && area > 0.0 {
        piece.feet.push(Vector::new(c.x, bottom, c.z));
    }
    piece.foot_area = area;
}

/// The box around some points: its lowest and its highest corner.
fn bounds(points: impl Iterator<Item = Vector>) -> (Vector, Vector) {
    let none = (
        Vector::splat(f32::INFINITY),
        Vector::splat(f32::NEG_INFINITY),
    );
    points.fold(none, |(low, high), p| (low.min(p), high.max(p)))
}

fn overlap(a: (Vector, Vector), b: (Vector, Vector)) -> bool {
    a.0.cmple(b.1).all() && b.0.cmple(a.1).all()
}

/// A piece while bonds are sought.
struct Shape {
    faces: Faces,
    /// With some room around the piece, more than any point that touches it needs.
    bounds: (Vector, Vector),
    /// Middle and square of the radius of a ball around all that it touches.
    ball: (Vector, f32),
}

impl Shape {
    fn new(slab: &Slab) -> Self {
        const ROOM: f32 = 0.15;
        let half = slab.thickness / 2.0;
        let corners = slab.outline.iter().flat_map(|p| {
            [-half, half].map(|z| slab.pose.transform_point(Vector::new(p[0], p[1], z)))
        });
        let (low, high) = bounds(corners);
        let far = |c: &[f32; 2]| Vector::new(c[0], c[1], half).length();
        let radius = slab.outline.iter().map(far).fold(0.0, f32::max) + REACH;
        Self {
            faces: slab.faces(),
            bounds: (low - Vector::splat(ROOM), high + Vector::splat(ROOM)),
            ball: (slab.pose.translation, radius * radius),
        }
    }
}

/// Pieces whose bounds overlap, each pair from low to high index and in this order.
fn close_pairs(shapes: &[Shape]) -> Vec<(usize, usize)> {
    // From front to back, most pieces are past each other after a few steps.
    let mut order: Vec<usize> = (0..shapes.len()).collect();
    order.sort_by(|&a, &b| shapes[a].bounds.0.z.total_cmp(&shapes[b].bounds.0.z));
    let mut pairs = Vec::new();
    for (n, &a) in order.iter().enumerate() {
        let one = shapes[a].bounds;
        for &b in &order[n + 1..] {
            if shapes[b].bounds.0.z > one.1.z {
                break;
            }
            if overlap(one, shapes[b].bounds) {
                pairs.push((a.min(b), a.max(b)));
            }
        }
    }
    pairs.sort_unstable();
    pairs
}

/// Finds which pieces touch by feeling around each one with points just outside its faces.
fn find_bonds(pieces: &[Piece]) -> Vec<Bond> {
    let shapes: Vec<Shape> = pieces.iter().map(|p| Shape::new(&p.slab)).collect();
    let pairs = close_pairs(&shapes);
    // The other piece of each pair, from low to high index, and the number of the pair.
    let mut near: Vec<Vec<(usize, usize)>> = vec![Vec::new(); pieces.len()];
    for (n, &(a, b)) in pairs.iter().enumerate() {
        near[b].push((a, n));
    }
    for (n, &(a, b)) in pairs.iter().enumerate() {
        near[a].push((b, n));
    }

    // For each pair: the area each side feels, and the sums of the directions from low to high
    // index and of the places, both by area.
    let mut contacts = vec![([0.0f32; 2], Vector::ZERO, Vector::ZERO); pairs.len()];
    let mut here = Vec::new();
    for (i, piece) in pieces.iter().enumerate() {
        feel(&piece.slab, &shapes[i].faces, |points, normal, area| {
            // Few pieces are close to any one face.
            let face = bounds(points.iter().copied());
            here.clear();
            here.extend(
                near[i]
                    .iter()
                    .filter(|(j, _)| overlap(shapes[*j].bounds, face)),
            );
            for &point in points {
                let found = here
                    .iter()
                    .filter_map(|&(j, pair)| {
                        let Shape { faces, ball, .. } = &shapes[j];
                        if ball.0.distance_squared(point) >= ball.1 {
                            return None;
                        }
                        Some((j, pair, faces.distance_below(REACH, point)?))
                    })
                    .min_by(|a, b| a.2.total_cmp(&b.2));
                let Some((j, pair, _)) = found else {
                    continue;
                };
                let contact = &mut contacts[pair];
                contact.0[usize::from(i > j)] += area;
                contact.1 += if i < j { normal } else { -normal } * area;
                contact.2 += point * area;
            }
        });
    }
    pairs
        .into_iter()
        .zip(contacts)
        .filter_map(|((a, b), (area, normal, places))| {
            let at = places / (area[0] + area[1]);
            let area = area[0].max(area[1]);
            if area < 0.002 {
                return None;
            }
            let same = pieces[a].slab.cluster == pieces[b].slab.cluster
                && pieces[a].material == pieces[b].material;
            let uneven = 0.85 + 0.3 * random(a as i32, b as i32, 5);
            Some(Bond {
                a,
                b,
                at,
                area,
                stacked: -normal.normalize_or_zero().y,
                tough: if same { 2.2 } else { 1.0 } * uneven,
            })
        })
        .collect()
}

/// Calls `touch` for every face of a slab with points just outside it, with the way out, and with
/// the area that each point stands for.
fn feel(slab: &Slab, faces: &Faces, mut touch: impl FnMut(&[Vector], Vector, f32)) {
    const GAP: f32 = 0.03;
    let half = slab.thickness / 2.0;
    let mut points = Vec::new();
    let place = |local: Vector, normal: Vector| slab.pose.transform_point(local + normal * GAP);
    let layers = (slab.thickness / PROBE).ceil().max(1.0) as i32;
    let depth = slab.thickness / layers as f32;
    for (i, a) in slab.outline.iter().enumerate() {
        let b = slab.outline[(i + 1) % slab.outline.len()];
        let edge = [b[0] - a[0], b[1] - a[1]];
        let length = libm::hypotf(edge[0], edge[1]);
        if length < 0.02 {
            continue;
        }
        let normal = Vector::new(edge[1] / length, -edge[0] / length, 0.0);
        let steps = (length / PROBE).ceil() as i32;
        points.clear();
        for s in 0..steps {
            let t = (s as f32 + 0.5) / steps as f32;
            for layer in 0..layers {
                let z = (layer as f32 + 0.5) * depth - half;
                let point = Vector::new(a[0] + edge[0] * t, a[1] + edge[1] * t, z);
                points.push(place(point, normal));
            }
        }
        let area = length / steps as f32 * depth;
        touch(&points, slab.pose.rotation * normal, area);
    }
    let flat = |p: &[f32; 2]| Vector::new(p[0], p[1], 0.0);
    let (low, high) = bounds(slab.outline.iter().map(flat));
    let steps = |low: f32, high: f32| (low / PROBE).floor() as i32..=(high / PROBE).ceil() as i32;
    let mut inside = Vec::new();
    for x in steps(low.x, high.x) {
        for y in steps(low.y, high.y) {
            let p = Vector::new(x as f32 * PROBE, y as f32 * PROBE, 0.0);
            if faces.contains(slab.pose.transform_point(p)) {
                inside.push(p);
            }
        }
    }
    for side in [-Vector::Z, Vector::Z] {
        points.clear();
        points.extend(inside.iter().map(|&p| place(p + side * half, side)));
        touch(&points, slab.pose.rotation * side, PROBE * PROBE);
    }
}

#[cfg(test)]
mod tests {
    use wars_levels::campaign;

    use super::*;

    fn twice(house: &House, rules: &Rules) -> Structure {
        Structure::new([house, house], &Plot::new([house, house], rules), rules)
    }

    /// Pieces that hang on to something that stands on soil.
    fn held(s: &Structure) -> usize {
        let mut seen: Vec<bool> = s.pieces.iter().map(|p| p.foot_area > 0.0).collect();
        loop {
            let before = seen.iter().filter(|s| **s).count();
            for b in &s.bonds {
                let any = seen[b.a] || seen[b.b];
                (seen[b.a], seen[b.b]) = (any, any);
            }
            let now = seen.iter().filter(|s| **s).count();
            if now == before {
                return now;
            }
        }
    }

    #[test]
    fn every_piece_of_every_house_is_connected_to_the_ground() {
        let c = campaign().expect("levels load");
        for house in &c.houses {
            let s = twice(house, &c.rules);
            assert_eq!(held(&s), s.pieces.len(), "{}", house.id);
            assert!(
                s.pieces.len() < 2500,
                "{} has {} pieces",
                house.id,
                s.pieces.len()
            );
        }
    }

    #[test]
    fn pieces_weigh_about_what_the_level_data_says() {
        let c = campaign().expect("levels load");
        for house in &c.houses {
            let expected: f32 = house
                .parts(&c.rules)
                .iter()
                .map(|p| p.volume() * c.rules.materials[&p.material].density * 2.0)
                .sum();
            let mass: f32 = twice(house, &c.rules).pieces.iter().map(|p| p.mass).sum();
            assert!(
                (0.75..1.35).contains(&(mass / expected)),
                "{}: {mass} against {expected}",
                house.id
            );
        }
    }

    #[test]
    fn soft_spots_weaken_their_own_part_only() {
        let c = campaign().expect("levels load");
        let house = c
            .houses
            .iter()
            .find(|h| !h.soft_spots.is_empty())
            .expect("one has some");
        let parts = house.parts(&c.rules);
        for piece in twice(house, &c.rules).pieces {
            let soft = house
                .soft_spots
                .iter()
                .find(|s| s.part == parts[piece.part].id);
            assert_eq!(piece.soundness, soft.map_or(1.0, |s| s.strength));
        }
    }

    #[test]
    fn a_wall_stands_on_its_floor() {
        let c = campaign().expect("levels load");
        let s = twice(&c.houses[0], &c.rules);
        let stands = s.bonds.iter().any(|b| {
            let (a, b, up) = (&s.pieces[b.a], &s.pieces[b.b], b.stacked);
            (a.kind == PartKind::Wall && b.kind == PartKind::Floor && up > 0.9)
                || (a.kind == PartKind::Floor && b.kind == PartKind::Wall && up < -0.9)
        });
        assert!(stands);
    }
}
