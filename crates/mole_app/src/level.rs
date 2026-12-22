//! One house while it is played. It turns the simulation's events into dust, and it decides when
//! the level is won. It knows nothing about the browser.

use mole_art::palette::{self, Rgb};
use mole_guards::{Action, Happening};
use mole_levels::{House, Rules};
use mole_render::{Burst, Soil};
use mole_sim::{Event, Sim, Vector};

use crate::{Guards, Intent};

/// Landings below this many joules raise no dust, and dust is thickest at the second number.
const DUST_JOULES: [f32; 2] = [60.0, 6000.0];
/// More clouds in one step look no better.
const CLOUDS_PER_STEP: usize = 4;

/// Clouds that may wait for the next frame.
const MOST_WAITING: usize = 256;

/// A cloud of dust or chips: what, where and in which direction.
pub type Dust = (Burst, [f32; 3], [f32; 3]);

pub struct Level {
    sim: Sim,
    guards: Guards,
    win_share: f32,
    won: bool,
    /// What the simulation's numbers for soils and materials look like.
    soils: Vec<Soil>,
    splinters: Vec<Rgb>,
    dust: Vec<Dust>,
}

impl Level {
    /// `seed` decides what the guards do by chance.
    #[must_use]
    pub fn new(house: &House, rules: &Rules, seed: u64) -> Self {
        let sim = Sim::new(house, rules);
        Self {
            guards: Guards::new(house, &sim, seed),
            win_share: rules.win_share,
            won: false,
            soils: sim.soil().kinds().iter().map(|k| soil(&k.name)).collect(),
            splinters: sim.materials().map(splinters).collect(),
            dust: Vec::new(),
            sim,
        }
    }

    /// Moves the level on by one step of the simulation. Returns whether this step won it.
    pub fn step(&mut self, intent: &Intent) -> bool {
        self.sim.step(&mole_sim::Intent {
            forward: intent.forward,
            right: intent.right,
            yaw: intent.yaw,
            pitch: intent.pitch,
            dig: intent.dig,
            up: intent.climb,
        });
        self.raise_dust(intent);
        self.guards.step(&mut self.sim);
        self.raise_dust_of_guards();
        let wins = !self.won && self.sim.damage_share() >= self.win_share;
        self.won |= wins;
        wins
    }

    fn raise_dust(&mut self, intent: &Intent) {
        // Without a picture nobody takes the clouds, so do not let them pile up.
        self.dust.truncate(MOST_WAITING);
        let look = Vector::new(
            intent.yaw.sin() * intent.pitch.cos(),
            intent.pitch.sin(),
            -intent.yaw.cos() * intent.pitch.cos(),
        );
        let clouds = self.dust.len() + CLOUDS_PER_STEP;
        for event in self.sim.events() {
            if self.dust.len() < clouds {
                self.dust.extend(self.dust_of(event, look));
            }
        }
    }

    /// Blows and digging paws throw up soil, which also shows the mole where they came down.
    fn raise_dust_of_guards(&mut self) {
        for event in self.guards.events() {
            let at = match event.what {
                Happening::Acted {
                    action: Action::Whack | Action::Pounce,
                    target,
                } => target.on_ground(),
                Happening::Burrowed { .. } => event.at,
                _ => continue,
            };
            // Clods, not dust. Dust this close to the eye would hide everything.
            self.dust.push((
                Burst::Dig(Soil::Topsoil),
                [at.x, at.y, at.z],
                [0.0, 1.0, 0.0],
            ));
        }
    }

    fn dust_of(&self, event: &Event, look: Vector) -> Option<Dust> {
        let up = [0.0, 1.0, 0.0];
        match *event {
            // Soil flies back towards the mole.
            Event::Dug { at, soil, .. } => Some((
                Burst::Dig(self.soils[soil]),
                at.to_array(),
                (-look).to_array(),
            )),
            Event::Cracked { at, material, .. } => Some((
                Burst::Splinters(self.splinters[material]),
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
    pub fn soils(&self) -> &[Soil] {
        &self.soils
    }

    #[must_use]
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    #[must_use]
    pub fn guards(&self) -> &Guards {
        &self.guards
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
    use mole_sim::STEP;

    use super::*;

    fn shed() -> Level {
        let campaign = campaign().expect("the levels load");
        Level::new(&campaign.houses[0], &campaign.rules, 1)
    }

    /// Heads for a point like a player would: look at it and dig. Returns how often it won.
    fn dig_towards(level: &mut Level, target: [f32; 3], seconds: f32) -> usize {
        let mut wins = 0;
        for _ in 0..(seconds / STEP) as usize {
            let way = Vector::from_array(target) - level.sim.mole().eye();
            if way.length() < 0.5 {
                break;
            }
            wins += usize::from(level.step(&Intent {
                forward: 1.0,
                dig: true,
                yaw: way.x.atan2(-way.z),
                pitch: way.y.atan2(way.x.hypot(way.z)),
                ..Intent::default()
            }));
        }
        wins
    }

    #[test]
    fn digging_throws_up_the_soil_it_happens_in() {
        let mut level = shed();
        dig_towards(&mut level, [-5.0, -3.0, 5.0], 4.0);
        let dust: Vec<Dust> = level.take_dust().collect();
        let in_soil = |soil| dust.iter().any(|cloud| cloud.0 == Burst::Dig(soil));
        assert!(in_soil(Soil::Topsoil), "the shed starts in topsoil");
        assert!(in_soil(Soil::Clay), "clay starts at 1.5 m");
        assert_eq!(level.take_dust().count(), 0, "each cloud comes once");
    }

    #[test]
    fn the_level_is_won_once() {
        let mut level = shed();
        let mut wins = dig_towards(&mut level, [-3.5, -1.2, 5.0], 5.0);
        assert!(!level.won());
        for [x, z] in [
            [-2.4, 1.9],
            [0.0, 1.9],
            [2.4, 1.9],
            [2.4, -1.9],
            [0.0, -1.9],
            [-2.4, -1.9],
        ] {
            wins += dig_towards(&mut level, [x, -1.0, z], 4.0);
        }
        wins += (0..600).filter(|_| level.step(&Intent::default())).count();
        assert!(level.won());
        assert_eq!(wins, 1);
        let crashed = level
            .take_dust()
            .any(|cloud| matches!(cloud.0, Burst::Crash(_)));
        assert!(crashed, "a falling house raises dust");
    }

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
