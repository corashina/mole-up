//! Weather and storms to look at. The storms follow the times of the real ones in `wars_tools`,
//! but nobody has to call them.

use glam::Vec3;
use wars_core::{Air, Climate, Owner, Weather};
use wars_render::Storm;
use wars_sim::STEP;

/// Seconds after the call: rain, each bolt, the tornado from and to, and the clear sky.
const RAINS: f32 = 7.0;
const BOLTS: [f32; 3] = [9.5, 12.0, 14.5];
const TORNADO: [f32; 2] = [17.0, 26.0];
const ENDS: f32 = 31.0;
/// Where the bolts strike, from the middle of the house: a roof, most of the time.
const STRIKES: [Vec3; 3] = [
    Vec3::new(1.4, 6.2, 1.0),
    Vec3::new(-2.0, 6.4, 0.6),
    Vec3::new(0.3, 6.6, 0.2),
];
/// Metres from the fence to the middle of a storm.
const DEEP: f32 = 11.5;

/// What moves on a page without anybody who plays.
#[derive(Default)]
pub struct Sky {
    /// None for the plain light of the house.
    climate: Option<Climate>,
    /// Seconds since each neighbour has had a storm over the house.
    ages: [Option<f32>; 2],
}

impl Sky {
    /// `id` as in [`Weather::id`]. Anything else gives the plain light.
    pub fn choose(&mut self, id: &str) {
        self.climate = Weather::from_id(id).map(|w| Climate::of(w, 1));
    }

    /// Starts a storm over a house as it is after some seconds, or ends it.
    pub fn storm(&mut self, over: Owner, age: Option<f32>) {
        self.ages[over.index()] = age;
        if let (Some(age), Some(mut climate)) = (age, self.climate) {
            // The light changes with the cloud, so let it come from the start.
            let mut before = Self::default();
            for step in 0..(age / STEP) as u32 {
                before.ages[over.index()] = Some(step as f32 * STEP);
                before.weather(&mut climate);
            }
            self.climate = Some(climate);
        }
    }

    pub fn step(&mut self) {
        if let Some(mut climate) = self.climate {
            self.weather(&mut climate);
            self.climate = Some(climate);
        }
        for age in &mut self.ages {
            *age = age.map(|a| a + STEP).filter(|a| *a < ENDS);
        }
    }

    fn weather(&self, climate: &mut Climate) {
        let strength = self.storms().iter().map(|s| s.cloud).fold(0.0, f32::max);
        let strikes = |age: &f32| BOLTS.iter().any(|b| (0.0..STEP).contains(&(age - b)));
        let bolt = self.ages.iter().flatten().any(strikes);
        climate.step(STEP, strength, bolt);
    }

    pub fn air(&self) -> Air {
        self.climate.map_or(Air::default(), |c| c.air())
    }

    pub fn storms(&self) -> Vec<Storm> {
        let both = Owner::BOTH.into_iter().zip(self.ages);
        both.filter_map(|(owner, age)| Some(storm(owner.sign(), age?)))
            .collect()
    }
}

fn storm(side: f32, age: f32) -> Storm {
    let grows = |from: f32, seconds: f32| ((age - from) / seconds).clamp(0.0, 1.0);
    let middle = Vec3::Z * DEEP * side;
    let last = (0..BOLTS.len()).rev().find(|&i| age >= BOLTS[i]);
    let bolt = last.map(|i| ((middle + STRIKES[i]).to_array(), age - BOLTS[i]));
    let [from, to] = TORNADO;
    let share = grows(from, to - from);
    let funnel = grows(from - 2.0, 2.0) * (1.0 - grows(to, 1.2));
    let foot = middle
        + Vec3::X * 6.6 * (2.0 * share - 1.0)
        + Vec3::Z * 1.1 * ((share * 2.0 - 1.0) * std::f32::consts::PI * 1.5).sin();
    Storm {
        at: middle.to_array(),
        cloud: grows(0.0, RAINS).min(1.0 - grows(to, ENDS - to)),
        rain: grows(RAINS, 1.5).min(1.0 - grows(to, 2.5)),
        bolt: bolt.filter(|(_, since)| *since < 0.3),
        tornado: (funnel > 0.0).then(|| (foot.to_array(), funnel)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_storm_goes_through_all_its_stages() {
        let mut sky = Sky::default();
        sky.choose("sunny");
        sky.storm(Owner::Neighbour, Some(0.0));
        let (mut bolts, mut turns, mut flashes) = (0, 0, 0);
        for _ in 0..(ENDS / STEP) as u32 + 2 {
            for storm in sky.storms() {
                bolts += u32::from(storm.bolt.is_some());
                turns += u32::from(storm.tornado.is_some_and(|t| t.1 == 1.0));
                assert!(storm.at[2] < 0.0);
            }
            flashes += u32::from(sky.air().flash == 1.0);
            sky.step();
        }
        assert!(sky.storms().is_empty());
        assert!(bolts > 30 && turns > 500 && flashes == 3, "{flashes}");
    }

    #[test]
    fn a_later_stage_has_its_dark_sky_at_once() {
        let mut sky = Sky::default();
        sky.choose("sunny");
        let before = sky.air().clouds;
        sky.storm(Owner::You, Some(20.0));
        assert!(before < 0.2 && sky.air().clouds > 0.95);
        assert!(sky.storms()[0].tornado.is_some());
    }
}
