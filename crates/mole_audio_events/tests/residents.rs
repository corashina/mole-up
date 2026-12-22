//! Shakes a house with people in it and checks that they are heard.

use mole_audio::{Command, Director, Ear, Scene, Sound};
use mole_audio_events::residents;
use mole_residents::{Look, Residents, STEP, Surroundings};

/// What is played, as start time, sound and speed, while the house creaks for `seconds`.
fn listen(house: usize, seconds: f64) -> Vec<(f64, Sound, f32)> {
    let campaign = mole_levels::campaign().unwrap();
    let mut people = Residents::new(&campaign.houses[house], &campaign.rules, 1);
    let mut director = Director::new(1);
    let mut commands = Vec::new();
    let mut heard = Vec::new();
    for step in 0..(seconds / f64::from(STEP)) as u32 {
        let now = f64::from(step) * f64::from(STEP);
        people.step(&Surroundings {
            strain: if now > 1.0 { 0.9 } else { 0.0 },
            ..Surroundings::default()
        });
        residents(people.events(), &mut director);
        let (ear, scene) = (Ear::default(), Scene::default());
        director.update(now, STEP, &ear, &scene, &mut commands);
        for command in commands.drain(..) {
            if let Command::Play {
                sound,
                start,
                voice,
                ..
            } = command
            {
                heard.push((start, sound, voice.rate));
            }
        }
    }
    heard
}

#[test]
fn people_scream_run_and_sigh_with_relief() {
    let heard = listen(2, 15.0);
    let first = |wanted| heard.iter().find(|h| h.1 == wanted).map(|h| h.0);
    let scream = first(Sound::ResidentScream).expect("a scream");
    let door = first(Sound::DoorBurst).expect("a door");
    let phew = first(Sound::ResidentPhew).expect("a sigh");
    assert!(1.0 < scream && scream < door && door < phew, "{heard:?}");
}

#[test]
fn small_people_have_higher_voices() {
    let campaign = mole_levels::campaign().unwrap();
    let people = Residents::new(&campaign.houses[9], &campaign.rules, 1);
    let looks: Vec<Look> = people.people(1.0).map(|p| p.look).collect();
    assert!(looks.contains(&Look::Tall) && looks.contains(&Look::Small));
    let rates: Vec<f32> = listen(9, 15.0)
        .into_iter()
        .filter(|h| h.1 == Sound::ResidentScream)
        .map(|h| h.2)
        .collect();
    assert_eq!(rates.len(), 5, "everybody screams: {rates:?}");
    assert!(rates.iter().any(|r| *r < 1.12), "{rates:?}");
    assert!(rates.iter().any(|r| *r > 1.18), "{rates:?}");
}

#[test]
fn a_quiet_house_is_silent() {
    assert!(listen(9, 0.9).is_empty());
}
