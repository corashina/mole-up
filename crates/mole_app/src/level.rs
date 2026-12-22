//! One house while it is played. It joins the simulation to the sound and the dust, and it decides when the
//! level is won. It knows nothing about the browser.

use mole_art::palette::{self, Rgb};
use mole_audio::{Ear, Event as Heard, Material, Scene, Soil};
use mole_levels::{House, Rules};
use mole_render::{Burst, Soil as SoilLook};
use mole_sim::{Event, STEP, Sim, Vector};

use crate::Intent;

/// The mole makes one crawling sound for each body length.
const BODY_LENGTH: f32 = 0.64;
/// The sound calls it a collapse for this long after a section let go.
const COLLAPSE_SECONDS: f32 = 2.5;
/// Landings below this many joules raise no dust, and dust is thickest at the second number.
const DUST_JOULES: [f32; 2] = [60.0, 6000.0];
/// More clouds in one step look no better.
const CLOUDS_PER_STEP: usize = 4;

/// Sounds or clouds that may wait for the next frame.
const MOST_WAITING: usize = 256;

/// A cloud of dust or chips: what, where and in which direction.
pub type Dust = (Burst, [f32; 3], [f32; 3]);

pub struct Level {
    sim: Sim,
    win_share: f32,
    /// What the simulation's numbers for soils and materials sound like.
    soils: Vec<(Soil, SoilLook)>,
    materials: Vec<(Material, Rgb)>,
    won: bool,
    crawled: f32,
    collapse_left: f32,
    heard: Vec<Heard>,
    dust: Vec<Dust>,
    /// Where the eye was one step ago.
    last_eye: Vector,
}

impl Level {
    #[must_use]
    pub fn new(house: &House, rules: &Rules) -> Self {
        let sim = Sim::new(house, rules);
        Self {
            soils: sim
                .soil()
                .kinds()
                .iter()
                .map(|kind| soil(&kind.name))
                .collect(),
            materials: sim.materials().map(material).collect(),
            win_share: rules.win_share,
            last_eye: sim.mole().eye(),
            sim,
            won: false,
            crawled: 0.0,
            collapse_left: 0.0,
            heard: Vec::new(),
            dust: Vec::new(),
        }
    }

    /// Moves the level on by one step of the simulation.
    pub fn step(&mut self, intent: &Intent) {
        let before = *self.sim.mole();
        self.sim.step(&mole_sim::Intent {
            forward: intent.forward,
            right: intent.right,
            yaw: intent.yaw,
            pitch: intent.pitch,
            dig: intent.dig,
            up: intent.climb,
        });
        self.collapse_left -= STEP;
        self.last_eye = before.eye();

        // Without sound or picture nobody takes these, so do not let them pile up.
        self.heard.truncate(MOST_WAITING);
        self.dust.truncate(MOST_WAITING);

        let mole = *self.sim.mole();
        if before.burrowed && !mole.burrowed {
            self.heard.push(Heard::Surface);
        }
        if mole.burrowed || mole.grounded {
            self.crawled += mole.position.distance(before.position);
        }
        if self.crawled >= BODY_LENGTH {
            self.crawled = 0.0;
            self.heard.push(Heard::Crawl { strength: 1.0 });
        }
        let look = Vector::new(
            intent.yaw.sin() * intent.pitch.cos(),
            intent.pitch.sin(),
            -intent.yaw.cos() * intent.pitch.cos(),
        );
        let clouds = self.dust.len() + CLOUDS_PER_STEP;
        for event in self.sim.events() {
            if let Event::Fell { .. } = event {
                self.collapse_left = COLLAPSE_SECONDS;
            }
            self.heard.push(self.sound_of(event));
            if self.dust.len() < clouds {
                self.dust.extend(self.dust_of(event, look));
            }
        }
        if !self.won && self.sim.damage_share() >= self.win_share {
            self.won = true;
            self.heard.push(Heard::HouseDown);
        }
    }

    fn sound_of(&self, event: &Event) -> Heard {
        match *event {
            Event::Dug {
                at, soil, strength, ..
            } => Heard::Dig {
                soil: self.soils[soil].0,
                at: at.to_array(),
                strength,
            },
            Event::TooHard { at, .. } => Heard::DigBlocked { at: at.to_array() },
            Event::Cracked {
                at,
                material,
                count,
            } => Heard::Break {
                material: self.materials[material].0,
                at: at.to_array(),
                pieces: count,
            },
            Event::Impact {
                at,
                material,
                energy,
            } => Heard::Impact {
                material: self.materials[material].0,
                at: at.to_array(),
                energy,
            },
            Event::Fell { at, share } => Heard::Collapse {
                at: at.to_array(),
                size: share,
            },
        }
    }

    fn dust_of(&self, event: &Event, look: Vector) -> Option<Dust> {
        let up = [0.0, 1.0, 0.0];
        match *event {
            // Soil flies back towards the mole.
            Event::Dug { at, soil, .. } => Some((
                Burst::Dig(self.soils[soil].1),
                at.to_array(),
                (-look).to_array(),
            )),
            Event::Cracked { at, material, .. } => Some((
                Burst::Splinters(self.materials[material].1),
                at.to_array(),
                up,
            )),
            Event::Impact { at, energy, .. } if energy > DUST_JOULES[0] => {
                let size = (energy / DUST_JOULES[1]).sqrt().clamp(0.15, 1.0);
                Some((Burst::Crash(size), at.to_array(), up))
            }
            _ => None,
        }
    }

    /// Hands over the clouds since the last call.
    pub fn take_dust(&mut self) -> impl Iterator<Item = Dust> + '_ {
        self.dust.drain(..)
    }

    /// Soil chunks to draw again, at most `limit` of them.
    pub fn take_changed_chunks(&mut self, limit: usize) -> Vec<usize> {
        self.sim.take_changed_chunks(limit)
    }

    /// What each soil of the simulation looks like.
    pub fn soils(&self) -> impl Iterator<Item = SoilLook> + '_ {
        self.soils.iter().map(|soil| soil.1)
    }

    /// Where the player looks from. `blend` is how far the next step is, from 0 to 1. Without it
    /// the view would stutter on a screen that is not as fast as the simulation.
    #[must_use]
    pub fn eye(&self, blend: f32) -> [f32; 3] {
        self.last_eye.lerp(self.sim.mole().eye(), blend).to_array()
    }

    /// Hands over what there was to hear since the last call.
    pub fn take_heard(&mut self) -> impl Iterator<Item = Heard> + '_ {
        self.heard.drain(..)
    }

    /// Where the player listens from.
    #[must_use]
    pub fn ear(&self, yaw: f32) -> Ear {
        Ear {
            at: self.sim.mole().eye().to_array(),
            right: [yaw.cos(), 0.0, yaw.sin()],
        }
    }

    /// What the music and the creaks follow.
    #[must_use]
    pub fn scene(&self) -> Scene {
        let strain = self.sim.strain();
        Scene {
            stress: strain.worst.min(1.0),
            weakest: strain.at.to_array(),
            collapsing: self.collapse_left > 0.0,
            ..Scene::default()
        }
    }

    #[must_use]
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    #[must_use]
    pub fn won(&self) -> bool {
        self.won
    }

    #[must_use]
    pub fn mole_position(&self) -> Vector {
        self.sim.mole().position
    }
}

/// Sound and look. Names come from `mole_levels`. A test checks that this knows all of them.
fn soil(name: &str) -> (Soil, SoilLook) {
    match name {
        "clay" => (Soil::Clay, SoilLook::Clay),
        "sand" => (Soil::Sand, SoilLook::Sand),
        "gravel" => (Soil::Gravel, SoilLook::Gravel),
        "rock" => (Soil::Rock, SoilLook::Rock),
        "mud" => (Soil::Mud, SoilLook::Mud),
        _ => (Soil::Topsoil, SoilLook::Topsoil),
    }
}

/// Sound, and colour of the splinters.
fn material(name: &str) -> (Material, Rgb) {
    match name {
        "brick" => (Material::Brick, palette::BRICK),
        "stone" => (Material::Stone, palette::PATH_STONE),
        "concrete" => (Material::Concrete, palette::CONCRETE),
        "glass" => (Material::Glass, palette::WINDOW_GLASS),
        "metal" => (Material::Metal, palette::METAL),
        "roof_tile" => (Material::RoofTile, palette::ROOF_BRICK),
        _ => (Material::Wood, palette::WOOD_LIGHT),
    }
}

#[cfg(test)]
mod tests {
    use mole_levels::campaign;

    use super::*;

    fn shed() -> Level {
        let campaign = campaign().expect("the levels load");
        Level::new(&campaign.houses[0], &campaign.rules)
    }

    /// Heads for a point like a player would: look at it and dig.
    fn dig_towards(level: &mut Level, target: [f32; 3], seconds: f32) -> Vec<Heard> {
        let mut heard = Vec::new();
        for _ in 0..(seconds / STEP) as usize {
            let way = Vector::from_array(target) - level.sim.mole().eye();
            if way.length() < 0.5 {
                break;
            }
            level.step(&Intent {
                forward: 1.0,
                dig: true,
                yaw: way.x.atan2(-way.z),
                pitch: way.y.atan2(way.x.hypot(way.z)),
                ..Intent::default()
            });
            heard.extend(level.take_heard());
        }
        heard
    }

    #[test]
    fn digging_is_heard_in_the_soil_it_happens_in() {
        let mut level = shed();
        let heard = dig_towards(&mut level, [-5.0, -3.0, 5.0], 4.0);
        let in_soil = |wanted| {
            heard
                .iter()
                .any(|h| matches!(h, Heard::Dig { soil, .. } if *soil == wanted))
        };
        assert!(in_soil(Soil::Topsoil), "the shed starts in topsoil");
        assert!(in_soil(Soil::Clay), "clay starts at 1.5 m");
        assert!(heard.iter().any(|h| matches!(h, Heard::Crawl { .. })));
    }

    #[test]
    fn the_level_is_won_once_and_with_sound() {
        let mut level = shed();
        let mut heard = dig_towards(&mut level, [-3.5, -1.2, 5.0], 5.0);
        assert!(!level.won());
        for [x, z] in [
            [-2.4, 1.9],
            [0.0, 1.9],
            [2.4, 1.9],
            [2.4, -1.9],
            [0.0, -1.9],
            [-2.4, -1.9],
        ] {
            heard.extend(dig_towards(&mut level, [x, -1.0, z], 4.0));
        }
        let mut collapsed = false;
        for _ in 0..600 {
            level.step(&Intent::default());
            collapsed |= level.scene().collapsing;
            heard.extend(level.take_heard());
        }
        assert!(level.won() && collapsed);
        let count = |wanted: fn(&Heard) -> bool| heard.iter().filter(|h| wanted(h)).count();
        assert_eq!(count(|h| matches!(h, Heard::HouseDown)), 1);
        assert!(count(|h| matches!(h, Heard::Break { .. })) > 0);
        assert!(count(|h| matches!(h, Heard::Collapse { .. })) > 0);
    }

    #[test]
    fn every_soil_and_material_has_its_own_sound() {
        let rules = campaign().expect("the levels load").rules;
        let mut soils: Vec<Soil> = Vec::new();
        for name in rules.soils.keys() {
            let new = soil(name).0;
            assert!(!soils.contains(&new), "{name} sounds like another");
            soils.push(new);
        }
        let mut materials: Vec<Material> = Vec::new();
        for name in rules.materials.keys() {
            let new = material(name).0;
            assert!(!materials.contains(&new), "{name} sounds like another");
            materials.push(new);
        }
    }
}
