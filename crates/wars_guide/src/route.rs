//! The way around the player's own house. An arrow through the wall helps nobody who carries a
//! machine.

use wars_sim::Vector;

/// People and what they carry stay this far from the wall, and an arrow leads them past a corner
/// at that distance, in metres.
const CLEAR: f32 = 0.7;
const CORNER: f32 = 1.3;

/// The walls of a house, seen from above: the lowest and the highest x and z.
#[derive(Clone, Copy, Debug)]
pub struct Walls {
    pub low: [f32; 2],
    pub high: [f32; 2],
}

impl Walls {
    /// Where to go next on the way from `feet` to `goal`: the goal itself, or a corner before it.
    pub fn next(&self, feet: Vector, goal: Vector) -> Vector {
        let (from, to) = ([feet.x, feet.z], [goal.x, goal.z]);
        if self.free(from, to) || self.holds(from) || self.holds(to) {
            return goal;
        }
        // Behind a corner there is at most one more on the way.
        let rest = |corner: usize| {
            let at = self.corner(corner);
            if self.free(at, to) {
                return far(at, to);
            }
            let around = [corner + 1, corner + 3].map(|next| {
                let next = self.corner(next);
                far(at, next) + far(next, to) + if self.free(next, to) { 0.0 } else { 100.0 }
            });
            around[0].min(around[1])
        };
        (0..4)
            .filter(|&corner| self.free(from, self.corner(corner)))
            .min_by(|&a, &b| {
                let length = |corner| far(from, self.corner(corner)) + rest(corner);
                length(a).total_cmp(&length(b))
            })
            .map_or(goal, |corner| {
                let [x, z] = self.corner(corner);
                Vector::new(x, goal.y, z)
            })
    }

    /// One of the four corners, in their order around the house.
    fn corner(&self, number: usize) -> [f32; 2] {
        let [x, z] = [
            [self.low[0] - CORNER, self.high[0] + CORNER],
            [self.low[1] - CORNER, self.high[1] + CORNER],
        ];
        [[x[0], z[0]], [x[1], z[0]], [x[1], z[1]], [x[0], z[1]]][number % 4]
    }

    fn holds(&self, at: [f32; 2]) -> bool {
        (0..2).all(|i| (self.low[i] - CLEAR..=self.high[i] + CLEAR).contains(&at[i]))
    }

    /// Whether the straight way misses the house.
    fn free(&self, from: [f32; 2], to: [f32; 2]) -> bool {
        let (mut enters, mut leaves) = (0.0_f32, 1.0_f32);
        for i in 0..2 {
            let way = to[i] - from[i];
            let ends = [self.low[i] - CLEAR, self.high[i] + CLEAR].map(|wall| wall - from[i]);
            if way.abs() < 1e-4 {
                if ends[0] > 0.0 || ends[1] < 0.0 {
                    return true;
                }
                continue;
            }
            let [a, b] = ends.map(|end| end / way);
            enters = enters.max(a.min(b));
            leaves = leaves.min(a.max(b));
        }
        enters >= leaves
    }
}

fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_follows_the_arrow_gets_around_the_house() {
        let walls = Walls {
            low: [-5.0, 8.0],
            high: [5.0, 16.0],
        };
        let goal = Vector::new(-3.0, 0.0, 5.0);
        for start in [[-4.0, 19.0], [3.6, 19.5], [0.0, 17.0], [9.0, 12.0]] {
            let mut feet = Vector::new(start[0], 0.0, start[1]);
            let mut metres = 0.0;
            while feet.distance(goal) > 0.2 {
                feet += (walls.next(feet, goal) - feet).normalize_or_zero() * 0.1;
                metres += 0.1;
                let inside = (-5.0..5.0).contains(&feet.x) && (8.0..16.0).contains(&feet.z);
                assert!(!inside, "{start:?} leads through the wall at {feet}");
                assert!(metres < 35.0, "{start:?} leads in circles, at {feet}");
            }
        }
    }

    #[test]
    fn a_free_way_is_straight() {
        let walls = Walls {
            low: [-5.0, 8.0],
            high: [5.0, 16.0],
        };
        let goal = Vector::new(4.0, 0.0, 3.0);
        assert_eq!(walls.next(Vector::new(-6.0, 0.0, 6.0), goal), goal);
    }
}
