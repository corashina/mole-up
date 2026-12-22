//! Breaks pipes and cables, sets off a charge and lets sand slide, and checks what is heard.

use mole_audio::{Command, Director, Sound};
use mole_audio_events::{SoundLink, ear};
use mole_sim::{Claws, Intent, STEP, Sim, UtilityKind, Vector};

/// What starts within some seconds for a listener at `near`, and which lasting sounds are left.
fn listen(sim: &mut Sim, near: Vector, seconds: usize) -> (Vec<Sound>, Vec<Sound>) {
    let mut link = SoundLink::new(sim);
    let mut director = Director::new(1);
    let (mut played, mut lasting) = (Vec::new(), Vec::new());
    for step in 0..60 * seconds {
        sim.step(&Intent::default());
        link.step(sim, &mut director);
        let mut commands = Vec::new();
        let now = step as f64 * f64::from(STEP);
        let scene = link.scene(sim, 0.0);
        director.update(now, STEP, &ear(near, 0.0), &scene, &mut commands);
        for command in commands {
            match command {
                Command::Play { sound, .. } => played.push(sound),
                Command::Loop { id, sound, .. } => {
                    played.push(sound);
                    lasting.retain(|(other, _)| *other != id);
                    lasting.push((id, sound));
                }
                Command::LoopStop { id } => lasting.retain(|(other, _)| *other != id),
                _ => {}
            }
        }
    }
    (
        played,
        lasting.into_iter().map(|(_, sound)| sound).collect(),
    )
}

/// The beach house has a pipe, a cable and sand.
fn beach() -> Sim {
    let campaign = mole_levels::campaign().expect("levels load");
    Sim::new(&campaign.houses[4], &campaign.rules)
}

#[test]
fn a_broken_pipe_or_cable_is_heard_until_it_is_dealt_with() {
    for (kind, burst, lasting) in [
        (UtilityKind::WaterPipe, Sound::PipeBurst, Sound::Water),
        (UtilityKind::PowerCable, Sound::PowerDown, Sound::CableArc),
    ] {
        let mut sim = beach();
        let (_, at) = sim
            .nearest_utility(kind, Vector::ZERO)
            .expect("the beach house has both");
        sim.explode(at, 0.5, 0.0);
        let (played, left) = listen(&mut sim, at, 5);
        for sound in [Sound::Explosion, burst, lasting] {
            assert!(played.contains(&sound), "{sound:?} is missing");
        }
        assert!(left.contains(&lasting), "{lasting:?} goes on");
    }
}

#[test]
fn the_water_falls_silent_when_the_flood_ends() {
    let mut sim = beach();
    let (_, at) = sim
        .nearest_utility(UtilityKind::WaterPipe, Vector::ZERO)
        .expect("the beach house has a pipe");
    sim.explode(at, 0.5, 0.0);
    let (_, left) = listen(&mut sim, at, 30);
    assert!(!left.contains(&Sound::Water));
}

#[test]
fn sliding_sand_is_heard() {
    let mut sim = beach();
    let claws = Claws {
        speed: 60.0,
        hardness: 1,
        radius: 1.0,
    };
    let at = sim.mole().position - Vector::Y * 1.0;
    (0..3).for_each(|_| sim.dig_at(at + Vector::X * 3.0, &claws));
    assert!(listen(&mut sim, at, 16).0.contains(&Sound::DirtFall));
}
