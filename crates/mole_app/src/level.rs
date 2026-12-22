//! One house while it is played. It joins the simulation to the sound, and it decides when the
//! level is won. It knows nothing about the browser.

use mole_audio::{Ear, Event as Heard, Material, Scene, Soil};
use mole_levels::{House, Rules};
use mole_sim::{Event, STEP, Sim, Vector};

use crate::Intent;

/// The mole makes one crawling sound for each body length.
const BODY_LENGTH: f32 = 0.64;
/// The sound calls it a collapse for this long after a section let go.
const COLLAPSE_SECONDS: f32 = 2.5;

pub struct Level {
    sim: Sim,
    win_share: f32,
    /// What the simulation's numbers for soils and materials sound like.
    soils: Vec<Soil>,
    materials: Vec<Material>,
    won: bool,
    crawled: f32,
    collapse_left: f32,
    heard: Vec<Heard>,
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
            sim,
            won: false,
            crawled: 0.0,
            collapse_left: 0.0,
            heard: Vec::new(),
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
            up: intent.surface,
        });
        self.collapse_left -= STEP;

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
        for event in self.sim.events() {
            if let Event::Fell { .. } = event {
                self.collapse_left = COLLAPSE_SECONDS;
            }
            self.heard.push(self.sound_of(event));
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
                soil: self.soils[soil],
                at: at.to_array(),
                strength,
            },
            Event::TooHard { at, .. } => Heard::DigBlocked { at: at.to_array() },
            Event::Cracked {
                at,
                material,
                count,
            } => Heard::Break {
                material: self.materials[material],
                at: at.to_array(),
                pieces: count,
            },
            Event::Impact {
                at,
                material,
                energy,
            } => Heard::Impact {
                material: self.materials[material],
                at: at.to_array(),
                energy,
            },
            Event::Fell { at, share } => Heard::Collapse {
                at: at.to_array(),
                size: share,
            },
        }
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
            assert!(!soils.contains(&soil(name)), "{name} sounds like another");
            soils.push(soil(name));
        }
        let mut materials: Vec<Material> = Vec::new();
        for name in rules.materials.keys() {
            let new = material(name);
            assert!(!materials.contains(&new), "{name} sounds like another");
            materials.push(new);
        }
    }
}
