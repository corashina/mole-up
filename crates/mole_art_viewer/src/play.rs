//! Level 1 drawn by `mole_render`, the way the game does it.

use crate::level::{self, Slab};
use crate::scenes::show_off;
use glam::Vec3;
use mole_art::soil::Soil;
use mole_render::{Action, Burst, Frame, Kind, Level, Person, Piece, Place, Renderer, Stats};

pub struct Play {
    renderer: Renderer,
    slabs: Vec<Slab>,
    clock: f32,
    /// Seconds since the house gave way.
    pub fall: Option<f32>,
    dig: bool,
    /// What the buttons told the people to do, and since when.
    chosen: Option<(Action, f32)>,
}

impl Play {
    pub fn new(gl: glow::Context) -> Result<Self, String> {
        let campaign = mole_levels::campaign().map_err(|e| e.to_string())?;
        let house = &campaign.houses[0];
        let mut renderer = Renderer::new(gl)?;
        let block = &house.blocks[0];
        renderer.set_level(Level {
            half: (house.ground.plot[0] * 0.5, house.ground.plot[1] * 0.5),
            house: (block.size[0], block.size[1]),
        });
        for (i, (vertices, indices)) in level::soil(house).iter().enumerate() {
            renderer.set_soil(i, vertices, indices)?;
        }
        let slabs = level::slabs(house, &campaign.rules);
        let pieces: Vec<Piece> = slabs
            .iter()
            .map(|s| Piece {
                vertices: &s.vertices,
                indices: &s.indices,
                position: s.position.to_array(),
                rotation: s.rotation.to_array(),
                material: s.material,
                kind: s.kind,
            })
            .collect();
        renderer.set_pieces(&pieces)?;
        Ok(Self {
            renderer,
            slabs,
            clock: 0.0,
            fall: None,
            dig: false,
            chosen: None,
        })
    }

    /// Makes everyone do one thing. Working people also mean a digging mole.
    pub fn act(&mut self, action: Option<Action>) {
        self.dig = action == Some(Action::Work);
        self.chosen = action.map(|a| (a, self.clock));
    }

    pub fn stats(&self) -> Stats {
        self.renderer.stats()
    }

    pub fn frame(
        &mut self,
        dt: f32,
        size: (u32, u32),
        eye: Vec3,
        yaw: f32,
        pitch: f32,
    ) -> Result<(), String> {
        let before = self.clock;
        self.clock += dt;
        let look = Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        );
        if self.dig && (self.clock * 5.0).floor() != (before * 5.0).floor() {
            let at = (eye + look * 1.1).to_array();
            self.renderer
                .burst(Burst::Dig(Soil::Clay), at, (-look).to_array());
        }
        let mut places = Vec::new();
        if let Some(fall) = &mut self.fall {
            let was = *fall;
            *fall += dt;
            places.extend(self.slabs.iter().enumerate().map(|(i, slab)| {
                let (at, turn) = level::fallen(slab, i, *fall);
                let (last, _) = level::fallen(slab, i, was);
                let (next, _) = level::fallen(slab, i, *fall + dt);
                if i % 4 == 0 && last.y > at.y + 0.01 && next.y == at.y {
                    self.renderer
                        .burst(Burst::Crash(0.4), at.to_array(), [0.0, 1.0, 0.0]);
                }
                Place {
                    position: at.to_array(),
                    rotation: turn.to_array(),
                    crack: (*fall * 0.4).min(1.0),
                }
            }));
        }
        let person = |kind, own, x: f32, z: f32, yaw| {
            let (action, seconds) = match self.chosen {
                Some((action, start)) => show_off(action, self.clock - start),
                None => (own, self.clock),
            };
            Person {
                kind,
                action,
                seconds,
                position: [x, 0.0, z],
                yaw,
            }
        };
        let people = [
            person(Kind::Homeowner, Action::Alert, 4.6, 4.0, 0.4),
            person(Kind::Dog, Action::Idle, 5.8, 3.2, 0.0),
        ];
        self.renderer.frame(&Frame {
            size,
            eye: eye.to_array(),
            yaw,
            pitch,
            dt,
            dig: f32::from(u8::from(self.dig)),
            places: &places,
            people: &people,
            ..Frame::default()
        })
    }
}
