//! The map: a top-down plan that fills in as the mole digs.

use crate::balance::MapLevel;
use crate::geometry::{Position, distance};
use std::collections::HashSet;

/// Side of one map square.
pub const CELL_M: f32 = 0.5;
/// Depth difference between two neighbouring stored depths.
const DEPTH_STEP_M: f32 = 0.25;
/// Longest side of a map, in squares. Keeps a bad level file from eating memory.
const MAX_CELLS: usize = 512;

/// The plot of land a map covers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plot {
    /// Corner with the smallest x and z.
    pub min: [f32; 2],
    /// Corner with the largest x and z.
    pub max: [f32; 2],
}

/// A spot the house depends on, reported by the collapse physics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeakPoint {
    /// Stable for as long as the spot exists, and never used again after.
    pub id: u32,
    /// Where it is.
    pub position: Position,
    /// 0 for untouched, 1 for about to give way.
    pub strain: f32,
}

/// A weak point the mole has found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// Which weak point.
    pub id: u32,
    /// Where it is.
    pub position: Position,
    /// How close it is to giving way, if the owned map shows that.
    pub strain: Option<f32>,
}

/// The map during one attempt at a house.
#[derive(Debug, Clone)]
pub struct TunnelMap {
    level: MapLevel,
    plot: Plot,
    columns: usize,
    rows: usize,
    /// 0 for undug, otherwise 1 + depth of the shallowest tunnel in steps.
    cells: Vec<u8>,
    found: HashSet<u32>,
    marks: Vec<Mark>,
    revision: u32,
}

impl TunnelMap {
    pub(crate) fn new(level: MapLevel, plot: Plot) -> Self {
        // A float to integer cast saturates, so a backwards or NaN plot gives 0.
        let side = |axis: usize| {
            let squares = ((plot.max[axis] - plot.min[axis]) / CELL_M).ceil();
            (squares as usize).clamp(1, MAX_CELLS)
        };
        let (columns, rows) = (side(0), side(1));
        Self {
            level,
            plot,
            columns,
            rows,
            cells: vec![0; columns * rows],
            found: HashSet::new(),
            marks: Vec::new(),
            revision: 0,
        }
    }

    /// The land this map covers.
    pub fn plot(&self) -> Plot {
        self.plot
    }

    /// Map size in squares: columns along x, rows along z.
    pub fn size(&self) -> (usize, usize) {
        (self.columns, self.rows)
    }

    /// Goes up whenever the tunnels change, so a display can redraw only then.
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// World `[x, z]` of a square's middle. Squares can reach a little past the
    /// plot, so use this instead of stretching the grid over it.
    pub fn cell_center(&self, column: usize, row: usize) -> [f32; 2] {
        [
            self.plot.min[0] + (column as f32 + 0.5) * CELL_M,
            self.plot.min[1] + (row as f32 + 0.5) * CELL_M,
        ]
    }

    /// Depth in metres of the shallowest tunnel in a square, if any.
    pub fn depth_m(&self, column: usize, row: usize) -> Option<f32> {
        if column >= self.columns || row >= self.rows {
            return None;
        }
        let steps = self.cells[row * self.columns + column].checked_sub(1)?;
        Some(f32::from(steps) * DEPTH_STEP_M)
    }

    /// Weak points found so far that are still standing.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// Records a dug-out ball.
    pub(crate) fn dig(&mut self, center: Position, radius_m: f32) {
        let columns = squares(center[0] - self.plot.min[0], radius_m, self.columns);
        let depth_steps = (-center[1] / DEPTH_STEP_M).round().clamp(0.0, 253.0) as u8;
        let value = depth_steps + 1;
        let mut changed = false;
        for row in squares(center[2] - self.plot.min[1], radius_m, self.rows) {
            for column in columns.clone() {
                let [x, z] = self.cell_center(column, row);
                // Half a square of slack, so a narrow tunnel leaves no gaps.
                if (x - center[0]).hypot(z - center[2]) > radius_m + CELL_M * 0.5 {
                    continue;
                }
                let cell = &mut self.cells[row * self.columns + column];
                if *cell == 0 || value < *cell {
                    *cell = value;
                    changed = true;
                }
            }
        }
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Marks weak points near the mole and drops the ones that are gone.
    pub(crate) fn look(&mut self, mole: Position, weak_points: &[WeakPoint]) {
        self.marks.clear();
        for point in weak_points {
            // `<=` is false for NaN, so a broken position finds nothing.
            if distance(mole, point.position) <= self.level.weak_point_range_m {
                self.found.insert(point.id);
            } else if !self.found.contains(&point.id) {
                continue;
            }
            let strain = if point.strain.is_nan() {
                0.0
            } else {
                point.strain.clamp(0.0, 1.0)
            };
            self.marks.push(Mark {
                id: point.id,
                position: point.position,
                strain: self.level.shows_strain.then_some(strain),
            });
        }
    }
}

/// The squares along one axis that a ball could touch, kept inside the map.
fn squares(center: f32, radius: f32, count: usize) -> std::ops::Range<usize> {
    let first = ((center - radius) / CELL_M).floor() - 1.0;
    let last = ((center + radius) / CELL_M).ceil() + 1.0;
    (first as usize).min(count)..(last as usize).min(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balance::GearBalance;

    fn map(level: usize) -> TunnelMap {
        TunnelMap::new(
            GearBalance::placeholder().map[level - 1].clone(),
            Plot {
                min: [-5.0, -5.0],
                max: [5.0, 5.0],
            },
        )
    }

    fn point(id: u32, x: f32) -> WeakPoint {
        WeakPoint {
            id,
            position: [x, 0.0, 0.0],
            strain: 0.4,
        }
    }

    #[test]
    fn size_follows_the_plot() {
        assert_eq!(map(1).size(), (20, 20));
    }

    #[test]
    fn digging_fills_in_the_square_at_that_depth() {
        let mut map = map(1);
        map.dig([0.1, -2.0, 0.1], 0.4);
        assert_eq!(map.depth_m(10, 10), Some(2.0));
    }

    #[test]
    fn shallowest_tunnel_wins() {
        let mut map = map(1);
        map.dig([0.1, -1.0, 0.1], 0.4);
        map.dig([0.1, -3.0, 0.1], 0.4);
        assert_eq!(map.depth_m(10, 10), Some(1.0));
    }

    #[test]
    fn revision_only_moves_when_something_changed() {
        let mut map = map(1);
        map.dig([0.0, -1.0, 0.0], 0.4);
        let before = map.revision();
        map.dig([0.0, -1.0, 0.0], 0.4);
        assert_eq!(map.revision(), before);
    }

    #[test]
    fn digging_outside_the_plot_is_ignored() {
        let mut map = map(1);
        map.dig([-60.0, -1.0, 80.0], 0.4);
        assert_eq!(map.revision(), 0);
    }

    #[test]
    fn weak_point_stays_marked_after_the_mole_leaves() {
        let mut map = map(1);
        let points = [point(7, 3.0)];
        map.look([0.0; 3], &points);
        map.look([-50.0, 0.0, 0.0], &points);
        assert_eq!(map.marks().len(), 1);
    }

    #[test]
    fn far_weak_point_is_not_marked() {
        let mut map = map(1);
        map.look([0.0; 3], &[point(7, 4.5)]);
        assert!(map.marks().is_empty());
    }

    #[test]
    fn collapsed_weak_point_disappears() {
        let mut map = map(1);
        map.look([0.0; 3], &[point(7, 3.0)]);
        map.look([0.0; 3], &[]);
        assert!(map.marks().is_empty());
    }

    #[test]
    fn only_the_better_map_shows_strain() {
        let strain = |level| {
            let mut map = map(level);
            map.look([0.0; 3], &[point(7, 3.0)]);
            map.marks()[0].strain
        };
        assert_eq!((strain(1), strain(2)), (None, Some(0.4)));
    }
}
