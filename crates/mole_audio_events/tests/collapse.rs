//! Digs a real house down in the simulation and checks what the player would hear.

use mole_audio::{Command, Director, Sound};
use mole_audio_events::{SoundLink, ear};
use mole_sim::{Claws, Intent, STEP, Sim, Vector};

const DIG_AT: f64 = 2.0;

struct Heard {
    sounds: Vec<(f64, Sound)>,
    /// Gain of the rumble at the end.
    rumble: f32,
    fell_at: Option<f64>,
}

impl Heard {
    fn count(&self, wanted: &[Sound], from: f64, to: f64) -> usize {
        self.sounds
            .iter()
            .filter(|(t, s)| (from..to).contains(t) && wanted.contains(s))
            .count()
    }
}

/// Lets the house stand, digs its footings away from one side, and listens from the lawn.
fn listen(house: usize, seconds: f64, dig: bool) -> Heard {
    let campaign = mole_levels::campaign().unwrap();
    let mut sim = Sim::new(&campaign.houses[house], &campaign.rules);
    let mut link = SoundLink::new(&sim);
    let mut director = Director::new(1);
    let mut feet: Vec<Vector> = sim.footings().collect();
    feet.sort_by(|a, b| b.x.total_cmp(&a.x));
    let (east, west) = (feet[0].x, feet[feet.len() - 1].x);
    let claws = Claws {
        speed: 60.0,
        hardness: 9,
        radius: 1.0,
    };
    let mut commands = Vec::new();
    let mut heard = Heard {
        sounds: Vec::new(),
        rumble: 0.0,
        fell_at: None,
    };
    for step in 0..(seconds / f64::from(STEP)) as u32 {
        let now = f64::from(step) * f64::from(STEP);
        let reach = west - 0.1 + ((now - DIG_AT) as f32 * 0.6).min((east - west) * 0.8);
        while dig && now > DIG_AT && feet.last().is_some_and(|f| f.x <= reach) {
            let at = feet.pop().unwrap() - Vector::Y * 0.7;
            for _ in 0..3 {
                sim.dig_at(at, &claws);
            }
        }
        sim.step(&Intent::default());
        link.step(&sim, &mut director);
        let scene = link.scene(&sim, 0.0);
        if scene.collapsing && heard.fell_at.is_none() {
            heard.fell_at = Some(now);
        }
        let listener = ear(Vector::new(west - 4.0, 0.5, 0.0), 0.0);
        commands.clear();
        director.update(now, STEP, &listener, &scene, &mut commands);
        for command in &commands {
            match *command {
                Command::Play { sound, start, .. } => heard.sounds.push((start, sound)),
                Command::Loop {
                    sound: Sound::Rumble,
                    voice,
                    ..
                } => heard.rumble = voice.gain,
                Command::LoopStop { .. } => heard.rumble = 0.0,
                _ => {}
            }
        }
    }
    heard
}

const CREAKS: [Sound; 4] = [
    Sound::CreakSoft,
    Sound::CreakLoud,
    Sound::CreakUrgent,
    Sound::Groan,
];
const LANDINGS: [Sound; 7] = [
    Sound::WoodHit,
    Sound::Brick,
    Sound::Stone,
    Sound::Concrete,
    Sound::Glass,
    Sound::Metal,
    Sound::RoofTile,
];

#[test]
fn the_shed_creaks_then_falls_then_goes_quiet() {
    let heard = listen(0, 30.0, true);
    let fell = heard.fell_at.expect("the shed has to fall");
    let end = 30.0;
    let creaks = heard.count(&CREAKS, 0.0, fell);
    assert!(creaks >= 2, "only {creaks} creaks before the fall");
    let first = heard.sounds.iter().find(|(_, s)| CREAKS.contains(s));
    assert!(
        first.is_some_and(|(t, _)| fell - t > 1.0),
        "the warning has to come at least a second before the fall"
    );
    let big = heard.count(&[Sound::CollapseBig], fell - 0.5, fell + 1.0);
    assert!(big >= 1, "no big crash");
    let collapses = heard.count(&[Sound::CollapseBig, Sound::CollapseSmall], 0.0, end);
    assert!(collapses < 10, "{collapses} crashes for one shed");
    let landings = heard.count(&LANDINGS, fell, fell + 8.0);
    assert!((20..240).contains(&landings), "{landings} landings");
    // A last wall may still tip over late, but rubble that lies still must not rattle on.
    let quiet = (1..=8)
        .map(|back| end - f64::from(back))
        .filter(|&t| heard.count(&LANDINGS, t, t + 1.0) == 0)
        .count();
    assert!(quiet >= 5, "only {quiet} of the last 8 seconds are quiet");
    assert!(heard.rumble < 0.1, "still rumbling at {}", heard.rumble);
}

#[test]
fn a_house_at_rest_is_silent() {
    let heard = listen(0, 5.0, false);
    assert!(heard.sounds.is_empty(), "{:?}", heard.sounds);
    assert_eq!(heard.rumble, 0.0);
}
