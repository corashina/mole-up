//! The weather over a fight, together with the storms that somebody orders by phone.

use wars_core::{Air, Climate, Weather};
use wars_sim::STEP;
use wars_tools::{Storm, Tools};

pub struct Sky {
    climate: Climate,
    storms: Vec<Storm>,
    /// Thunder far away in the last step.
    thunder: bool,
}

impl Sky {
    #[must_use]
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            climate: Climate::new(seed),
            storms: Vec::new(),
            thunder: false,
        }
    }

    pub(crate) fn step(&mut self, tools: &Tools) {
        self.storms.clear();
        self.storms.extend(tools.storms());
        let strength = self.storms.iter().map(|storm| storm.cloud);
        let strength = strength.fold(0.0, f32::max);
        // A bolt has just struck when no time has passed since then.
        let bolt = |storm: &Storm| storm.bolt.is_some_and(|(_, since)| since <= 0.0);
        let bolt = self.storms.iter().any(bolt);
        self.thunder = self.climate.step(STEP, strength, bolt);
    }

    #[must_use]
    pub fn weather(&self) -> Weather {
        self.climate.weather()
    }

    /// Changes the weather at once. For tests and pictures.
    pub fn choose(&mut self, weather: Weather) {
        self.climate = Climate::of(weather, 1);
    }

    #[must_use]
    pub fn air(&self) -> Air {
        self.climate.air()
    }

    #[must_use]
    pub fn storms(&self) -> &[Storm] {
        &self.storms
    }

    /// Whether one hears thunder far away since the last step.
    #[must_use]
    pub fn thunders(&self) -> bool {
        self.thunder
    }
}
