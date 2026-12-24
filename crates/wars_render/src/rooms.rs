//! Furniture in four versions. Rooms near the eye show every cup and drawer. Farther rooms show
//! copies without small things and with fewer corners, because nobody can tell from there.

use std::collections::HashMap;
use std::ops::Range;

use glam::Vec3;
use wars_art::home::Home;
use wars_art::mesh::Mesh;

/// A copy for rooms at a distance, in metres.
struct Level {
    /// Rooms farther from the eye than this use the copy.
    from: f32,
    /// Parts smaller than this are left out.
    small: f32,
    /// Corners closer to each other than this become one.
    cell: f32,
}

const LEVELS: [Level; 3] = [
    Level {
        from: 4.5,
        small: 0.3,
        cell: 0.11,
    },
    Level {
        from: 9.0,
        small: 0.5,
        cell: 0.2,
    },
    Level {
        from: 15.0,
        small: 0.8,
        cell: 0.3,
    },
];

/// How much more a metre up or down counts than a metre along the floor, in a house with holes and
/// in a whole one, where one sees another floor only from the stairs.
const STOREY: [f32; 2] = [4.0, 8.0];

/// Furniture that has moved farther than this lies in a heap, in metres.
const HEAP: f32 = 1.0;

/// The furniture of one room, as triangles in the mesh of the house.
#[derive(Clone, Debug)]
pub struct Furnished {
    lo: Vec3,
    hi: Vec3,
    /// In full, then the copy of each level.
    versions: [Range<u32>; LEVELS.len() + 1],
    /// Pieces of the house that hold the furniture.
    holders: Vec<usize>,
    /// How far the farthest of them has moved.
    pub moved: f32,
}

impl Furnished {
    pub fn new(full: Range<u32>, mut holders: Vec<usize>) -> Self {
        holders.sort_unstable();
        holders.dedup();
        Self {
            lo: Vec3::MAX,
            hi: Vec3::MIN,
            versions: std::array::from_fn(|_| full.clone()),
            holders,
            moved: 0.0,
        }
    }

    /// Takes over how far each piece of the house has moved.
    pub fn follow(&mut self, moved: impl Fn(usize) -> f32) {
        let all = self.holders.iter().map(|&i| moved(i));
        self.moved = all.fold(0.0, f32::max);
    }

    /// A ball around everything, wherever it has fallen.
    fn ball(&self) -> (Vec3, f32) {
        let middle = (self.lo + self.hi) * 0.5;
        // Things also turn as they fall.
        let turned = if self.moved > 0.05 { 1.5 } else { 0.0 };
        (middle, middle.distance(self.hi) + self.moved + turned)
    }

    fn version(&self, eye: Vec3, whole: bool) -> usize {
        // A floor hides most of the rooms above and below, so they count as farther away.
        let away =
            (eye - eye.clamp(self.lo, self.hi)) * Vec3::new(1.0, STOREY[usize::from(whole)], 1.0);
        // In a heap, one cannot tell the small things from the rubble.
        let heap = if self.moved > HEAP { 1.6 } else { 1.0 };
        let away = away.length() * heap;
        LEVELS.iter().filter(|level| away > level.from).count()
    }
}

/// The room of `home` that a point is in. Points outside of all rooms share the number after the
/// last one.
pub fn room(home: &Home, at: Vec3) -> usize {
    let inside = |r: &wars_art::home::Room| at.cmpge(r.min).all() && at.cmple(r.max).all();
    let rooms = &home.rooms;
    rooms.iter().position(inside).unwrap_or(rooms.len())
}

/// Adds the coarse copies to the end of the mesh. Call it once the mesh has its shading, because
/// a copy would darken the original.
pub fn add(mesh: &mut Mesh, rooms: &mut [Furnished]) {
    let full: Vec<Vec<u32>> = rooms
        .iter()
        .map(|r| {
            let all = &r.versions[0];
            mesh.indices[all.start as usize * 3..all.end as usize * 3].to_vec()
        })
        .collect();
    // Level by level, so that the rooms of a whole house far away are one range.
    for (number, level) in LEVELS.iter().enumerate() {
        for (room, triangles) in rooms.iter_mut().zip(&full) {
            for &i in triangles {
                let p = mesh.vertices[i as usize].position();
                (room.lo, room.hi) = (room.lo.min(p), room.hi.max(p));
            }
            let start = mesh.triangle_count() as u32;
            simplify(mesh, triangles, level);
            room.versions[number + 1] = start..mesh.triangle_count() as u32;
        }
    }
}

/// The triangles to draw for a look into the rooms, as few ranges as possible, after those of the
/// `outside`. `seen` tells whether a ball is in the picture, and `whole` that the house has no holes
/// yet.
pub fn visible(
    rooms: &[Furnished],
    outside: Vec<Range<u32>>,
    eye: Vec3,
    whole: bool,
    seen: impl Fn(Vec3, f32) -> bool,
) -> Vec<Range<u32>> {
    let mut wanted: Vec<Range<u32>> = rooms
        .iter()
        .filter(|r| {
            let (middle, radius) = r.ball();
            seen(middle, radius)
        })
        .map(|r| r.versions[r.version(eye, whole)].clone())
        .filter(|r| !r.is_empty())
        .collect();
    wanted.sort_by_key(|r| r.start);
    let mut all: Vec<Range<u32>> = Vec::new();
    for r in outside.into_iter().chain(wanted) {
        match all.last_mut() {
            Some(last) if last.end == r.start => last.end = r.end,
            _ => all.push(r),
        }
    }
    all
}

/// Corners of parts that touch have the same place and belong to the same piece of the house.
fn parts(mesh: &Mesh, triangles: &[u32]) -> HashMap<u32, u32> {
    let mut first: HashMap<([i32; 3], u8, u8), u32> = HashMap::new();
    let mut up: HashMap<u32, u32> = HashMap::new();
    fn top(up: &mut HashMap<u32, u32>, mut i: u32) -> u32 {
        while up[&i] != i {
            let next = up[&up[&i]];
            up.insert(i, next);
            i = next;
        }
        i
    }
    for &i in triangles {
        if up.contains_key(&i) {
            continue;
        }
        let v = &mesh.vertices[i as usize];
        let place = (v.position() * 2000.0).round().as_ivec3().to_array();
        let same = *first.entry((place, v.info[1], v.info[3])).or_insert(i);
        up.insert(i, same);
    }
    for t in triangles.chunks_exact(3) {
        let a = top(&mut up, t[0]);
        for &other in &t[1..] {
            let b = top(&mut up, other);
            up.insert(b, a);
        }
    }
    let all: Vec<u32> = up.keys().copied().collect();
    all.into_iter().map(|i| (i, top(&mut up, i))).collect()
}

fn simplify(mesh: &mut Mesh, triangles: &[u32], level: &Level) {
    let parts = parts(mesh, triangles);
    let mut size: HashMap<u32, (Vec3, Vec3)> = HashMap::new();
    for (&i, part) in &parts {
        let p = mesh.vertices[i as usize].position();
        let (lo, hi) = size.entry(*part).or_insert((p, p));
        (*lo, *hi) = (lo.min(p), hi.max(p));
    }
    // The middle of all corners of a part that share a cell.
    let cell = |i: u32| {
        let part = parts[&i];
        let p = mesh.vertices[i as usize].position() - size[&part].0;
        (part, (p / level.cell).round().as_ivec3().to_array())
    };
    let mut sums: HashMap<(u32, [i32; 3]), (Vec3, f32)> = HashMap::new();
    for &i in parts.keys() {
        let sum = sums.entry(cell(i)).or_default();
        *sum = (sum.0 + mesh.vertices[i as usize].position(), sum.1 + 1.0);
    }
    let mut kept = Vec::new();
    for t in triangles.chunks_exact(3) {
        let (lo, hi) = size[&parts[&t[0]]];
        let c = [cell(t[0]), cell(t[1]), cell(t[2])];
        if lo.distance(hi) > level.small && c[0] != c[1] && c[1] != c[2] && c[2] != c[0] {
            kept.extend([0, 1, 2].map(|k| (t[k], sums[&c[k]])));
        }
    }
    let mut copies: HashMap<u32, u32> = HashMap::new();
    for (i, (sum, n)) in kept {
        let copy = *copies.entry(i).or_insert_with(|| {
            let mut v = mesh.vertices[i as usize];
            v.pos = (sum / n).to_array();
            mesh.vertices.push(v);
            mesh.vertices.len() as u32 - 1
        });
        mesh.indices.push(copy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wars_art::mesh::Surface;
    use wars_art::palette;

    #[test]
    fn far_rooms_lose_small_things_and_keep_large_ones() {
        let paint = Surface::paint(palette::DOOR_RED);
        let mut mesh = Mesh::new();
        let mut rooms = Vec::new();
        for x in [0.0, 8.0] {
            let start = mesh.triangle_count() as u32;
            mesh.block(Vec3::X * x, Vec3::ONE, 0.03, paint);
            mesh.ball(
                Vec3::new(x, 1.0, 0.0),
                Vec3::splat(0.05),
                glam::Quat::IDENTITY,
                4,
                paint,
            );
            rooms.push(Furnished::new(start..mesh.triangle_count() as u32, vec![0]));
        }
        let all = mesh.triangle_count() as u32;
        add(&mut mesh, &mut rooms);
        for r in &rooms {
            // The block has lost its round edges, and the ball is gone.
            assert_eq!(r.versions[1].len(), 12);
        }
        let one = all / 2;
        let everything = |_: Vec3, _: f32| true;
        assert_eq!(
            visible(&rooms, vec![], Vec3::Y, true, everything),
            [0..one, all + 12..all + 24]
        );
        // From far away both rooms are one range.
        let far = visible(&rooms, vec![], Vec3::Y * 50.0, true, everything);
        assert_eq!((far.len(), far[0].clone()), (1, all + 48..all + 72));
        // A room out of the picture is left out, until something from it may lie in the picture.
        let left = |middle: Vec3, radius: f32| middle.x - radius < 5.0;
        let near = visible(&rooms, vec![], Vec3::Y, true, left);
        assert_eq!((near.len(), near[0].end), (1, one));
        rooms[1].follow(|_| 6.0);
        assert_eq!(visible(&rooms, vec![], Vec3::Y, true, left).len(), 2);
    }
}
