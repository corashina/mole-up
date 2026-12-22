//! Checks the sounds of the guards, from their events to what the browser is told to play.

use mole_audio::{Command, Director, Ear, Scene, Sound};
use mole_audio_events::SoundLink;
use mole_guards::{
    Action, Activity, GuardEvent, GuardKind, GuardView, Happening, Mood, TrapId, Vec3,
};
use mole_sim::Sim;

struct Rig {
    link: SoundLink,
    director: Director,
    now: f64,
}

impl Rig {
    fn new() -> Self {
        let campaign = mole_levels::campaign().unwrap();
        let sim = Sim::new(&campaign.houses[0], &campaign.rules);
        Self {
            link: SoundLink::new(&sim),
            director: Director::new(1),
            now: 0.0,
        }
    }

    /// One second later, this happens to a dog at `x`. Returns what is played.
    fn dog(&mut self, x: f32, what: Option<Happening>) -> Vec<Command> {
        let at = Vec3::new(x, 0.0, 0.0);
        let (guard, kind) = (1, GuardKind::Dog);
        let event = what.map(|what| GuardEvent {
            guard,
            kind,
            at,
            what,
        });
        let view = GuardView {
            id: guard,
            kind,
            at,
            facing: Vec3::new(1.0, 0.0, 0.0),
            mood: Mood::Alert,
            acting: None,
            dazed: false,
        };
        self.link
            .guards(event.as_slice(), [view], &mut self.director);
        let mut commands = Vec::new();
        self.now += 1.0;
        let (ear, scene) = (Ear::default(), Scene::default());
        self.director
            .update(self.now, 0.1, &ear, &scene, &mut commands);
        commands.retain(|c| {
            matches!(
                c,
                Command::Play { .. } | Command::Loop { .. } | Command::LoopStop { .. }
            )
        });
        commands
    }

    fn plays(&mut self, what: Happening) -> Option<Sound> {
        self.dog(2.0, Some(what)).iter().find_map(|c| match c {
            Command::Play { sound, .. } => Some(*sound),
            _ => None,
        })
    }
}

#[test]
fn a_sniffing_dog_is_heard_where_it_walks() {
    let mut rig = Rig::new();
    let pan = |commands: &[Command]| match commands {
        [Command::Loop { sound, voice, .. }] => {
            assert_eq!(*sound, Sound::Sniff);
            voice.pan
        }
        other => panic!("{other:?}"),
    };
    let start = Happening::ActivityStarted(Activity::Sniffing);
    assert!(pan(&rig.dog(-4.0, Some(start))) < -0.3);
    assert!(pan(&rig.dog(4.0, None)) > 0.3);
    let stop = Happening::ActivityStopped(Activity::Sniffing);
    let stopped = rig.dog(4.0, Some(stop));
    assert!(matches!(stopped[..], [Command::LoopStop { .. }]));
    assert!(rig.dog(-4.0, None).is_empty(), "it has to stay silent");
}

#[test]
fn every_moment_that_matters_has_its_sound() {
    let mut rig = Rig::new();
    let target = Vec3::ZERO;
    let windup = |action| Happening::WindingUp {
        action,
        target,
        seconds: 0.8,
    };
    let acted = |action| Happening::Acted { action, target };
    let trap = TrapId(1);
    for (what, sound) in [
        (Happening::Footstep { strength: 1.0 }, Some(Sound::StepDog)),
        (Happening::Joined, Some(Sound::DogWuf)),
        (Happening::MoodChanged(Mood::Calm), None),
        (Happening::MoodChanged(Mood::Hunting), Some(Sound::DogBark)),
        (Happening::CalledOut, Some(Sound::DogBark)),
        (windup(Action::Pounce), Some(Sound::WindupDog)),
        (windup(Action::Scan), None),
        (acted(Action::Pounce), Some(Sound::Swing)),
        (acted(Action::DigDown), None),
        (Happening::Burrowed { depth: 0.5 }, Some(Sound::DirtFall)),
        (Happening::TrapPlaced { trap }, Some(Sound::TrapPlaced)),
        (Happening::TrapSprung { trap }, Some(Sound::TrapSnap)),
        (Happening::Dazed { seconds: 1.0 }, Some(Sound::Dazed)),
        (Happening::MoleHit { hits_left: 2 }, Some(Sound::MoleHurt)),
    ] {
        assert_eq!(rig.plays(what), sound, "{what:?}");
    }
}
