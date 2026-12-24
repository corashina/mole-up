//! The weather over a fight, together with the storms that somebody orders by phone.

use wars_core::{Air, Climate, Weather};
use wars_sim::STEP;
use wars_tools::{Storm, Tools};

/// After the end of a fight, a storm goes away within so many seconds.
const CLEARS: f32 = 3.0;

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

    /// `over` is for how many seconds the fight has been over. The tools stand still then.
    pub(crate) fn step(&mut self, tools: &Tools, over: f32) {
        self.storms.clear();
        let left = (1.0 - over / CLEARS).max(0.0);
        self.storms.extend(tools.storms().map(|storm| Storm {
            cloud: storm.cloud * left,
            rain: storm.rain * left,
            bolt: storm.bolt.filter(|_| over <= 0.0),
            tornado: storm.tornado.map(|(at, there)| (at, there * left)),
            ..storm
        }));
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
