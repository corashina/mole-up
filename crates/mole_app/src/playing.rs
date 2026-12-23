//! The house being played, with its sound and what the displays show of it. It knows nothing about
//! the browser.
//!
//! [`Playing::step`] follows every step of the simulation, and [`Playing::situation`] is read once in
//! each frame.

use mole_audio::{Director, Ear, Event as Heard, Scene};
use mole_audio_events::{SoundLink, ear, residents};
use mole_gear::Kit;
use mole_guards::Mood;
use mole_guide::{Guide, Lessons};
use mole_levels::{House, Rules};
use mole_sim::Sim;
use mole_ui::Hint;
use mole_ui::guide::GuideView;
use mole_ui::hud::{AlertStage, LIVES};

use crate::{Controls, Handling, Level};

/// What the displays show of the house being played.
#[derive(Clone, Copy, Debug)]
pub struct Situation {
    pub mole: [f32; 3],
    /// How much of the house has collapsed, 0 to 1.
    pub collapsed: f32,
    /// Load on the most strained joint still holding, where 1 is its limit.
    pub strain: f32,
    /// Times the guards can still catch the mole.
    pub hits_left: u8,
    pub alertness: f32,
    pub stage: AlertStage,
    pub hint: Option<Hint>,
}

impl Default for Situation {
    fn default() -> Self {
        Self {
            mole: [0.0; 3],
            collapsed: 0.0,
            strain: 0.0,
            hits_left: LIVES,
            alertness: 0.0,
            stage: AlertStage::Calm,
            hint: None,
        }
    }
}

pub struct Playing {
    pub level: Level,
    pub handling: Handling,
    sound: SoundLink,
    pub guide: Guide,
}

impl Playing {
    /// `sim` must be new. `kit` is what the mole carries, `seed` decides what happens by chance, and
    /// `lessons` is what the player knows already.
    #[must_use]
    pub fn new(
        sim: Sim,
        house: &House,
        rules: &Rules,
        kit: Kit,
        seed: u64,
        lessons: Lessons,
    ) -> Self {
        let level = Level::new(sim, house, rules, kit, seed);
        let mut sound = SoundLink::new(level.sim());
        sound.paws = level.gear().kit().paw_noise();
        Self {
            handling: Handling::new(house, &level),
            sound,
            guide: Guide::new(level.sim(), rules.win_share, lessons),
            level,
        }
    }

    /// Moves the house on by one step. `director` hears what happens, if there is sound.
    pub fn step(&mut self, controls: &mut Controls, director: Option<&mut Director>) {
        let intent = self.handling.steer(self.level.sim(), controls);
        let wins = self.level.step(&intent);
        self.handling.step(&mut self.level, &intent);
        let guards = self.level.guards();
        self.guide.step(
            self.level.sim(),
            guards.squad(),
            guards.events(),
            // During a run to a hole the mole does not go where the player looks.
            controls.intent().yaw,
        );
        let sounds = self.level.gear_mut().take_sounds();
        if let Some(director) = director {
            sounds.for_each(|sound| director.event(sound));
            let guards = self.level.guards();
            self.sound.step(self.level.sim(), director);
            self.sound
                .guards(guards.events(), guards.squad().guards(), director);
            residents(self.level.residents().events(), director);
            if wins {
                director.event(Heard::HouseDown);
            }
        }
    }

    #[must_use]
    pub fn situation(&self) -> Situation {
        let sim = self.level.sim();
        let squad = self.level.guards().squad();
        Situation {
            mole: self.level.mole_position().to_array(),
            collapsed: sim.damage_share(),
            strain: sim.strain().worst,
            hits_left: squad.hits_left() as u8,
            alertness: squad.alertness(),
            stage: stage(squad.mood()),
            hint: if self.guide.is_falling() {
                Some(Hint::HouseFalling)
            } else {
                self.level.gear().hint()
            },
        }
    }

    /// What the guide shows to a player who looks along `yaw`.
    #[must_use]
    pub fn help(&self, yaw: f32) -> GuideView {
        self.guide.view(self.level.sim(), yaw)
    }

    /// Where the player listens from, and how the house sounds in this frame.
    #[must_use]
    pub fn sound(&self, yaw: f32) -> (Ear, Scene) {
        let sim = self.level.sim();
        let alertness = self.level.guards().squad().alertness();
        (ear(sim.mole().eye(), yaw), self.sound.scene(sim, alertness))
    }
}

fn stage(mood: Mood) -> AlertStage {
    match mood {
        Mood::Calm => AlertStage::Calm,
        Mood::Curious => AlertStage::Curious,
        Mood::Alert => AlertStage::Alert,
        Mood::Hunting => AlertStage::Hunting,
    }
}
