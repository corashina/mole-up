//! Where people can walk, and the shortest way to one place from everywhere.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::Vec2;

/// Width of a square cell in metres. A door is four cells wide.
const CELL: f32 = 0.25;
const STRAIGHT: u32 = 10;
const DIAGONAL: u32 = 14;
const NO_WAY: u32 = u32::MAX;

/// The house and its garden from above. A point is x and z.
pub struct Ground {
    corner: Vec2,
    width: usize,
    depth: usize,
    open: Vec<bool>,
}

/// How far every cell is from one place, over open ground.
#[derive(Default)]
pub struct Way(Vec<u32>);

impl Ground {
    /// Open lawn of this size around the origin.
    pub fn new(size: Vec2) -> Self {
        let (width, depth) = ((size.x / CELL) as usize, (size.y / CELL) as usize);
        Self {
            corner: Vec2::new(width as f32, depth as f32) * CELL / -2.0,
            width,
            depth,
            open: vec![true; width * depth],
        }
    }

    /// Closes every cell that touches the box.
    pub fn close(&mut self, min: Vec2, max: Vec2) {
        let half = Vec2::splat(CELL / 2.0);
        self.set(min - half, max + half, false);
    }

    /// Sets every cell whose middle lies in the box.
    pub fn set(&mut self, min: Vec2, max: Vec2, open: bool) {
        for i in 0..self.open.len() {
            let middle = self.middle(i);
            if middle.cmpgt(min).all() && middle.cmplt(max).all() {
                self.open[i] = open;
            }
        }
    }

    fn middle(&self, cell: usize) -> Vec2 {
        let (x, z) = (cell % self.width, cell / self.width);
        self.corner + (Vec2::new(x as f32, z as f32) + 0.5) * CELL
    }

    fn cell(&self, at: Vec2) -> Option<usize> {
        let p = ((at - self.corner) / CELL).floor();
        let inside = p.x >= 0.0 && p.y >= 0.0 && p.x < self.width as f32 && p.y < self.depth as f32;
        inside.then(|| p.y as usize * self.width + p.x as usize)
    }

    pub fn is_open(&self, at: Vec2) -> bool {
        self.cell(at).is_some_and(|i| self.open[i])
    }

    /// The middles of all open cells.
    pub fn open_places(&self) -> impl Iterator<Item = Vec2> + '_ {
        (0..self.open.len())
            .filter(|i| self.open[*i])
            .map(|i| self.middle(i))
    }

    /// Whether nothing stands on the straight line between two points.
    pub fn is_clear(&self, a: Vec2, b: Vec2) -> bool {
        let steps = (a.distance(b) / (CELL * 0.4)).ceil().max(1.0);
        (0..=steps as usize).all(|s| self.is_open(a.lerp(b, s as f32 / steps)))
    }

    /// Open neighbours and what a step there costs. Nobody squeezes past a corner.
    fn neighbours(&self, cell: usize) -> impl Iterator<Item = (usize, u32)> + '_ {
        const STEPS: [(isize, isize); 8] = [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ];
        let (x, z) = (cell % self.width, cell / self.width);
        let open = move |dx: isize, dz: isize| {
            let x = x.checked_add_signed(dx).filter(|x| *x < self.width)?;
            let z = z.checked_add_signed(dz).filter(|z| *z < self.depth)?;
            let next = z * self.width + x;
            self.open[next].then_some(next)
        };
        STEPS.into_iter().filter_map(move |(dx, dz)| {
            let next = open(dx, dz)?;
            if dx == 0 || dz == 0 {
                return Some((next, STRAIGHT));
            }
            open(dx, 0).and(open(0, dz)).map(|_| (next, DIAGONAL))
        })
    }

    /// The way to `goal` from everywhere.
    pub fn way_to(&self, goal: Vec2) -> Way {
        let mut cost = vec![NO_WAY; self.open.len()];
        let mut next = BinaryHeap::new();
        if let Some(goal) = self.cell(goal).filter(|i| self.open[*i]) {
            cost[goal] = 0;
            next.push(Reverse((0, goal)));
        }
        while let Some(Reverse((so_far, cell))) = next.pop() {
            if so_far > cost[cell] {
                continue;
            }
            for (other, step) in self.neighbours(cell) {
                if so_far + step < cost[other] {
                    cost[other] = so_far + step;
                    next.push(Reverse((so_far + step, other)));
                }
            }
        }
        Way(cost)
    }

    /// Metres to walk from here, or `None` if there is no way.
    pub fn metres(&self, way: &Way, from: Vec2) -> Option<f32> {
        let cost = way.0[self.cell(from)?];
        (cost != NO_WAY).then(|| cost as f32 / STRAIGHT as f32 * CELL)
    }

    /// The corners to walk through to the end of `way`, and on to `last` in its sight.
    pub fn path(&self, way: &Way, from: Vec2, last: Vec2) -> Vec<Vec2> {
        let mut path = Vec::new();
        let Some(mut cell) = self.cell(from).filter(|i| way.0[*i] != NO_WAY) else {
            return path;
        };
        let mut corner = from;
        let mut before = from;
        while way.0[cell] > 0 {
            cell = self
                .neighbours(cell)
                .map(|(next, _)| next)
                .min_by_key(|next| way.0[*next])
                .expect("a cell with a way has a neighbour");
            let here = self.middle(cell);
            // Walk straight for as long as possible, so that nobody zigzags.
            if !self.is_clear(corner, here) {
                corner = before;
                path.push(corner);
            }
            before = here;
        }
        if !self.is_clear(corner, last) {
            path.push(before);
        }
        path.push(last);
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random::Random;

    fn cluttered(random: &mut Random) -> Ground {
        let mut ground = Ground::new(Vec2::splat(10.0));
        for _ in 0..25 {
            let at = Vec2::new(random.between(-5.0, 5.0), random.between(-5.0, 5.0));
            let size = Vec2::new(random.between(0.1, 2.0), random.between(0.1, 2.0));
            ground.close(at, at + size);
        }
        ground
    }

    /// Slow but surely right: improve every cell until nothing changes.
    fn true_costs(ground: &Ground, goal: usize) -> Vec<u32> {
        let mut cost = vec![NO_WAY; ground.open.len()];
        cost[goal] = 0;
        loop {
            let mut changed = false;
            for cell in (0..cost.len()).filter(|c| ground.open[*c]) {
                for (other, step) in ground.neighbours(cell) {
                    if cost[other] != NO_WAY && cost[other] + step < cost[cell] {
                        cost[cell] = cost[other] + step;
                        changed = true;
                    }
                }
            }
            if !changed {
                return cost;
            }
        }
    }

    #[test]
    fn ways_are_the_shortest_possible_and_paths_stay_clear() {
        let mut random = Random::new(3);
        let mut walked = 0;
        for _ in 0..20 {
            let ground = cluttered(&mut random);
            let places: Vec<Vec2> = ground.open_places().collect();
            let goal = places[random.below(places.len())];
            let way = ground.way_to(goal);
            assert_eq!(way.0, true_costs(&ground, ground.cell(goal).unwrap()));
            for from in places.iter().step_by(97) {
                let path = ground.path(&way, *from, goal);
                assert_eq!(path.is_empty(), ground.metres(&way, *from).is_none());
                let mut at = *from;
                for corner in path {
                    assert!(ground.is_clear(at, corner), "{at} to {corner}");
                    at = corner;
                    walked += 1;
                }
            }
        }
        assert!(walked > 200, "{walked}");
    }

    #[test]
    fn a_closed_goal_has_no_way() {
        let mut ground = Ground::new(Vec2::splat(4.0));
        ground.close(Vec2::splat(-0.5), Vec2::splat(0.5));
        let way = ground.way_to(Vec2::ZERO);
        assert_eq!(ground.metres(&way, Vec2::ONE), None);
        assert!(ground.path(&way, Vec2::ONE, Vec2::ZERO).is_empty());
        assert_eq!(ground.metres(&way, Vec2::splat(50.0)), None);
    }
}
