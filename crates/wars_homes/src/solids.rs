//! What people run into besides walls and large furniture: rails, small furniture, trees, hedges and
//! what else stands in the garden. The shapes come from the models, so new things need no numbers.

use std::collections::{BTreeMap, HashMap};

use glam::{Quat, Vec2, Vec3};
use wars_art::garden::Lot;
use wars_art::home::Home;
use wars_art::mesh::Mesh;
use wars_core::Owner;
use wars_levels::{House, Plot};

/// Heights between which a person has a body, above their feet. People step over what is lower.
const LOW: f32 = 0.35;
const HIGH: f32 = 1.75;
/// Leaves and flowers at the edge give way, in metres.
const SOFT: f32 = 0.05;
/// Lowest thing that is in anybody's way.
const LEAST: f32 = 0.45;
/// What reaches out of the outer walls by less than this is in nobody's way.
const OUTSIDE: f32 = 0.2;

/// An upright box with rounded corners, on the plot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub middle: Vec3,
    pub half: Vec3,
    /// Turn to the left, in radians.
    pub yaw: f32,
    /// Radius of its upright edges.
    pub edge: f32,
    /// The place in the house that it is fixed to. Without one it stands on the lawn.
    pub hold: Option<Vec3>,
}

/// Everything in the way of people in and around one house.
#[must_use]
pub fn solids(home: &Home, house: &House, plot: &Plot, owner: Owner) -> Vec<Solid> {
    let place = |at: Vec3| Vec3::from(plot.place(owner, at.to_array()));
    let [west, back, east, front] = house.outline();
    // Sills, frames and lamps stay so close to the wall that they are in nobody's way.
    let sticks_out = |s: &Solid| {
        let (lo, hi) = (s.middle - s.half, s.middle + s.half);
        let out = (west - lo.x).max(hi.x - east).max(back - lo.z);
        out.max(hi.z - front) > OUTSIDE
    };
    let mut all = Vec::new();
    for f in &home.fittings {
        // The mesh stands in its place already. What is outside stands on the lawn.
        let foot = match (f.blocks, f.inside, f.mesh.bounds()) {
            (true, _, Some((lo, _))) => lo.y,
            (false, false, Some(_)) => 0.0,
            _ => continue,
        };
        let parts = parts(&f.mesh, foot).into_iter();
        all.extend(
            parts
                .filter(|part| f.blocks || sticks_out(part))
                .map(|part| Solid {
                    middle: place(part.middle),
                    hold: Some(place(f.hold)),
                    ..part
                }),
        );
    }

    let lot = lot(home, house, plot, owner);
    let mut stand = |mesh: &Mesh, at: Vec2, yaw: f32| {
        all.extend(parts(mesh, 0.0).into_iter().map(|part| Solid {
            middle: Quat::from_rotation_y(yaw) * part.middle + Vec3::new(at.x, 0.0, at.y),
            yaw,
            ..part
        }));
    };
    for thing in &home.things {
        let (at, yaw) = lot.on_plot(thing.at.into(), thing.yaw);
        stand(&thing.mesh, at, yaw);
    }
    for one in lot.planted((plot.half[0], plot.half[1])) {
        stand(&one.mesh, one.at, one.yaw);
    }
    all
}

/// The garden around a house, as the renderer lays it out.
#[must_use]
pub fn lot<'a>(home: &'a Home, house: &House, plot: &Plot, owner: Owner) -> Lot<'a> {
    let [west, back, east, front] = house.outline();
    Lot {
        // The garden leaves room for a house around the middle.
        house: (2.0 * east.max(-west), 2.0 * front.max(-back)),
        grounds: &home.grounds,
        middle: plot.middle[owner.index()] * owner.sign(),
    }
}

/// Boxes around the parts of a mesh that a person who stands at the height `foot` can touch. Two
/// posts are two boxes, so that you can walk between them.
fn parts(mesh: &Mesh, foot: f32) -> Vec<Solid> {
    let (low, high) = (foot + LOW, foot + HIGH);
    let mut touched: BTreeMap<usize, Vec<Vec3>> = BTreeMap::new();
    let pieces = pieces(mesh);
    for t in mesh.indices.chunks_exact(3) {
        let corners = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize].position());
        for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (corners[a], corners[b])) {
            let mut add = |p| touched.entry(pieces[t[0] as usize]).or_default().push(p);
            if (low..=high).contains(&a.y) {
                add(a);
            }
            // Where the edge passes the lowest and the highest place.
            for y in [low, high] {
                if (a.y < y) != (b.y < y) {
                    add(a.lerp(b, (y - a.y) / (b.y - a.y)));
                }
            }
        }
    }
    let mut groups: Vec<(Vec3, Vec3, Vec<Vec3>)> = touched
        .into_values()
        .map(|points| {
            let start = (Vec3::INFINITY, Vec3::NEG_INFINITY);
            let (lo, hi) = points
                .iter()
                .fold(start, |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            (lo, hi, points)
        })
        .collect();
    // Leaves and branches make one crown, and planks one chest.
    let mut i = 0;
    while i < groups.len() {
        let (lo, hi) = (groups[i].0, groups[i].1);
        let area = |lo: Vec3, hi: Vec3| {
            // Nobody fits through a narrow gap.
            let size = hi - lo + Vec3::splat(0.3);
            size.x * size.z
        };
        let fits = |(_, other): &(usize, &(Vec3, Vec3, Vec<Vec3>))| {
            let both = area(lo.min(other.0), hi.max(other.1));
            both < 1.1 * (area(lo, hi) + area(other.0, other.1))
        };
        let mut others = groups.iter().enumerate().skip(i + 1);
        if let Some(k) = others.find(fits).map(|(k, _)| k) {
            let other = groups.swap_remove(k);
            let one = &mut groups[i];
            *one = (
                one.0.min(other.0),
                one.1.max(other.1),
                std::mem::take(&mut one.2),
            );
            one.2.extend(other.2);
            // It is larger now, so all others get another chance.
            i = 0;
        } else {
            i += 1;
        }
    }
    let tall = groups.iter().filter(|(_, hi, _)| hi.y - foot >= LEAST);
    tall.map(|(lo, hi, points)| {
        // From the lowest place that people touch it goes on to the floor.
        let lo = if lo.y < low + 0.05 {
            lo.with_y(foot)
        } else {
            *lo
        };
        let middle = (lo + hi) * 0.5;
        let half = (hi - lo) * 0.5;
        // How far the farthest point is out, if the box were the inside of an oval.
        let out = |p: &Vec3| {
            let way = (*p - middle) / half.max(Vec3::splat(1e-3));
            way.x.hypot(way.z)
        };
        let round = points.iter().map(out).fold(0.0, f32::max) < 1.15;
        let soft = |half: f32| half - SOFT.min(half * 0.5);
        let half = Vec3::new(soft(half.x), half.y, soft(half.z));
        Solid {
            middle,
            half,
            yaw: 0.0,
            edge: if round { half.x.min(half.z) } else { 0.0 },
            hold: None,
        }
    })
    .collect()
}

/// For each vertex, the number of the connected piece of the mesh that it is on.
fn pieces(mesh: &Mesh) -> Vec<usize> {
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    let mut of: Vec<usize> = (0..mesh.vertices.len()).collect();
    // Faces with a hard edge between them have vertices of their own at the same place.
    let mut same = HashMap::new();
    for (i, vertex) in mesh.vertices.iter().enumerate() {
        let place = (vertex.position() * 1000.0).round().as_ivec3();
        of[i] = *same.entry(place).or_insert(i);
    }
    for t in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| root(&mut of, i as usize));
        of[b] = a;
        let c = root(&mut of, c);
        of[c] = a;
    }
    (0..of.len()).map(|i| root(&mut of, i)).collect()
}
