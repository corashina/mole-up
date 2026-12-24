//! What moles and goats do to a house, and what they look for.

use rapier3d::math::Vector;
use wars_core::Owner;
use wars_levels::PartKind;

use crate::{Piece, RoomStatus, Sim};

/// A mole digs a hole of this radius, this far below a footing, in metres.
const HOLE: f32 = 0.9;
const BELOW: f32 = 0.4;
/// The room at the corner loses its hold once they have dug this far along its walls, in metres.
/// How wide the room is does not matter.
const ENOUGH: f32 = 2.0;
/// A corner belongs to a room this close to it, in metres.
const AT_CORNER: f32 = 0.3;
/// A goat takes a wooden wall apart faster than somebody who throws rocks. In joules.
const BITE: f32 = 450.0;
/// Goats reach pieces with a middle lower than this, in metres.
const NECK: f32 = 1.9;

impl Sim {
    /// The corner of a house that is closest to a point, at the height of the lawn. Corners whose
    /// room has fallen don't count.
    #[must_use]
    pub fn corner(&self, owner: Owner, near: Vector) -> Option<Vector> {
        let rooms = || {
            let own = self.rooms().iter().filter(move |room| room.owner == owner);
            // A chimney stands outside the walls, where it would hide the corners on its side.
            own.filter(|room| room.min.y < 1.0 && !room.id.ends_with(".stack"))
        };
        let low = rooms().map(|room| room.min).reduce(Vector::min)?;
        let high = rooms().map(|room| room.max).reduce(Vector::max)?;
        let far = |at: &Vector| (*at - near).with_y(0.0).length();
        rooms()
            .filter(|room| room.status != RoomStatus::Fallen)
            .flat_map(|room| {
                let corners = [
                    (room.min.x, room.min.z),
                    (room.min.x, room.max.z),
                    (room.max.x, room.min.z),
                    (room.max.x, room.max.z),
                ];
                corners.map(|(x, z)| Vector::new(x, 0.0, z))
            })
            .filter(|at| {
                let on = |x: f32, a: f32, b: f32| (x - a).abs().min((x - b).abs()) < 0.3;
                on(at.x, low.x, high.x) && on(at.z, low.z, high.z)
            })
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Digs the ground away below the footings that are between `from` and `to` metres from
    /// `corner`, seen from above. Once that is far enough, the room at the corner gives way.
    pub fn undermine(&mut self, owner: Owner, corner: Vector, from: f32, to: f32) {
        let feet: Vec<Vector> = self
            .footings(owner)
            .filter(|foot| (from..to).contains(&(*foot - corner).with_y(0.0).length()))
            .collect();
        for foot in feet {
            self.dig_at(foot - Vector::Y * BELOW, HOLE);
        }
        if to >= ENOUGH {
            self.house.undermine(corner, AT_CORNER);
        }
    }

    /// The closest piece of a wooden outer wall that a goat can reach: its middle, and the level
    /// direction out of the house.
    #[must_use]
    pub fn wooden_wall(&self, owner: Owner, near: Vector) -> Option<(Vector, Vector)> {
        let wood = self.materials().position(|name| name == "wood")?;
        let far = |piece: &Piece| (piece.centre() - near).length_squared();
        let walls = self.pieces().iter().enumerate().filter(|(i, piece)| {
            piece.owner == owner
                && piece.material == wood
                && piece.kind == PartKind::Wall
                && piece.shared.is_empty()
                && !piece.door
                && piece.centre().y < NECK
                && self.piece_stands(*i)
        });
        let (_, piece) = walls.min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
        let across = (piece.slab.pose.rotation * Vector::Z).with_y(0.0);
        let room = &self.rooms()[piece.room];
        let outside = piece.centre() - (room.min + room.max) / 2.0;
        let out = if across.dot(outside) < 0.0 {
            -across
        } else {
            across
        };
        Some((piece.centre(), out.normalize_or(Vector::Z)))
    }

    /// A goat bites into a wall.
    pub fn bite(&mut self, at: Vector, direction: Vector) {
        self.hit(at, direction, BITE);
    }
}
