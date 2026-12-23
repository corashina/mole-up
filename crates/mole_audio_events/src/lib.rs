//! Turns what the simulation and the guards report into sound.
//!
//! `mole_audio` knows nothing about physics and `mole_sim` knows nothing about sound; this crate
//! is the only place that knows both. Call [`SoundLink::step`] after every simulation step,
//! [`SoundLink::guards`] after every squad update and [`residents()`] after every step of theirs.
//! Once per frame, hand [`ear`] and [`SoundLink::scene`] to `GameAudio::update`.
//!
//! What it does not decide: `HouseDown`, sonar, fuses and menu sounds. The game reports those
//! to the [`Director`] itself, because only the level rules know when they happen.

mod guards;
mod hazards;
mod residents;
mod rubble;

use mole_audio::{Director, Ear, Event as Heard, Material, Scene, Soil};
use mole_sim::{Event, STEP, Sim, Vector};

use guards::Busy;
pub use residents::residents;
use rubble::{Falling, Hits};

/// The mole makes one crawling sound for this many metres.
const STRIDE: f32 = 0.55;
/// Speed at which crawling is as loud as it gets, in metres per second.
const FULL_SPEED: f32 = 4.0;
/// The mole has to be underground this long before breaking the lawn is worth a sound.
const DIVE_SECONDS: f32 = 0.6;

/// Carries events from one level to the [`Director`]. Make a new one for every level.
#[derive(Debug)]
pub struct SoundLink {
    soils: Vec<Soil>,
    materials: Vec<Material>,
    hits: Hits,
    falling: Falling,
    busy: Busy,
    walked: f32,
    underground: f32,
    /// How loud the paws are, 1 without upgrades. Quiet paws lower it.
    pub paws: f32,
}

impl SoundLink {
    #[must_use]
    pub fn new(sim: &Sim) -> Self {
        Self {
            soils: sim.soil().kinds().iter().map(|k| soil(&k.name)).collect(),
            materials: sim.materials().map(material).collect(),
            hits: Hits::default(),
            falling: Falling::default(),
            busy: Busy::default(),
            walked: 0.0,
            underground: 0.0,
            paws: 1.0,
        }
    }

    /// Reports everything that happened in the last simulation step. Call it after each step,
    /// also when one frame runs several, because the next step clears the events.
    pub fn step(&mut self, sim: &Sim, director: &mut Director) {
        self.mole(sim, director);
        self.falling.step(sim.damage_share());
        self.hits.start_step();
        for event in sim.events() {
            match *event {
                Event::Dug {
                    at, soil, strength, ..
                } => director.event(Heard::Dig {
                    soil: self.soils.get(soil).copied().unwrap_or(Soil::Topsoil),
                    at: at.into(),
                    strength: strength * self.paws,
                }),
                Event::TooHard { at, .. } => director.event(Heard::DigBlocked { at: at.into() }),
                Event::Cracked {
                    at,
                    material,
                    count,
                } => director.event(Heard::Break {
                    material: self.material(material),
                    at: at.into(),
                    pieces: count,
                }),
                Event::Impact {
                    at,
                    material,
                    energy,
                } => {
                    let material = self.material(material);
                    self.hits.add(at, material, energy);
                }
                Event::Fell { at, share } => {
                    if let Some(size) = self.falling.fell(share) {
                        director.event(Heard::Collapse {
                            at: at.into(),
                            size,
                        });
                    }
                }
                Event::CavedIn { .. }
                | Event::Exploded { .. }
                | Event::UtilityBroke { .. }
                | Event::UtilityEnded { .. } => hazards::hear(event, director),
            }
        }
        for hit in self.hits.hardest() {
            director.event(Heard::Impact {
                material: hit.material,
                at: hit.at.into(),
                energy: hit.energy,
            });
        }
    }

    /// The state of the level for this frame. `alertness` comes from `Squad::alertness`.
    #[must_use]
    pub fn scene(&self, sim: &Sim, alertness: f32) -> Scene {
        let strain = sim.strain();
        Scene {
            alertness,
            stress: strain.worst,
            weakest: strain.at.into(),
            collapsing: self.falling.is_falling(),
            menu: false,
            fight: false,
        }
    }

    fn mole(&mut self, sim: &Sim, director: &mut Director) {
        let mole = sim.mole();
        let speed = mole.velocity.length();
        if mole.burrowed || mole.grounded {
            self.walked += speed * STEP;
        }
        if self.walked >= STRIDE {
            self.walked = 0.0;
            director.event(Heard::Crawl {
                strength: speed / FULL_SPEED * self.paws,
            });
        }
        if mole.burrowed {
            self.underground += STEP;
        } else if mole.position.y > 0.0 {
            if self.underground > DIVE_SECONDS {
                director.event(Heard::Surface);
            }
            self.underground = 0.0;
        }
    }

    fn material(&self, index: usize) -> Material {
        self.materials.get(index).copied().unwrap_or(Material::Wood)
    }
}

/// Where the player listens from. `yaw` is the direction of the view in radians, as in
/// `mole_sim::Intent`.
#[must_use]
pub fn ear(eye: Vector, yaw: f32) -> Ear {
    Ear {
        at: eye.into(),
        right: [yaw.cos(), 0.0, yaw.sin()],
    }
}

/// The names come from the level files. A new one sounds like the most ordinary one until it
/// gets a sound of its own.
fn soil(name: &str) -> Soil {
    match name {
        "clay" => Soil::Clay,
        "sand" => Soil::Sand,
        "gravel" => Soil::Gravel,
        "rock" => Soil::Rock,
        "mud" => Soil::Mud,
        _ => Soil::Topsoil,
    }
}

fn material(name: &str) -> Material {
    match name {
        "brick" => Material::Brick,
        "stone" => Material::Stone,
        "concrete" => Material::Concrete,
        "glass" => Material::Glass,
        "metal" => Material::Metal,
        "roof_tile" => Material::RoofTile,
        _ => Material::Wood,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_in_the_level_files_has_its_own_sound() {
        let campaign = mole_levels::campaign().unwrap();
        let sim = Sim::new(&campaign.houses[0], &campaign.rules);
        let link = SoundLink::new(&sim);
        for (i, a) in link.soils.iter().enumerate() {
            assert!(!link.soils[..i].contains(a), "two soils sound like {a:?}");
        }
        for (i, a) in link.materials.iter().enumerate() {
            assert!(!link.materials[..i].contains(a), "two sound like {a:?}");
        }
    }

    #[test]
    fn right_is_right_of_where_the_mole_looks() {
        // Looking along -Z, right is +X. A quarter turn to the right looks along +X, right is +Z.
        assert_eq!(ear(Vector::ZERO, 0.0).right, [1.0, 0.0, 0.0]);
        let turned = ear(Vector::ZERO, std::f32::consts::FRAC_PI_2).right;
        assert!(turned[0].abs() < 1e-6 && turned[2] > 0.99);
    }
}
