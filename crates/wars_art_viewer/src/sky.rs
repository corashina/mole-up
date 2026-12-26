//! Storms to look at. They follow the times of the real ones in `wars_tools`, but nobody has to call
//! them.

use glam::Vec3;
use wars_core::{Owner, StormKind};
use wars_render::Storm;
use wars_sim::STEP;

/// Seconds after the call until the cloud is whole, until its work begins and until that ends.
const fn times(kind: StormKind) -> [f32; 3] {
    match kind {
        StormKind::Tornado => [7.0, 13.0, 22.0],
        StormKind::Thunder => [6.0, 9.0, 20.5],
        StormKind::Hail => [6.0, 9.0, 21.0],
        StormKind::Cyclone => [8.0, 14.0, 28.0],
    }
}

/// The cloud goes away for so many seconds.
const CLEARS: f32 = 5.0;
/// From one bolt to the next.
const BOLT_EVERY: f32 = 2.0;
/// Where the bolts strike, from the middle of the house: a roof, most of the time.
const STRIKES: [Vec3; 3] = [
    Vec3::new(1.4, 6.2, 1.0),
    Vec3::new(-2.0, 6.4, 0.6),
    Vec3::new(0.3, 6.6, 0.2),
];
/// Metres from the fence to the middle of a storm.
const DEEP: f32 = 11.5;

/// The kind of that name, or a tornado.
pub fn find(name: &str) -> StormKind {
    match name {
        "thunder" => StormKind::Thunder,
        "hail" => StormKind::Hail,
        "cyclone" => StormKind::Cyclone,
        _ => StormKind::Tornado,
    }
}

/// What moves on a page without anybody who plays.
#[derive(Default)]
pub struct Sky {
    /// The storm over each neighbour's house, and the seconds since its call.
    all: [Option<(StormKind, f32)>; 2],
}

impl Sky {
    /// Starts a storm over a house as it is after some seconds, or ends it.
    pub fn storm(&mut self, over: Owner, storm: Option<(StormKind, f32)>) {
        self.all[over.index()] = storm;
    }

    pub fn step(&mut self) {
        for storm in &mut self.all {
            let later = storm.map(|(kind, age)| (kind, age + STEP));
            *storm = later.filter(|(kind, age)| *age < times(*kind)[2] + CLEARS);
        }
    }

    pub fn storms(&self) -> Vec<Storm> {
        let both = Owner::BOTH.into_iter().zip(self.all);
        both.filter_map(|(owner, storm)| storm.map(|(kind, age)| at_age(kind, owner.sign(), age)))
            .collect()
    }

    /// The feet of all tornadoes that have come down.
    pub fn tornadoes(&self) -> impl Iterator<Item = [f32; 3]> {
        let down = |s: Storm| {
            s.wind
                .filter(|w| s.kind == StormKind::Tornado && w.1 >= 1.0)
        };
        self.storms().into_iter().filter_map(down).map(|w| w.0)
    }

    /// The lawn below all clouds from which it hails with full strength.
    pub fn hails(&self) -> impl Iterator<Item = [f32; 3]> {
        let hails = |s: &Storm| s.kind == StormKind::Hail && s.falls >= 1.0;
        self.storms().into_iter().filter(hails).map(|s| s.at)
    }
}

fn at_age(kind: StormKind, side: f32, age: f32) -> Storm {
    let [gathers, begins, ends] = times(kind);
    let grows = |from: f32, seconds: f32| ((age - from) / seconds).clamp(0.0, 1.0);
    let middle = Vec3::Z * DEEP * side;
    let share = grows(begins, ends - begins);
    let wind = grows(begins - 2.0, 2.0) * (1.0 - grows(ends, 1.2));
    let falls = match kind {
        StormKind::Thunder => grows(gathers, 1.5),
        StormKind::Hail => grows(begins - 0.5, 1.0),
        StormKind::Tornado | StormKind::Cyclone => 0.0,
    };
    let swings = |times: f32| ((share * 2.0 - 1.0) * std::f32::consts::PI * times).sin();
    let foot = match kind {
        StormKind::Tornado => {
            middle + Vec3::X * 6.6 * (2.0 * share - 1.0) + Vec3::Z * 1.1 * swings(1.5)
        }
        _ => middle,
    };
    let bolt = (kind == StormKind::Thunder && age >= begins && age < ends).then(|| {
        let n = ((age - begins) / BOLT_EVERY) as usize;
        let to = middle + STRIKES[n % STRIKES.len()];
        (to.to_array(), (age - begins) % BOLT_EVERY)
    });
    Storm {
        kind,
        at: middle.to_array(),
        cloud: grows(0.0, gathers).min(1.0 - grows(ends, CLEARS)),
        falls: falls.min(1.0 - grows(ends, 1.5)),
        bolt: bolt.filter(|(_, since)| *since < 0.3),
        wind: (matches!(kind, StormKind::Tornado | StormKind::Cyclone) && wind > 0.0)
            .then(|| (foot.to_array(), wind)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_storm_goes_through_all_its_stages() {
        for kind in StormKind::ALL {
            let mut sky = Sky::default();
            sky.storm(Owner::Neighbour, Some((kind, 0.0)));
            let (mut bolts, mut turns, mut falls) = (0, 0, 0);
            for _ in 0..(40.0 / STEP) as u32 {
                for storm in sky.storms() {
                    bolts += u32::from(storm.bolt.is_some());
                    turns += u32::from(storm.wind.is_some_and(|t| t.1 == 1.0));
                    falls += u32::from(storm.falls == 1.0);
                    assert!(storm.at[2] < 0.0);
                }
                sky.step();
            }
            assert!(sky.storms().is_empty());
            let windy = matches!(kind, StormKind::Tornado | StormKind::Cyclone);
            assert_eq!(turns > 500, windy, "{kind:?}");
            assert_eq!(falls > 500, !windy, "{kind:?}");
            assert_eq!(bolts > 30, kind == StormKind::Thunder);
        }
    }
}
