//! Lets the mole dig and crawl in the simulation and checks what is heard.

use mole_audio::{Command, Director, Sound};
use mole_audio_events::{SoundLink, ear};
use mole_sim::{Intent, STEP, Sim};

#[test]
fn digging_down_and_coming_back_up_is_heard() {
    let campaign = mole_levels::campaign().unwrap();
    let mut sim = Sim::new(&campaign.houses[0], &campaign.rules);
    let mut link = SoundLink::new(&sim);
    let mut director = Director::new(1);
    let mut commands = Vec::new();
    for step in 0..60 * 8 {
        // Three seconds down, then up and out.
        let down = step < 180;
        let intent = Intent {
            forward: 1.0,
            pitch: if down { -0.9 } else { 1.2 },
            dig: true,
            up: !down,
            ..Intent::default()
        };
        sim.step(&intent);
        link.step(&sim, &mut director);
        let now = f64::from(step) * f64::from(STEP);
        let listener = ear(sim.mole().eye(), intent.yaw);
        let scene = link.scene(&sim, 0.0);
        director.update(now, STEP, &listener, &scene, &mut commands);
    }
    let count = |wanted: Sound| {
        let is = |c: &&Command| matches!(c, Command::Play { sound, .. } if *sound == wanted);
        commands.iter().filter(is).count()
    };
    let digs = count(Sound::DigTopsoil) + count(Sound::DigClay) + count(Sound::DigSand);
    assert!((12..60).contains(&digs), "{digs} digging sounds");
    let crawls = count(Sound::Crawl);
    assert!((5..60).contains(&crawls), "{crawls} crawling sounds");
    assert_eq!(count(Sound::Surface), 1, "the mole surfaced once");
}
