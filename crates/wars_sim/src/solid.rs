//! Things that only people run into: rails, small furniture, trees and machines. Nothing else needs
//! them, so they are no bodies of the physics.

use rapier3d::math::{Pose, Rotation, Vector};

use crate::{Soil, collapse::Collapse, doll::Obstacle};

/// What holds something up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// The part of a house that is closest to this place. Both go together.
    House(Vector),
    /// The ground below it.
    Ground,
}

/// An upright box with rounded corners, in the way of people.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub middle: Vector,
    pub half: Vector,
    /// Turn to the left, in radians.
    pub yaw: f32,
    /// Radius of its upright edges. As large as the smaller half, it makes a round post.
    pub edge: f32,
    pub hold: Hold,
}

/// A place in the ground this far down has to be solid, or what stands there has sunk.
const ROOTS: f32 = 0.2;
/// How far around its hold a thing looks for the house, in metres.
const NEAR: f32 = 1.0;

impl Solid {
    /// The way out for a ball that touches it. It never points up or down.
    fn push(&self, ball: Vector, radius: f32) -> Option<Vector> {
        let way = ball - self.middle;
        let high = (way.y.abs() - self.half.y).max(0.0);
        if high >= radius {
            return None;
        }
        let turn = Rotation::from_rotation_y(self.yaw);
        let way = turn.inverse() * way.with_y(0.0);
        // The round edge is the outside of a smaller box.
        let core = (self.half - Vector::splat(self.edge)).max(Vector::ZERO);
        let reach = self.edge + (radius * radius - high * high).sqrt();
        let beside = way - way.clamp(-core, core);
        let beside = beside.with_y(0.0);
        let away = beside.length();
        if away >= reach {
            return None;
        }
        let out = if away > 1e-4 {
            beside / away * (reach - away)
        } else if core.x - way.x.abs() < core.z - way.z.abs() {
            Vector::X.copysign(way) * (core.x - way.x.abs() + reach)
        } else {
            Vector::Z * (core.z - way.z.abs() + reach).copysign(way.z)
        };
        Some(turn * out.with_y(0.0))
    }

    fn top(&self) -> f32 {
        self.middle.y + self.half.y
    }

    /// Whether a point is over it, seen from above.
    fn covers(&self, at: Vector) -> bool {
        self.push(at.with_y(self.middle.y), 1e-3).is_some()
    }
}

/// Everything in the way of people that is no part of a house.
#[derive(Clone, Debug, Default)]
pub(crate) struct Solids {
    /// Each with the piece of a house that holds it.
    fixed: Vec<(Solid, Option<usize>)>,
    /// Machines, which come and go.
    pub machines: Vec<Solid>,
}

impl Solids {
    pub fn add(&mut self, all: &[Solid], house: &Collapse) {
        self.fixed.extend(all.iter().filter_map(|solid| {
            let piece = match solid.hold {
                Hold::House(at) => house.piece_close_to(at, NEAR),
                Hold::Ground => None,
            };
            // A wreath on a door swings with it, and it is thin.
            let on_door = piece.is_some_and(|piece| house.door_of(piece).is_some());
            (!on_door).then_some((*solid, piece))
        }));
    }

    /// Those near a person that still stand.
    fn near<'a>(
        &'a self,
        feet: Vector,
        soil: &'a Soil,
        house: &'a Collapse,
    ) -> impl Iterator<Item = &'a Solid> {
        let near = move |solid: &Solid| {
            let way = (feet - solid.middle).with_y(0.0);
            way.length() < solid.half.with_y(0.0).length() + 1.3
        };
        let fixed = self.fixed.iter().filter(move |(solid, piece)| {
            near(solid)
                && match piece {
                    Some(piece) => house.standing(*piece),
                    None => soil.sample(solid.middle.with_y(-ROOTS)) > 0.0,
                }
        });
        let machines = self.machines.iter().filter(move |solid| near(solid));
        fixed.map(|(solid, _)| solid).chain(machines)
    }

    /// How far a ball of the body of somebody at `feet` must move to get out of all of them.
    pub fn push(
        &self,
        feet: Vector,
        ball: Vector,
        radius: f32,
        soil: &Soil,
        house: &Collapse,
    ) -> Vector {
        self.near(feet, soil, house)
            .fold(Vector::ZERO, |moved, solid| {
                moved + solid.push(ball + moved, radius).unwrap_or(Vector::ZERO)
            })
    }

    /// The same things for a limp body between two corners, which can also lie on top of them.
    pub fn obstacles(
        &self,
        (low, high): (Vector, Vector),
        soil: &Soil,
        house: &Collapse,
        found: &mut Vec<Obstacle>,
    ) {
        let middle = (low + high) / 2.0;
        let near = self.near(middle, soil, house);
        found.extend(near.map(|solid| Obstacle {
            pose: Pose::from_parts(solid.middle, Rotation::from_rotation_y(solid.yaw)),
            half: solid.half,
            edge: solid.edge,
            velocity: Vector::ZERO,
            gives: None,
        }));
    }

    /// Height of the highest top below `from`, up to `reach` metres down.
    pub fn floor_below(
        &self,
        from: Vector,
        reach: f32,
        soil: &Soil,
        house: &Collapse,
    ) -> Option<f32> {
        self.near(from, soil, house)
            .filter(|solid| solid.covers(from))
            .map(Solid::top)
            .filter(|top| (from.y - reach..=from.y).contains(top))
            .reduce(f32::max)
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_4;

    use super::*;

    const BOX: Solid = Solid {
        middle: Vector::new(2.0, 0.5, 1.0),
        half: Vector::new(1.0, 0.5, 0.5),
        yaw: 0.0,
        edge: 0.0,
        hold: Hold::Ground,
    };

    #[test]
    fn a_box_pushes_out_sideways() {
        let out = BOX.push(Vector::new(2.0, 0.5, 1.6), 0.3).expect("touches");
        assert!(out.distance(Vector::Z * 0.2) < 1e-5, "{out}");
        assert_eq!(BOX.push(Vector::new(2.0, 0.5, 1.9), 0.3), None);
        assert_eq!(BOX.push(Vector::new(2.0, 1.4, 1.0), 0.3), None);
        for at in [(1.3, 1.1), (2.9, 0.9), (2.0, 1.0), (2.1, 0.6)] {
            let at = Vector::new(at.0, 0.5, at.1);
            let out = BOX.push(at, 0.3).expect("inside");
            assert_eq!(BOX.push(at + out * 1.001, 0.3), None, "{at}: {out}");
        }
    }

    #[test]
    fn a_round_post_has_no_corners() {
        let post = Solid {
            half: Vector::new(0.5, 0.5, 0.5),
            edge: 0.5,
            ..BOX
        };
        let corner = Vector::new(2.45, 0.5, 1.45);
        assert_eq!(post.push(corner, 0.1), None);
        assert!(Solid { edge: 0.0, ..post }.push(corner, 0.1).is_some());
        assert!(post.push(Vector::new(2.55, 0.5, 1.0), 0.1).is_some());
        assert!(post.covers(post.middle) && !post.covers(corner));
    }

    #[test]
    fn a_turned_box_reaches_as_far_as_its_ends() {
        let turned = Solid {
            yaw: FRAC_PI_4,
            ..BOX
        };
        // A turn to the left takes +X towards -Z.
        assert!(turned.covers(Vector::new(2.6, 0.0, 0.4)));
        assert!(!turned.covers(Vector::new(2.6, 0.0, 1.6)));
    }
}
