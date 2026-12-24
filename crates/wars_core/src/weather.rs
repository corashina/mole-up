//! The weather of a fight. It is chosen by chance at the start and then only grows a little stronger
//! or weaker, so that nobody has to get used to something new in the middle of a fight. Only a storm
//! that somebody orders turns it bad for a while.
//!
//! It is for the eyes and ears alone: no natural weather helps or hinders anybody.

/// What a day is like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weather {
    Sunny,
    Cloudy,
    Windy,
    Rain,
    Fog,
    Snow,
    /// Rain, and lightning far away.
    Thunder,
}

impl Weather {
    pub const ALL: [Self; 7] = [
        Self::Sunny,
        Self::Cloudy,
        Self::Windy,
        Self::Rain,
        Self::Fog,
        Self::Snow,
        Self::Thunder,
    ];

    /// The name in the state of the game and in test addresses.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Sunny => "sunny",
            Self::Cloudy => "cloudy",
            Self::Windy => "windy",
            Self::Rain => "rain",
            Self::Fog => "fog",
            Self::Snow => "snow",
            Self::Thunder => "thunder",
        }
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.id() == id)
    }

    /// Out of a hundred days, so many are like this.
    fn share(self) -> u32 {
        match self {
            Self::Sunny => 28,
            Self::Cloudy | Self::Rain => 16,
            Self::Windy => 12,
            Self::Fog | Self::Snow => 9,
            Self::Thunder => 10,
        }
    }

    /// The air at its strongest.
    fn air(self) -> Air {
        let air = |clouds, rain, snow, fog, wind| Air {
            clouds,
            rain,
            snow,
            fog,
            wind,
            ..Air::default()
        };
        match self {
            Self::Sunny => air(0.15, 0.0, 0.0, 0.0, 0.25),
            Self::Cloudy => air(0.75, 0.0, 0.0, 0.1, 0.35),
            Self::Windy => air(0.45, 0.0, 0.0, 0.0, 1.0),
            Self::Rain => air(0.85, 0.7, 0.0, 0.25, 0.4),
            Self::Fog => air(0.6, 0.0, 0.0, 1.0, 0.1),
            Self::Snow => air(0.7, 0.0, 0.8, 0.25, 0.3),
            Self::Thunder => air(1.0, 1.0, 0.0, 0.3, 0.7),
        }
    }
}

/// The air over the plot in one moment. Every number goes from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    /// How much of the sky is covered, and how much daylight that takes.
    pub clouds: f32,
    pub rain: f32,
    pub snow: f32,
    pub fog: f32,
    pub wind: f32,
    /// How wet the ground and the roofs are. They dry slowly.
    pub wet: f32,
    /// How much snow lies on them.
    pub white: f32,
    /// Light of a flash of lightning, which fades within half a second.
    pub flash: f32,
}

impl Air {
    /// A storm that somebody ordered, over the whole plot. The worst of it is over one house and
    /// comes from the tool.
    const STORM: Self = Self {
        clouds: 1.0,
        rain: 0.25,
        snow: 0.0,
        fog: 0.1,
        wind: 1.0,
        wet: 0.0,
        white: 0.0,
        flash: 0.0,
    };

    /// Goes a share of the way to other air. What lies on the ground and flashes stays.
    fn toward(self, other: Self, share: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Self {
            clouds: mix(self.clouds, other.clouds),
            rain: mix(self.rain, other.rain),
            snow: mix(self.snow, other.snow),
            fog: mix(self.fog, other.fog),
            wind: mix(self.wind, other.wind),
            ..self
        }
    }
}

/// The weather never gets weaker than this share of its strongest.
const WEAKEST: f32 = 0.55;
/// Seconds from one small change to the next: at least so many, and up to so many more.
const CHANGES: [f32; 2] = [35.0, 40.0];
/// Share of the strength by which it changes in one second. A change takes about 20 seconds.
const PACE: f32 = 0.02;
/// Share of the way to wet or white ground in one second, and back again.
const COVERS: f32 = 0.03;
const DRIES: f32 = 0.008;
/// Seconds between two flashes far away: at least so many, and up to so many more.
const FLASHES: [f32; 2] = [14.0, 16.0];
/// How bright they are. A bolt from an ordered storm has 1.
const FAR_AWAY: f32 = 0.45;
/// A flash loses this share of its light in one second.
const FADES: f32 = 5.0;
/// Seconds between the light and the thunder far away: at least so many, and up to so many more.
const THUNDER: [f32; 2] = [1.2, 2.0];

/// How the weather of one fight goes on.
#[derive(Clone, Copy, Debug)]
pub struct Climate {
    weather: Weather,
    air: Air,
    /// Share of [`Weather::air`], and where that goes now.
    strength: f32,
    goal: f32,
    /// Seconds until the next small change and the next flash.
    change: f32,
    next_flash: f32,
    /// Seconds until the thunder of the last flash far away.
    thunder: Option<f32>,
    dice: u32,
}

impl Climate {
    /// Chooses the weather by chance. The same `seed` always gives the same.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        // Fights that follow each other have seeds that are close together.
        let mut dice = scramble((seed ^ (seed >> 32)) as u32 ^ 0x5eed_c10d);
        let mut left = (roll(&mut dice) * 100.0) as u32;
        let weather = Weather::ALL.into_iter().find(|one| {
            let found = left < one.share();
            left = left.saturating_sub(one.share());
            found
        });
        Self::with(weather.unwrap_or(Weather::Sunny), dice)
    }

    /// The same for a day that is chosen already.
    #[must_use]
    pub fn of(weather: Weather, seed: u64) -> Self {
        Self::with(weather, scramble(seed as u32))
    }

    fn with(weather: Weather, mut dice: u32) -> Self {
        let strength = between(&mut dice, [WEAKEST, 1.0 - WEAKEST]);
        let mut climate = Self {
            weather,
            air: Air::default(),
            strength,
            goal: strength,
            change: between(&mut dice, CHANGES),
            next_flash: between(&mut dice, FLASHES),
            thunder: None,
            dice,
        };
        climate.air = climate.own();
        // It has rained or snowed for a while.
        climate.air.wet = (climate.air.rain * 1.5).min(1.0);
        climate.air.white = (climate.air.snow * 1.2).min(1.0);
        climate
    }

    /// The air without any storm that somebody ordered.
    fn own(&self) -> Air {
        self.air
            .toward(self.weather.air(), 1.0)
            .weaker(self.strength)
    }

    /// Lets time pass. `storm` tells how much of an ordered storm is there, from 0 to 1, and `bolt`
    /// whether its lightning strikes now. Returns whether one hears thunder far away.
    pub fn step(&mut self, seconds: f32, storm: f32, bolt: bool) -> bool {
        self.change -= seconds;
        if self.change <= 0.0 {
            self.change = between(&mut self.dice, CHANGES);
            self.goal = between(&mut self.dice, [WEAKEST, 1.0 - WEAKEST]);
        }
        let most = PACE * seconds;
        self.strength += (self.goal - self.strength).clamp(-most, most);
        let mut air = self.own().toward(Air::STORM.or(self.own()), storm);

        let cover = |on: f32, falls: f32| {
            let share = if falls > on { COVERS } else { DRIES };
            on + (falls - on) * (share * seconds).min(1.0)
        };
        air.wet = cover(self.air.wet, (air.rain * 1.5).min(1.0));
        air.white = cover(self.air.white, (air.snow * 1.2).min(1.0));
        air.flash = (self.air.flash * (1.0 - FADES * seconds).max(0.0)).max(f32::from(bolt));
        if air.flash < 0.01 {
            air.flash = 0.0;
        }

        if self.weather == Weather::Thunder {
            self.next_flash -= seconds;
            // A storm that somebody ordered makes flashes enough.
            if self.next_flash <= 0.0 {
                self.next_flash = between(&mut self.dice, FLASHES);
                if storm <= 0.0 {
                    air.flash = air.flash.max(FAR_AWAY);
                    self.thunder = Some(between(&mut self.dice, THUNDER));
                }
            }
        }
        self.air = air;
        if let Some(left) = &mut self.thunder {
            *left -= seconds;
            if *left <= 0.0 {
                self.thunder = None;
                return true;
            }
        }
        false
    }

    #[must_use]
    pub fn weather(&self) -> Weather {
        self.weather
    }

    #[must_use]
    pub fn air(&self) -> Air {
        self.air
    }
}

impl Air {
    fn weaker(self, share: f32) -> Self {
        Self::default().toward(self, share).on(self)
    }

    /// The same air over the ground and in the light of another.
    fn on(self, other: Self) -> Self {
        Self {
            wet: other.wet,
            white: other.white,
            flash: other.flash,
            ..self
        }
    }

    /// The stronger of both in everything, for a storm on a day that is bad already. Fog is blown
    /// away, and snow turns to rain.
    fn or(self, other: Self) -> Self {
        Self {
            clouds: self.clouds.max(other.clouds),
            rain: self.rain.max(other.rain),
            wind: self.wind.max(other.wind),
            ..self
        }
    }
}

fn scramble(n: u32) -> u32 {
    let mut h = n.wrapping_add(0x9e37_79b9);
    h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}

/// A new number from 0 to 1.
fn roll(dice: &mut u32) -> f32 {
    *dice = scramble(*dice);
    (*dice >> 8) as f32 / 16_777_216.0
}

/// At least the first number, and up to the second one more.
fn between(dice: &mut u32, [least, more]: [f32; 2]) -> f32 {
    least + more * roll(dice)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn numbers(air: Air) -> [f32; 8] {
        [
            air.clouds, air.rain, air.snow, air.fog, air.wind, air.wet, air.white, air.flash,
        ]
    }

    #[test]
    fn fights_in_a_row_have_every_weather() {
        assert_eq!(Weather::ALL.iter().map(|w| w.share()).sum::<u32>(), 100);
        let days: Vec<Weather> = (0..400).map(|n| Climate::new(n).weather()).collect();
        for weather in Weather::ALL {
            let count = days.iter().filter(|day| **day == weather).count() as u32;
            let expected = weather.share() * 4;
            let fine = expected / 2..=expected * 2;
            assert!(fine.contains(&count), "{weather:?}: {count} of {expected}");
            assert_eq!(Weather::from_id(weather.id()), Some(weather));
        }
    }

    #[test]
    fn the_weather_of_a_fight_changes_only_a_little_and_slowly() {
        for weather in Weather::ALL {
            let mut climate = Climate::of(weather, 7);
            let first = climate.air();
            let mut moved = false;
            for _ in 0..(600.0 / STEP) as u32 {
                let before = climate.air();
                climate.step(STEP, 0.0, false);
                let now = climate.air();
                assert!(numbers(now).iter().all(|n| (0.0..=1.0).contains(n)));
                for (kind, (a, b)) in numbers(before).into_iter().zip(numbers(now)).enumerate() {
                    // Flashes are quick.
                    assert!(kind == 7 || (a - b).abs() < 0.001, "{weather:?} jumps");
                }
                moved |= (now.clouds - first.clouds).abs() > 0.02;
                assert!((now.rain - first.rain).abs() < 0.5, "{weather:?}");
                assert_eq!(now.rain > 0.0, first.rain > 0.0);
            }
            assert!(moved, "{weather:?} never changes");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_weather() {
        let run = || {
            let mut climate = Climate::new(5);
            for step in 0..9000 {
                climate.step(STEP, 0.0, step == 80);
            }
            climate.air()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn an_ordered_storm_darkens_a_sunny_day_and_goes_again() {
        let mut climate = Climate::of(Weather::Sunny, 1);
        climate.step(STEP, 1.0, true);
        let storm = climate.air();
        assert!(storm.clouds > 0.9 && storm.wind > 0.9 && storm.flash == 1.0);
        for _ in 0..60 {
            climate.step(STEP, 0.0, false);
        }
        let after = climate.air();
        assert!(after.clouds < 0.2 && after.rain == 0.0 && after.flash == 0.0);
    }

    #[test]
    fn thunder_follows_each_flash_far_away() {
        let mut climate = Climate::of(Weather::Thunder, 3);
        let (mut flashes, mut thunders, mut dark) = (0, 0, true);
        for _ in 0..(120.0 / STEP) as u32 {
            thunders += u32::from(climate.step(STEP, 0.0, false));
            let bright = climate.air().flash > 0.3;
            flashes += u32::from(bright && dark);
            dark = !bright;
            assert!(flashes - thunders <= 1, "light comes first");
        }
        assert!((3..=9).contains(&flashes), "{flashes}");
    }
}
