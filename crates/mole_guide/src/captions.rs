//! Warning sounds in words, for players who can't hear them or play without sound.

use mole_guards::{Action, Activity, GuardEvent, GuardKind, Happening, Mood};
use mole_sim::{Event, STEP, Sim, UtilityKind, Vector};
use mole_ui::guide::{Caption, MAX_CAPTIONS, Side};

/// How long a line stays, in seconds.
const LINE_SECONDS: f32 = 2.2;
/// Voices carry this far, and footsteps this far, in metres.
const VOICES: f32 = 16.0;
const STEPS: f32 = 5.0;
/// A blow that lands further away than this is no danger.
const DANGER: f32 = 3.0;
/// The house creaks again and again. One line in this many seconds is enough.
const CREAK_PAUSE: f32 = 7.0;
/// Strain from which creaks are loud, and from which the house groans.
const CREAKS: f32 = 0.3;
const GROANS: f32 = 0.72;
/// Smaller falls get no line of their own.
const LOUD_FALL: f32 = 0.03;

#[derive(Clone, Copy, Debug)]
struct Line {
    text: &'static str,
    at: Vector,
    /// Nobody could hear where it comes from.
    everywhere: bool,
    urgency: u8,
    left: f32,
}

#[derive(Debug, Default)]
pub struct Captions {
    lines: Vec<Line>,
    /// Seconds until the house may creak in words again, and how loud it was.
    creak_wait: f32,
    groaned: bool,
}

impl Captions {
    pub fn step(&mut self, sim: &Sim, events: &[GuardEvent]) {
        for line in &mut self.lines {
            line.left -= STEP;
        }
        self.lines.retain(|line| line.left > 0.0);
        self.listen_to_house(sim);
        let ear = sim.mole().eye();
        for event in events {
            self.listen_to_guard(event, ear);
        }
    }

    fn listen_to_house(&mut self, sim: &Sim) {
        let fallen = sim.events().iter().find_map(|event| match *event {
            Event::Fell { at, share } if share >= LOUD_FALL => Some(at),
            _ => None,
        });
        if let Some(at) = fallen {
            self.say("Part of the house falls", at, 1);
        }
        for event in sim.events() {
            if let Event::UtilityBroke { at, kind, .. } = *event {
                let text = match kind {
                    UtilityKind::WaterPipe => "A pipe bursts",
                    UtilityKind::PowerCable => "A cable crackles",
                };
                self.say(text, at, 1);
            }
        }
        self.creak_wait -= STEP;
        let strain = sim.strain();
        let groans = strain.worst >= GROANS;
        let louder = groans && !self.groaned;
        // While it falls, everything creaks.
        if strain.worst < CREAKS || sim.moving_bodies() > 0 {
            self.groaned = false;
        } else if self.creak_wait <= 0.0 || louder {
            self.groaned = groans;
            self.creak_wait = CREAK_PAUSE;
            let text = if groans {
                "The house groans"
            } else {
                "The house creaks"
            };
            self.say(text, strain.at, 1);
        }
    }

    fn listen_to_guard(&mut self, event: &GuardEvent, ear: Vector) {
        let at = Vector::new(event.at.x, event.at.y, event.at.z);
        let away = (at - ear).length();
        if let Happening::Footstep { .. } = event.what {
            if away < STEPS {
                self.add("Footsteps above", at, 0, true);
            }
            return;
        }
        if let Happening::WindingUp { action, target, .. } = event.what {
            let target = Vector::new(target.x, target.y, target.z);
            let near = (target - ear).length() < DANGER;
            if let Some(text) = blow(action).filter(|_| near) {
                self.say(text, target, 2);
            }
            return;
        }
        if away < VOICES
            && let Some(text) = voice(event)
        {
            self.say(text, at, 1);
        }
    }

    fn say(&mut self, text: &'static str, at: Vector, urgency: u8) {
        self.add(text, at, urgency, false);
    }

    /// The same sound again keeps its line up instead of adding another.
    fn add(&mut self, text: &'static str, at: Vector, urgency: u8, everywhere: bool) {
        self.lines.retain(|line| line.text != text);
        self.lines.push(Line {
            text,
            at,
            everywhere,
            urgency,
            left: LINE_SECONDS,
        });
    }

    pub fn view(&self, mole: [f32; 3], yaw: f32) -> [Option<Caption>; MAX_CAPTIONS] {
        let mut shown = [None; MAX_CAPTIONS];
        let mut lines: Vec<&Line> = self.lines.iter().collect();
        // The sort keeps the order of equals, so that lines do not swap places. New ones go first
        // when there are too many.
        lines.reverse();
        lines.sort_by_key(|line| std::cmp::Reverse(line.urgency));
        for (slot, line) in shown.iter_mut().zip(lines) {
            *slot = Some(Caption {
                text: line.text,
                side: (!line.everywhere).then(|| Side::new(mole, line.at.to_array(), yaw)),
                urgent: line.urgency == 2,
            });
        }
        shown
    }
}

/// A warning that means "move now".
fn blow(action: Action) -> Option<&'static str> {
    match action {
        Action::Whack => Some("A broom goes up"),
        Action::Pounce => Some("The dog is about to jump"),
        Action::DigDown => Some("The dog starts to dig"),
        Action::Hose => Some("The hose gurgles"),
        Action::Smoke => Some("The smoke pump starts"),
        // These do not hurt by themselves.
        Action::SetTrap | Action::Scan => None,
    }
}

fn voice(event: &GuardEvent) -> Option<&'static str> {
    use GuardKind::{Dog, Gardener, Homeowner, PestController};
    Some(match (event.what, event.kind) {
        (Happening::MoodChanged(Mood::Curious), Homeowner) => "Homeowner: \u{201c}Hm?\u{201d}",
        (Happening::MoodChanged(Mood::Curious), Dog) => "The dog growls",
        (Happening::MoodChanged(Mood::Curious), Gardener) => "Gardener: \u{201c}Oh?\u{201d}",
        (Happening::MoodChanged(Mood::Curious), PestController) => {
            "Pest controller: \u{201c}Hm.\u{201d}"
        }
        (Happening::MoodChanged(Mood::Alert | Mood::Hunting) | Happening::CalledOut, kind) => {
            match kind {
                Homeowner => "Homeowner: \u{201c}Hey!\u{201d}",
                Dog => "The dog barks",
                Gardener => "Gardener: \u{201c}There!\u{201d}",
                PestController => "Pest controller: \u{201c}Target!\u{201d}",
            }
        }
        (Happening::ActivityStarted(Activity::Sniffing), _) => "The dog sniffs",
        (Happening::ActivityStarted(Activity::Hose), _) => "Water runs into the ground",
        (Happening::ActivityStarted(Activity::Scanner), _) => "The scanner beeps",
        (Happening::ActivityStarted(Activity::Smoke), _) => "Smoke hisses",
        (Happening::TrapPlaced { .. }, _) => "A trap clicks",
        (Happening::TrapSprung { .. }, _) => "A trap snaps shut",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use mole_guards::Vec3;

    use super::*;

    const EAR: Vector = Vector::new(0.0, -1.0, 0.0);

    fn hear(captions: &mut Captions, x: f32, what: Happening) {
        let event = GuardEvent {
            guard: 0,
            kind: GuardKind::Homeowner,
            at: Vec3::new(x, 0.0, 0.0),
            what,
        };
        captions.listen_to_guard(&event, EAR);
    }

    fn texts(captions: &Captions) -> Vec<&'static str> {
        let shown = captions.view(EAR.to_array(), 0.0);
        shown.iter().flatten().map(|caption| caption.text).collect()
    }

    fn broom(x: f32) -> Happening {
        Happening::WindingUp {
            action: Action::Whack,
            target: Vec3::new(x, 0.0, 0.0),
            seconds: 1.0,
        }
    }

    const STEP_SOUND: Happening = Happening::Footstep { strength: 0.7 };

    #[test]
    fn a_blow_goes_before_everything_else() {
        let mut captions = Captions::default();
        hear(&mut captions, 1.0, broom(1.0));
        hear(&mut captions, 1.0, Happening::CalledOut);
        hear(&mut captions, 1.0, STEP_SOUND);
        assert_eq!(texts(&captions), ["A broom goes up", "Homeowner: “Hey!”"]);
        let first = captions.view(EAR.to_array(), 0.0)[0].expect("there is a line");
        assert_eq!((first.side, first.urgent), (Some(Side::Right), true));
    }

    #[test]
    fn a_blow_far_away_is_no_warning() {
        let mut captions = Captions::default();
        hear(&mut captions, 8.0, broom(8.0));
        assert!(texts(&captions).is_empty());
    }

    #[test]
    fn walking_takes_one_line_and_does_not_give_the_direction_away() {
        let mut captions = Captions::default();
        for x in [1.0, 2.0, 3.0] {
            hear(&mut captions, x, STEP_SOUND);
        }
        hear(&mut captions, 9.0, STEP_SOUND);
        assert_eq!(texts(&captions), ["Footsteps above"]);
        assert_eq!(captions.view(EAR.to_array(), 0.0)[0].unwrap().side, None);
    }
}
