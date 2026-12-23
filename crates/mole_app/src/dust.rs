//! Turns what happens in a step into clouds of dust, chips and clods.

use mole_art::palette::{self, Rgb};
use mole_guards::{Action, GuardEvent, Happening};
use mole_render::{Burst, Soil};
use mole_sim::{Event, Sim, UtilityKind, Vector};

use crate::Intent;

/// Landings below this many joules raise no dust, and dust is thickest at the second number.
const DUST_JOULES: [f32; 2] = [60.0, 6000.0];
/// More clouds in one step look no better.
const CLOUDS_PER_STEP: usize = 4;
/// Clouds that may wait for the next frame.
const MOST_WAITING: usize = 256;
/// Steps between two bursts of water or sparks from a broken pipe or cable.
const GUSH_STEPS: u32 = 12;

const UP: [f32; 3] = [0.0, 1.0, 0.0];

/// A cloud of dust or chips: what, where and in which direction.
pub type Cloud = (Burst, [f32; 3], [f32; 3]);

pub struct Dust {
    waiting: Vec<Cloud>,
    /// What the simulation's numbers for soils and materials look like.
    soils: Vec<Soil>,
    splinters: Vec<Rgb>,
    steps: u32,
}

impl Dust {
    pub fn new(sim: &Sim) -> Self {
        Self {
            waiting: Vec::new(),
            soils: sim.soil().kinds().iter().map(|k| soil(&k.name)).collect(),
            splinters: sim.materials().map(splinters).collect(),
            steps: 0,
        }
    }

    /// Raises the dust of the last step of the simulation.
    pub fn step(&mut self, sim: &Sim, intent: &Intent) {
        // Without a picture nobody takes the clouds, so do not let them pile up.
        self.waiting.truncate(MOST_WAITING);
        let look = Vector::new(
            intent.yaw.sin() * intent.pitch.cos(),
            intent.pitch.sin(),
            -intent.yaw.cos() * intent.pitch.cos(),
        );
        let clouds = self.waiting.len() + CLOUDS_PER_STEP;
        for event in sim.events() {
            if self.waiting.len() < clouds {
                self.waiting.extend(self.of(event, look));
            }
        }
        self.steps = self.steps.wrapping_add(1);
        if self.steps.is_multiple_of(GUSH_STEPS) {
            for utility in sim.utilities().iter().filter(|u| u.left > 0.0) {
                let burst = match utility.kind {
                    UtilityKind::WaterPipe => Burst::Splash,
                    UtilityKind::PowerCable => Burst::Sparks,
                };
                let at = utility.broken_at.map(|at| (burst, at.to_array(), UP));
                self.waiting.extend(at);
            }
        }
    }

    /// Blows and digging paws throw up soil, which also shows the mole where they came down.
    pub fn guards(&mut self, events: &[GuardEvent]) {
        for event in events {
            let at = match event.what {
                Happening::Acted {
                    action: Action::Whack | Action::Pounce,
                    target,
                } => target.on_ground(),
                Happening::Burrowed { .. } => event.at,
                _ => continue,
            };
            // Clods, not dust. Dust this close to the eye would hide everything.
            self.raise((Burst::Dig(Soil::Topsoil), [at.x, at.y, at.z], UP));
        }
    }

    /// Adds a cloud. For anything that is not an event of the simulation or the guards.
    pub fn raise(&mut self, cloud: Cloud) {
        self.waiting.push(cloud);
    }

    fn of(&self, event: &Event, look: Vector) -> Option<Cloud> {
        match *event {
            // Soil flies back towards the mole.
            Event::Dug { at, soil, .. } => Some((
                Burst::Dig(self.soils[soil]),
                at.to_array(),
                (-look).to_array(),
            )),
            // Chips that fly off without leaving a hole.
            Event::TooHard { at, soil } => Some((
                Burst::Splinters(self.soils[soil].color()),
                at.to_array(),
                (-look).to_array(),
            )),
            Event::Cracked { at, material, .. } => Some((
                Burst::Splinters(self.splinters[material]),
                at.to_array(),
                UP,
            )),
            Event::Impact { at, energy, .. } if energy > DUST_JOULES[0] => {
                let size = (energy / DUST_JOULES[1]).sqrt().clamp(0.15, 1.0);
                Some((Burst::Crash(size), at.to_array(), UP))
            }
            Event::Exploded { at, .. } => Some((Burst::Crash(1.0), at.to_array(), UP)),
            Event::CavedIn { at, soil, .. } => {
                Some((Burst::Dig(self.soils[soil]), at.to_array(), UP.map(|a| -a)))
            }
            Event::Fell { .. }
            | Event::Impact { .. }
            | Event::UtilityBroke { .. }
            | Event::UtilityEnded { .. } => None,
        }
    }

    /// Hands over the clouds since the last call.
    pub fn take(&mut self) -> impl Iterator<Item = Cloud> + '_ {
        self.waiting.drain(..)
    }

    /// What each soil of the simulation looks like.
    pub fn soils(&self) -> &[Soil] {
        &self.soils
    }
}

/// Names come from `mole_levels`. A test checks that this knows all of them.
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

/// Colour of the chips that fly off a material.
fn splinters(material: &str) -> Rgb {
    match material {
        "brick" => palette::BRICK,
        "stone" => palette::PATH_STONE,
        "concrete" => palette::CONCRETE,
        "glass" => palette::WINDOW_GLASS,
        "metal" => palette::METAL,
        "roof_tile" => palette::ROOF_BRICK,
        _ => palette::WOOD_LIGHT,
    }
}

#[cfg(test)]
mod tests {
    use mole_levels::campaign;

    use super::*;

    #[test]
    fn every_soil_and_material_has_its_own_look() {
        let rules = campaign().expect("the levels load").rules;
        let mut soils: Vec<Soil> = Vec::new();
        for name in rules.soils.keys() {
            assert!(!soils.contains(&soil(name)), "{name} looks like another");
            soils.push(soil(name));
        }
        let mut colours: Vec<Rgb> = Vec::new();
        for name in rules.materials.keys() {
            let new = splinters(name);
            assert!(!colours.contains(&new), "{name} looks like another");
            colours.push(new);
        }
    }
}
