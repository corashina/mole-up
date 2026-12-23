//! Finding a way across the garden, around walls and fallen rubble.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use feud_tools::Vec3;

use crate::math::Ground;

const STRAIGHT: u32 = 10;
const DIAGONAL: u32 = 14;
const NO_REGION: u32 = u32::MAX;
/// Open patches smaller than this many cells are gaps in the rubble. The neighbour climbs out of them.
const POCKET_CELLS: usize = 24;

/// A flat grid of walkable cells. The game blocks cells for walls and, later, for rubble.
#[derive(Clone, Debug)]
pub struct NavGrid {
    corner: Vec3,
    cell: f32,
    width: usize,
    height: usize,
    blocked: Vec<bool>,
    /// Connected area each open cell belongs to, so an unreachable goal is known without a search.
    region: Vec<u32>,
    /// How many cells each region has, stored at the region's number.
    region_size: Vec<usize>,
    regions_stale: bool,
    /// Goes up with every change, so the neighbour knows their path may be out of date.
    version: u32,
}

impl NavGrid {
    /// An open garden from `min` to `max`, split into square cells `cell` metres wide.
    ///
    /// # Panics
    /// If the area is empty or `cell` is not positive.
    pub fn new(min: Vec3, max: Vec3, cell: f32) -> Self {
        assert!(
            cell > 0.0 && max.x > min.x && max.z > min.z,
            "the garden needs some area"
        );
        let width = ((max.x - min.x) / cell).ceil() as usize;
        let height = ((max.z - min.z) / cell).ceil() as usize;
        Self {
            corner: min.on_ground(),
            cell,
            width,
            height,
            blocked: vec![false; width * height],
            region: vec![NO_REGION; width * height],
            region_size: vec![0; width * height],
            regions_stale: true,
            version: 1,
        }
    }

    /// Marks every cell touching the rectangle as blocked, or open again.
    pub fn set_blocked(&mut self, min: Vec3, max: Vec3, blocked: bool) {
        let index = |v: f32, count: usize| ((v / self.cell).floor().max(0.0) as usize).min(count);
        let (x0, z0) = (
            index(min.x - self.corner.x, self.width),
            index(min.z - self.corner.z, self.height),
        );
        let end = |v: f32, count: usize| ((v / self.cell).ceil().max(0.0) as usize).min(count);
        let (x1, z1) = (
            end(max.x - self.corner.x, self.width),
            end(max.z - self.corner.z, self.height),
        );
        let mut changed = false;
        for z in z0..z1 {
            for x in x0..x1 {
                let i = z * self.width + x;
                changed |= self.blocked[i] != blocked;
                self.blocked[i] = blocked;
            }
        }
        if changed {
            self.regions_stale = true;
            self.version += 1;
        }
    }

    pub(crate) fn version(&self) -> u32 {
        self.version
    }

    /// Whether a person can stand at this point.
    pub fn is_open(&self, at: Vec3) -> bool {
        self.cell_at(at).is_some_and(|i| !self.blocked[i])
    }

    fn cell_at(&self, at: Vec3) -> Option<usize> {
        let x = ((at.x - self.corner.x) / self.cell).floor();
        let z = ((at.z - self.corner.z) / self.cell).floor();
        let inside = x >= 0.0 && z >= 0.0 && x < self.width as f32 && z < self.height as f32;
        inside.then(|| z as usize * self.width + x as usize)
    }

    fn center(&self, i: usize) -> Vec3 {
        let (x, z) = (i % self.width, i / self.width);
        self.corner
            + Vec3::new(
                (x as f32 + 0.5) * self.cell,
                0.0,
                (z as f32 + 0.5) * self.cell,
            )
    }

    /// Open neighbours and the cost to reach them. Diagonals never squeeze past a corner.
    fn neighbors(&self, i: usize) -> impl Iterator<Item = (usize, u32)> + '_ {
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
        let (x, z) = ((i % self.width) as isize, (i / self.width) as isize);
        let open = move |x: isize, z: isize| {
            let inside = x >= 0 && z >= 0 && x < self.width as isize && z < self.height as isize;
            let i = z * self.width as isize + x;
            (inside && !self.blocked[i as usize]).then_some(i as usize)
        };
        STEPS.into_iter().filter_map(move |(dx, dz)| {
            let next = open(x + dx, z + dz)?;
            if dx != 0 && dz != 0 {
                open(x + dx, z)?;
                open(x, z + dz)?;
                return Some((next, DIAGONAL));
            }
            Some((next, STRAIGHT))
        })
    }

    fn refresh_regions(&mut self) {
        if !self.regions_stale {
            return;
        }
        self.regions_stale = false;
        self.region.fill(NO_REGION);
        let mut stack = Vec::new();
        for start in 0..self.blocked.len() {
            if self.blocked[start] || self.region[start] != NO_REGION {
                continue;
            }
            self.region[start] = start as u32;
            stack.push(start);
            let mut size = 0;
            while let Some(i) = stack.pop() {
                size += 1;
                let mut found = [0; 8];
                let mut count = 0;
                for (n, _) in self
                    .neighbors(i)
                    .filter(|&(n, _)| self.region[n] == NO_REGION)
                {
                    found[count] = n;
                    count += 1;
                }
                for &n in &found[..count] {
                    self.region[n] = start as u32;
                    stack.push(n);
                }
            }
            self.region_size[start] = size;
        }
    }

    /// A cell to start walking from: the nearest one that is not cut off in a small pocket.
    fn way_out(&self, from: Vec3) -> Option<usize> {
        let start = self.nearest_open(from, |_| true)?;
        let size = |i: usize| self.region_size[self.region[i] as usize];
        if size(start) >= POCKET_CELLS {
            return Some(start);
        }
        self.nearest_open(from, |i| size(i) >= POCKET_CELLS)
            .or(Some(start))
    }

    /// The closest point where a person can stand. `at` itself if it is open.
    pub(crate) fn nearest_open_point(&self, at: Vec3) -> Option<Vec3> {
        if self.is_open(at) {
            return Some(at.on_ground());
        }
        self.nearest_open(at, |_| true).map(|i| self.center(i))
    }

    /// The open cell closest to `at` among those `allowed`.
    fn nearest_open(&self, at: Vec3, allowed: impl Fn(usize) -> bool) -> Option<usize> {
        let fits = |i: usize| !self.blocked[i] && allowed(i);
        if let Some(i) = self.cell_at(at).filter(|&i| fits(i)) {
            return Some(i);
        }
        let distance = |i: usize| self.center(i).ground_distance(at);
        (0..self.blocked.len())
            .filter(|&i| fits(i))
            .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
    }

    /// Whether a person can walk straight from `a` to `b` with a little shoulder room.
    fn walkable_line(&self, a: Vec3, b: Vec3) -> bool {
        let room = self.cell * 0.3;
        let steps = (a.ground_distance(b) / (self.cell * 0.2)).ceil().max(1.0) as usize;
        (0..=steps).all(|s| {
            let p = a.lerp(b, s as f32 / steps as f32);
            [(-room, -room), (-room, room), (room, -room), (room, room)]
                .into_iter()
                .all(|(dx, dz)| self.is_open(p + Vec3::new(dx, 0.0, dz)))
        })
    }

    fn heuristic(&self, a: usize, b: usize) -> u32 {
        let dx = (a % self.width).abs_diff(b % self.width) as u32;
        let dz = (a / self.width).abs_diff(b / self.width) as u32;
        STRAIGHT * dx.max(dz) + (DIAGONAL - STRAIGHT) * dx.min(dz)
    }
}

/// A* search that reuses its memory between searches.
#[derive(Clone, Debug, Default)]
pub(crate) struct PathFinder {
    frontier: BinaryHeap<Reverse<(u32, usize)>>,
    cost: Vec<u32>,
    came_from: Vec<usize>,
}

impl PathFinder {
    /// Fills `path` with the points to walk through. A goal that cannot be reached is replaced by
    /// the closest point that can. Returns false only when nowhere is open.
    pub fn find(&mut self, nav: &mut NavGrid, from: Vec3, to: Vec3, path: &mut Vec<Vec3>) -> bool {
        path.clear();
        nav.refresh_regions();
        let Some(start) = nav.way_out(from) else {
            return false;
        };
        let region = nav.region[start];
        let Some(goal) = nav.nearest_open(to, |i| nav.region[i] == region) else {
            return false;
        };
        self.search(nav, start, goal);

        let mut cells = vec![goal];
        while let Some(&last) = cells.last() {
            if last == start {
                break;
            }
            cells.push(self.came_from[last]);
        }
        cells.reverse();

        // Skip points that can be walked past in a straight line, so nobody zigzags.
        let climbs_out = nav.cell_at(from) != Some(start);
        let mut anchor = from.on_ground();
        if climbs_out {
            anchor = nav.center(start);
            path.push(anchor);
        }
        let end = if nav.cell_at(to) == Some(goal) {
            to.on_ground()
        } else {
            nav.center(goal)
        };
        for i in 1..cells.len() {
            let next = nav.center(cells[i]);
            if !nav.walkable_line(anchor, next) {
                let turn = nav.center(cells[i - 1]);
                if turn != anchor {
                    path.push(turn);
                    anchor = turn;
                }
            }
        }
        if !nav.walkable_line(anchor, end) {
            path.push(nav.center(goal));
        }
        path.push(end);
        true
    }

    fn search(&mut self, nav: &NavGrid, start: usize, goal: usize) {
        self.frontier.clear();
        self.cost.clear();
        self.cost.resize(nav.blocked.len(), u32::MAX);
        self.came_from.resize(nav.blocked.len(), 0);
        self.cost[start] = 0;
        self.frontier
            .push(Reverse((nav.heuristic(start, goal), start)));
        while let Some(Reverse((estimate, i))) = self.frontier.pop() {
            if i == goal {
                return;
            }
            if estimate > self.cost[i] + nav.heuristic(i, goal) {
                continue;
            }
            for (next, step) in nav.neighbors(i) {
                let cost = self.cost[i] + step;
                if cost < self.cost[next] {
                    self.cost[next] = cost;
                    self.came_from[next] = i;
                    self.frontier
                        .push(Reverse((cost + nav.heuristic(next, goal), next)));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Rng;

    fn random_grid(rng: &mut Rng) -> NavGrid {
        let mut nav = NavGrid::new(Vec3::ZERO, Vec3::new(20.0, 0.0, 20.0), 1.0);
        for i in 0..nav.blocked.len() {
            nav.blocked[i] = rng.unit() < 0.25;
        }
        nav.blocked[0] = false;
        nav.regions_stale = true;
        nav
    }

    /// Slow but obviously correct: relax every cell until nothing improves.
    fn true_costs(nav: &NavGrid, start: usize) -> Vec<u32> {
        let mut cost = vec![u32::MAX; nav.blocked.len()];
        cost[start] = 0;
        loop {
            let mut changed = false;
            for i in 0..cost.len() {
                if nav.blocked[i] || cost[i] == u32::MAX {
                    continue;
                }
                for (n, step) in nav.neighbors(i) {
                    if cost[i] + step < cost[n] {
                        cost[n] = cost[i] + step;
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
    fn paths_are_the_shortest_possible() {
        let mut rng = Rng::new(1);
        let mut finder = PathFinder::default();
        let mut compared = 0;
        for _ in 0..50 {
            let nav = random_grid(&mut rng);
            let truth = true_costs(&nav, 0);
            for goal in (0..nav.blocked.len())
                .filter(|&g| truth[g] != u32::MAX)
                .step_by(37)
            {
                finder.search(&nav, 0, goal);
                assert_eq!(finder.cost[goal], truth[goal]);
                compared += 1;
            }
        }
        assert!(compared > 100);
    }

    #[test]
    fn walking_a_path_never_enters_a_wall() {
        let mut rng = Rng::new(7);
        let mut finder = PathFinder::default();
        let mut path = Vec::new();
        for _ in 0..200 {
            let mut nav = random_grid(&mut rng);
            nav.refresh_regions();
            if nav.region_size[nav.region[0] as usize] < POCKET_CELLS {
                continue; // Climbing out of a pocket does cross rubble.
            }
            let from = Vec3::new(0.5, 0.0, 0.5);
            let to = Vec3::new(rng.unit() * 20.0, 0.0, rng.unit() * 20.0);
            assert!(finder.find(&mut nav, from, to, &mut path));
            let mut at = from;
            for &point in &path {
                for s in 0..=50 {
                    let p = at.lerp(point, s as f32 / 50.0);
                    assert!(nav.is_open(p), "walked through a wall at {p:?}");
                }
                at = point;
            }
        }
    }

    #[test]
    fn a_walled_off_goal_leads_to_the_closest_reachable_spot() {
        let mut nav = NavGrid::new(Vec3::ZERO, Vec3::new(10.0, 0.0, 10.0), 1.0);
        nav.set_blocked(Vec3::new(5.0, 0.0, 0.0), Vec3::new(6.0, 0.0, 10.0), true);
        let mut path = Vec::new();
        let goal = Vec3::new(8.5, 0.0, 4.5);
        assert!(PathFinder::default().find(&mut nav, Vec3::new(1.5, 0.0, 4.5), goal, &mut path));
        assert_eq!(path.last(), Some(&Vec3::new(4.5, 0.0, 4.5)));
    }

    #[test]
    fn a_person_climbs_out_of_a_pocket_in_the_rubble() {
        let mut nav = NavGrid::new(Vec3::ZERO, Vec3::new(20.0, 0.0, 20.0), 1.0);
        nav.set_blocked(Vec3::new(4.0, 0.0, 4.0), Vec3::new(9.0, 0.0, 9.0), true);
        nav.set_blocked(Vec3::new(6.0, 0.0, 6.0), Vec3::new(7.0, 0.0, 7.0), false);
        let mut path = Vec::new();
        let goal = Vec3::new(15.5, 0.0, 15.5);
        let inside = Vec3::new(6.5, 0.0, 6.5);
        assert!(PathFinder::default().find(&mut nav, inside, goal, &mut path));
        assert_eq!(path.last(), Some(&goal));
    }

    #[test]
    fn a_fully_blocked_garden_has_no_path() {
        let mut nav = NavGrid::new(Vec3::ZERO, Vec3::new(4.0, 0.0, 4.0), 1.0);
        nav.set_blocked(Vec3::ZERO, Vec3::new(4.0, 0.0, 4.0), true);
        let mut path = Vec::new();
        assert!(!PathFinder::default().find(&mut nav, Vec3::ZERO, Vec3::ZERO, &mut path));
    }
}
