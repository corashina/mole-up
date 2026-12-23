//! The lamps in the rooms. A lamp lights its own room only, so that nothing shines through walls,
//! and it goes out when the piece that holds it falls.

use feud_art::home::Home;
use feud_art::mesh::Material;
use feud_art::shader::LAMPS;
use glam::{Quat, Vec3};

use crate::rooms;
use crate::trim::{self, Standing};

/// Corners of walls lie on the border of a room. With this they count as inside.
const EDGE: f32 = 0.12;
/// Farther than this from its place, a piece has pulled the wire out.
const TORN: f32 = 0.08;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    /// The room, on the plot once [`Self::on_plot`] has moved it there.
    lo: Vec3,
    hi: Vec3,
    at: Vec3,
    /// The number of the piece that holds it.
    piece: usize,
    pub on: bool,
}

/// The highest lamp of each room.
pub fn find(home: &Home, standing: &[Standing]) -> Vec<Lamp> {
    let mut best: Vec<Option<Lamp>> = vec![None; home.rooms.len()];
    for fitting in home.fittings.iter().filter(|f| f.inside) {
        let glows = |m: f32| m == Material::Glow as u8 as f32;
        let bright = || {
            let all = fitting.mesh.vertices.iter();
            all.filter(|v| glows(f32::from(v.info[0])))
        };
        let count = bright().count();
        let Some(piece) = trim::nearest(standing, fitting.hold).filter(|_| count > 0) else {
            continue;
        };
        let at = bright().map(|v| v.position()).sum::<Vec3>() / count as f32;
        let number = rooms::room(home, at);
        let Some(room) = home.rooms.get(number) else {
            continue;
        };
        if best[number].is_none_or(|old| old.at.y < at.y) {
            best[number] = Some(Lamp {
                lo: room.min,
                hi: room.max,
                at,
                piece,
                on: true,
            });
        }
    }
    best.into_iter().flatten().collect()
}

impl Lamp {
    /// From the space of the house to the plot. The turn is none or half a turn.
    pub fn on_plot(self, turn: Quat, middle: f32) -> Self {
        let place = |p: Vec3| turn * p + Vec3::Z * middle;
        let (a, b) = (place(self.lo), place(self.hi));
        Self {
            lo: a.min(b),
            hi: a.max(b),
            at: place(self.at),
            ..self
        }
    }

    /// Call it when pieces have moved. `moved` tells how far.
    pub fn follow(&mut self, moved: impl Fn(usize) -> f32) {
        self.on = moved(self.piece) < TORN;
    }

    fn away(&self, eye: Vec3) -> f32 {
        eye.distance_squared(eye.clamp(self.lo, self.hi))
    }
}

/// The nearest rooms with a lit lamp for the shader, one matrix each: the low corner with a 1 for a
/// lamp, the high corner, and the lamp.
pub fn nearest<'a>(all: impl Iterator<Item = &'a Lamp>, eye: Vec3) -> [[f32; 16]; LAMPS] {
    let mut lit: Vec<&Lamp> = all.filter(|l| l.on).collect();
    lit.sort_by(|a, b| a.away(eye).total_cmp(&b.away(eye)));
    let mut out = [[0.0; 16]; LAMPS];
    for (m, l) in out.iter_mut().zip(lit) {
        m[..3].copy_from_slice(&(l.lo - EDGE).to_array());
        m[3] = 1.0;
        m[4..7].copy_from_slice(&(l.hi + EDGE).to_array());
        m[8..11].copy_from_slice(&l.at.to_array());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn lamp(x: f32) -> Lamp {
        Lamp {
            lo: Vec3::new(x, 0.0, 1.0),
            hi: Vec3::new(x + 3.0, 2.5, 4.0),
            at: Vec3::new(x + 1.0, 2.0, 2.0),
            piece: 7,
            on: true,
        }
    }

    #[test]
    fn a_room_turns_with_its_house() {
        let l = lamp(1.0).on_plot(Quat::from_rotation_y(PI), 10.0);
        assert!(l.lo.abs_diff_eq(Vec3::new(-4.0, 0.0, 6.0), 1e-4), "{l:?}");
        assert!(l.hi.abs_diff_eq(Vec3::new(-1.0, 2.5, 9.0), 1e-4), "{l:?}");
        assert!(l.at.abs_diff_eq(Vec3::new(-2.0, 2.0, 8.0), 1e-4), "{l:?}");
    }

    #[test]
    fn the_nearest_lit_lamps_come_first() {
        let mut all: Vec<Lamp> = (0..20).map(|i| lamp(4.0 * i as f32)).collect();
        all[0].follow(|piece| piece as f32);
        let sent = nearest(all.iter(), Vec3::new(5.0, 1.0, 2.0));
        assert_eq!(sent[0][0], 4.0 - EDGE);
        assert!(sent.iter().all(|m| m[3] == 1.0 && m[0] > 0.0));
        assert_eq!(nearest([].iter(), Vec3::ZERO), [[0.0; 16]; LAMPS]);
    }
}
