//! Rain and wind over the whole plot, and thunder far away. They come from no place.
//!
//! The weather is background. It is softer than every warning, and whenever the music makes room
//! for something, the weather does too.

use super::{Bus, Command, Director, LoopId, Sound, Voice, db, unit};

/// The loops, how loud each gets, and how much of it comes through a roof. Their numbers are next
/// to [`super::RUMBLE`].
const LOOPS: [(LoopId, Sound, f32, f32); 2] = [
    (LoopId(u32::MAX - 1), Sound::Rain, 0.25, 0.6),
    (LoopId(u32::MAX - 2), Sound::Wind, 1.0, 0.5),
];
/// Seconds in which the weather follows, and in which it gets dull under a roof.
const FOLLOWS: f32 = 0.8;
const ENTERS: f32 = 0.25;

/// What the director remembers of it. The first of each pair is rain, the second one is wind.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Weather {
    wanted: [f32; 2],
    level: [f32; 2],
    sent: [Option<Voice>; 2],
    indoors: bool,
    /// How far under a roof the player is, 0 to 1, and how much the weather holds back for
    /// something that matters more.
    roof: f32,
    hush: f32,
}

impl Weather {
    /// The gain that makes room for warnings.
    pub fn room(&self) -> f32 {
        1.0 - self.hush
    }
}

impl Director {
    pub(super) fn weather(&mut self, rain: f32, wind: f32, indoors: bool) {
        self.weather.wanted = [unit(rain), unit(wind)];
        self.weather.indoors = indoors;
    }

    pub(super) fn thunder(&mut self) {
        let voice = Voice {
            gain: self.rng.range(0.6, 1.0),
            pan: self.rng.range(-0.6, 0.6),
            rate: self.rng.range(0.85, 1.05),
        };
        self.play(Sound::ThunderFar, Bus::Effects, voice, 0.0);
    }

    pub(super) fn steer_weather(&mut self, dt: f32, menu: bool) {
        let share = |seconds: f32| 1.0 - (-dt / seconds).exp();
        let weather = &mut self.weather;
        weather.roof += (f32::from(u8::from(weather.indoors)) - weather.roof) * share(ENTERS);
        // Quick to make room and slow to come back, as the music.
        let hush = 1.0 - db(self.duck_sent);
        let seconds = if hush > weather.hush { 0.04 } else { 0.6 };
        weather.hush += (hush - weather.hush) * share(seconds);

        // Two slow waves that hardly ever meet in the same way.
        let gust = ((self.now * 0.9).sin() * (self.now * 0.37 + 1.0).sin()) as f32;
        for (i, (id, sound, loudest, through)) in LOOPS.into_iter().enumerate() {
            let wanted = if menu { 0.0 } else { weather.wanted[i] };
            weather.level[i] += (wanted - weather.level[i]) * share(FOLLOWS);
            if weather.level[i] < 0.01 && wanted < 0.01 {
                weather.level[i] = 0.0;
                if weather.sent[i].take().is_some() {
                    self.out.push(Command::LoopStop { id });
                }
                continue;
            }
            // Slower is duller, because rain and wind are noise.
            let (gain, rate) = match sound {
                Sound::Wind => (
                    0.7 + 0.3 * gust,
                    (1.0 + 0.15 * gust) * (1.0 - 0.15 * weather.roof),
                ),
                _ => (1.0, 1.0 - 0.35 * weather.roof),
            };
            let voice = Voice {
                gain: gain
                    * loudest
                    * weather.level[i]
                    * (1.0 - (1.0 - through) * weather.roof)
                    * weather.room(),
                pan: 0.0,
                rate,
            };
            // Only changes that can be heard are worth a call into the browser.
            let changed = weather.sent[i].is_none_or(|old| {
                (voice.gain - old.gain).abs() > 0.04 * old.gain.max(0.02)
                    || (voice.rate - old.rate).abs() > 0.01
            });
            if changed {
                weather.sent[i] = Some(voice);
                self.out.push(Command::Loop { id, sound, voice });
            }
        }
    }

    pub(super) fn stop_weather(&mut self) {
        for ((id, ..), sent) in LOOPS.into_iter().zip(self.weather.sent) {
            if sent.is_some() {
                self.out.push(Command::LoopStop { id });
            }
        }
        self.weather = Weather::default();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Game, plays};
    use super::super::{Event, Fight};
    use super::*;
    use crate::dsp::db;

    const POUR: Event = Event::Weather {
        rain: 1.0,
        wind: 1.0,
        indoors: false,
    };

    /// The last voice of a loop in these commands.
    fn voice(commands: &[Command], wanted: Sound) -> Option<Voice> {
        let heard = |c: &Command| match c {
            Command::Loop { sound, voice, .. } if *sound == wanted => Some(*voice),
            _ => None,
        };
        commands.iter().rev().find_map(heard)
    }

    /// As loud as it is at the ear, in decibels.
    fn loudness(sound: Sound, gain: f32) -> f32 {
        sound.spec().loudness + 20.0 * gain.log10()
    }

    #[test]
    fn weather_comes_and_goes_without_a_jump() {
        let mut game = Game::new();
        assert!(
            !game
                .run(1.0)
                .iter()
                .any(|c| matches!(c, Command::Loop { .. }))
        );
        let mut last = [0.0_f32; 2];
        for event in [
            POUR,
            Event::Weather {
                rain: 0.0,
                wind: 0.0,
                indoors: false,
            },
        ] {
            game.director.event(event);
            let commands = game.run(6.0);
            for command in &commands {
                let Command::Loop { sound, voice, .. } = *command else {
                    continue;
                };
                let i = usize::from(sound == Sound::Wind);
                let most = LOOPS[i].2;
                assert!((voice.gain - last[i]).abs() < 0.1 * most, "{sound:?} jumps");
                last[i] = voice.gain;
            }
            let stops = |c: &&Command| matches!(c, Command::LoopStop { .. });
            let ended = commands.iter().filter(stops).count();
            assert_eq!(ended, if event == POUR { 0 } else { 2 });
        }
    }

    #[test]
    fn the_worst_weather_is_softer_than_the_mildest_creak() {
        let mut game = Game::new();
        game.director.event(POUR);
        let commands = game.run(20.0);
        let rain = voice(&commands, Sound::Rain).expect("rain").gain;
        let wind = commands.iter().filter_map(|c| match c {
            Command::Loop {
                sound: Sound::Wind,
                voice,
                ..
            } => Some(voice.gain),
            _ => None,
        });
        let wind = loudness(Sound::Wind, wind.fold(0.0, f32::max));
        let both = db(loudness(Sound::Rain, rain)).hypot(db(wind));
        let both = 20.0 * both.log10();
        // A creak ten metres away.
        let creak = game
            .director
            .place(Sound::CreakSoft, [10.0, 1.6, 0.0], 0.75);
        let creak = loudness(Sound::CreakSoft, creak.gain);
        assert!(creak > both + 3.0, "creak {creak}, weather {both}");
        assert!(both > -40.0, "nobody hears weather of {both} dB");
    }

    #[test]
    fn weather_makes_room_for_a_warning_and_comes_back() {
        let mut game = Game::new();
        game.director.event(POUR);
        let before = voice(&game.run(8.0), Sound::Rain).expect("rain").gain;
        game.director.event(Event::Fight(Fight::Announces {
            sound: Sound::StormRumbles,
            at: [0.0, 15.0, 8.0],
            seconds: 3.0,
        }));
        let during = voice(&game.run(0.5), Sound::Rain).expect("rain").gain;
        let after = voice(&game.run(5.0), Sound::Rain).expect("rain").gain;
        assert!(during < 0.6 * before, "{before} to {during}");
        assert!((after - before).abs() < 0.1 * before, "{after}");
    }

    #[test]
    fn rain_is_softer_and_duller_under_a_roof_and_silent_in_the_menu() {
        let mut game = Game::new();
        game.director.event(POUR);
        let outside = voice(&game.run(6.0), Sound::Rain).expect("rain");
        game.director.event(Event::Weather {
            rain: 1.0,
            wind: 1.0,
            indoors: true,
        });
        let inside = voice(&game.run(2.0), Sound::Rain).expect("rain");
        assert!(inside.gain < 0.7 * outside.gain && inside.rate < 0.75);
        game.scene.menu = true;
        game.run(6.0);
        assert!(voice(&game.run(1.0), Sound::Rain).is_none());
        assert_eq!(game.director.weather.sent, [None; 2]);
        // It rains on after the pause.
        game.scene.menu = false;
        assert!(voice(&game.run(1.0), Sound::Rain).is_some());
    }

    #[test]
    fn it_stops_when_the_player_leaves() {
        let mut game = Game::new();
        game.director.event(POUR);
        game.run(1.0);
        game.director.stop_everything();
        let commands = game.run(1.0);
        let stops = |c: &&Command| matches!(c, Command::LoopStop { .. });
        assert_eq!(commands.iter().filter(stops).count(), 2);
        assert!(voice(&commands, Sound::Rain).is_none());
    }

    #[test]
    fn thunder_far_away_is_soft_and_never_the_same_twice() {
        let mut game = Game::new();
        let mut last = None;
        for _ in 0..12 {
            game.director.event(Event::Thunder);
            let commands = game.run(5.0);
            let heard = plays(&commands);
            assert_eq!(heard.len(), 1);
            let (sound, voice, _) = heard[0];
            assert_eq!(sound, Sound::ThunderFar);
            assert!(loudness(sound, voice.gain) < -30.0);
            assert_ne!(last, Some(voice));
            last = Some(voice);
        }
    }

    #[test]
    fn bad_numbers_do_no_harm() {
        let mut game = Game::new();
        for bad in [f32::NAN, f32::INFINITY, -3.0, 1e30] {
            game.director.event(Event::Weather {
                rain: bad,
                wind: bad,
                indoors: false,
            });
            for command in game.run(0.5) {
                if let Command::Loop { voice, .. } = command {
                    assert!((0.0..=1.0).contains(&voice.gain), "{voice:?}");
                    assert!(voice.rate.is_finite());
                }
            }
        }
    }
}
