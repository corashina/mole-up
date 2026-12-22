//! A level with real digging and a real collapse, drawn by `mole_render` as in the game.

use crate::level;
use crate::scenes::show_off;
use glam::Vec3;
use mole_art::palette;
use mole_art::soil::Soil;
use mole_render::{
    Action, Burst, Charge, Cloud, CloudKind, Frame, Kind, Level, Person, Piece, PieceMaterial,
    Pipe, Place, Renderer, Stats, Trap,
};
use mole_sim::{Claws, Event, STEP, Sim, SoilMesh, Vector};

/// Soil chunks to draw again in one frame.
const CHUNKS: usize = 8;

pub struct Play {
    /// The name that opens this level again.
    pub name: String,
    /// A camera distance that shows the whole house.
    pub distance: f32,
    renderer: Renderer,
    sim: Sim,
    soils: Vec<Soil>,
    materials: Vec<PieceMaterial>,
    mesh: SoilMesh,
    clock: f32,
    /// Time that no simulation step has used yet.
    left: f32,
    /// Whether the soil under one side of the house is going.
    pub undermine: bool,
    dig: bool,
    people: [Person; 2],
    /// What the buttons told the people to do, and since when.
    chosen: Option<(Action, f32)>,
    /// Shows a trap, a charge, smoke and water in the tunnel of level 1.
    pub tricks: bool,
    /// Turns off the lights in the house.
    pub blackout: bool,
}

impl Play {
    /// # Errors
    /// If the graphics driver refuses something.
    pub fn new(gl: glow::Context, number: usize) -> Result<Self, String> {
        let campaign = mole_levels::campaign().map_err(|e| e.to_string())?;
        let house = &campaign.houses[number];
        let mut renderer = Renderer::new(gl)?;
        let block = &house.blocks[0];
        renderer.set_level(Level {
            half: (house.ground.plot[0] * 0.5, house.ground.plot[1] * 0.5),
            house: (block.size[0], block.size[1]),
            home: mole_homes::home(house),
        });
        let pipes: Vec<Pipe> = house
            .utilities
            .iter()
            .map(|u| Pipe {
                kind: level::service(u.kind),
                path: &u.path,
            })
            .collect();
        renderer.set_pipes(&pipes);
        let mut sim = Sim::new(house, &campaign.rules);
        let slabs = level::slabs(&sim);
        let pieces: Vec<Piece> = slabs
            .iter()
            .map(|s| Piece {
                vertices: &s.vertices,
                indices: &s.indices,
                position: s.place.position,
                rotation: s.place.rotation,
                material: s.material,
                kind: s.kind,
            })
            .collect();
        renderer.set_pieces(&pieces)?;
        tunnel(&mut sim, house.start);
        let side = block.size[0] * 0.5;
        let person = |kind, action, x, z, yaw| Person {
            kind,
            action,
            seconds: 0.0,
            position: [x, 0.0, z],
            yaw,
        };
        let people = [
            person(Kind::Homeowner, Action::Alert, side + 1.9, 4.0, 0.4),
            person(Kind::Dog, Action::Idle, side + 3.1, 3.2, 0.0),
        ];
        let mut play = Self {
            name: format!("level{}", number + 1),
            distance: 4.4 + block.size[0].max(block.size[1]) * 0.75,
            soils: level::soils(&sim),
            materials: sim.materials().map(level::material).collect(),
            renderer,
            sim,
            mesh: SoilMesh::default(),
            clock: 0.0,
            left: 0.0,
            undermine: false,
            dig: false,
            people,
            chosen: None,
            tricks: false,
            blackout: false,
        };
        play.draw_soil(usize::MAX)?;
        Ok(play)
    }

    /// Makes everyone do one thing. Working people also mean a digging mole.
    pub fn act(&mut self, action: Option<Action>) {
        self.dig = action == Some(Action::Work);
        self.chosen = action.map(|a| (a, self.clock));
    }

    pub fn stats(&self) -> Stats {
        self.renderer.stats()
    }

    fn draw_soil(&mut self, limit: usize) -> Result<(), String> {
        for chunk in self.sim.take_changed_chunks(limit) {
            self.sim.soil().mesh_chunk(chunk, &mut self.mesh);
            let vertices = level::soil_vertices(&self.mesh, &self.soils);
            self.renderer
                .set_soil(chunk, &vertices, &self.mesh.indices)?;
        }
        Ok(())
    }

    fn step(&mut self, claw: Vec3) {
        if self.dig {
            self.sim.dig_at(claw.to_array().into(), &CLAWS);
        }
        if self.undermine {
            let feet: Vec<Vector> = self.sim.footings().filter(|p| p.x < 0.5).collect();
            for foot in feet {
                self.sim.dig_at(foot - Vector::Y * 0.4, &CLAWS);
            }
        }
        self.sim.step(&mole_sim::Intent::default());
        for event in self.sim.events() {
            let (what, at) = match *event {
                Event::Dug { at, soil, .. } => (Burst::Dig(self.soils[soil]), at),
                Event::Cracked { at, material, .. } => (splinters(self.materials[material]), at),
                Event::Impact { at, energy, .. } if energy > 60.0 => {
                    (Burst::Crash((energy / 4000.0).sqrt().clamp(0.15, 1.0)), at)
                }
                _ => continue,
            };
            self.renderer.burst(what, at.to_array(), [0.0, 1.0, 0.0]);
        }
    }

    pub fn frame(
        &mut self,
        dt: f32,
        size: (u32, u32),
        eye: Vec3,
        yaw: f32,
        pitch: f32,
    ) -> Result<(), String> {
        self.clock += dt;
        self.left = (self.left + dt).min(0.1);
        let look = Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        );
        while self.left >= STEP {
            self.left -= STEP;
            self.step(eye + look * 1.1);
        }
        self.draw_soil(CHUNKS)?;
        let blend = self.left / STEP;
        let places: Vec<Place> = (0..self.sim.pieces().len())
            .map(|i| {
                level::place(
                    self.sim.piece_pose_between(i, blend),
                    self.sim.piece_cracks(i),
                )
            })
            .collect();
        for (person, own) in self.people.iter_mut().zip([Action::Alert, Action::Idle]) {
            (person.action, person.seconds) = match self.chosen {
                Some((action, start)) => show_off(action, self.clock - start),
                None => (own, self.clock),
            };
        }
        let swell = |offset: f32| ((self.clock * 0.5 + offset).sin() * 1.5 + 1.0).clamp(0.0, 1.0);
        let cloud = |kind, position, strength| Cloud {
            kind,
            position,
            radius: 2.4,
            strength,
        };
        let clouds = [
            cloud(CloudKind::Smoke, [-2.0, -2.0, 4.6], swell(0.0)),
            cloud(CloudKind::Water, [-1.0, -2.5, 1.0], swell(3.0)),
        ];
        let armed = ((self.clock % 3.0) * 4.0).min(1.0);
        let traps = [Trap {
            position: [-1.6, -2.55, 3.1],
            armed,
        }];
        let charges = [Charge {
            position: [-1.1, -2.3, 3.4],
            fuse: 1.0 - self.clock % 5.0 / 5.0,
        }];
        self.renderer.frame(&Frame {
            size,
            eye: eye.to_array(),
            yaw,
            pitch,
            dt,
            dig: f32::from(u8::from(self.dig)),
            places: &places,
            people: &self.people,
            sonar: None,
            blackout: self.blackout,
            traps: if self.tricks { &traps } else { &[] },
            charges: if self.tricks { &charges } else { &[] },
            clouds: if self.tricks { &clouds } else { &[] },
            ..Frame::default()
        })
    }
}

const CLAWS: Claws = Claws {
    speed: 3.0,
    hardness: 3,
    radius: 0.9,
};

fn splinters(material: PieceMaterial) -> Burst {
    Burst::Splinters(match material {
        PieceMaterial::Brick => palette::BRICK,
        PieceMaterial::RoofTile => palette::ROOF_BRICK,
        PieceMaterial::Wood => palette::WOOD_LIGHT,
        PieceMaterial::Glass => palette::WINDOW_GLASS,
        _ => palette::CONCRETE,
    })
}

/// A tunnel from the start to the edge of the house, to look around in.
fn tunnel(sim: &mut Sim, [x, z]: [f32; 2]) {
    let path = [
        Vector::new(x, 0.2, z),
        Vector::new(x + 0.6, -1.6, z - 2.6),
        Vector::new(-2.0, -2.0, 4.6),
        Vector::new(-1.0, -2.6, 1.0),
    ];
    for pair in path.windows(2) {
        let steps = ((pair[1] - pair[0]).length() / 0.3) as i32;
        for i in 0..steps {
            let at = pair[0] + (pair[1] - pair[0]) * (i as f32 / steps as f32);
            for _ in 0..40 {
                sim.dig_at(at, &CLAWS);
            }
        }
    }
}
