//! What the guards do, as sound.

use mole_audio::{Activity as Task, Director, Event as Heard, Guard, GuardMood, Vec3 as Spot};
use mole_guards::{
    Action, Activity, GuardEvent, GuardId, GuardKind, GuardView, Happening, Mood, Vec3,
};

use crate::SoundLink;

/// Who is doing something that sounds until it ends.
pub type Busy = Vec<(GuardId, Task)>;

impl SoundLink {
    /// Reports what the guards did. `now` is where they are, from `Squad::guards`, so that the
    /// sound of a hose or a sniffing dog moves with them.
    pub fn guards(
        &mut self,
        events: &[GuardEvent],
        now: impl IntoIterator<Item = GuardView>,
        director: &mut Director,
    ) {
        for event in events {
            match event.what {
                Happening::ActivityStarted(activity) => {
                    let busy = (event.guard, task(activity));
                    if !self.busy.contains(&busy) {
                        self.busy.push(busy);
                    }
                    director.event(on(busy, event.at));
                }
                Happening::ActivityStopped(activity) => {
                    let busy = (event.guard, task(activity));
                    self.busy.retain(|b| *b != busy);
                    director.event(Heard::ActivityOff {
                        guard_id: busy.0 as u32,
                        activity: busy.1,
                    });
                }
                _ => {
                    if let Some(sound) = moment(event) {
                        director.event(sound);
                    }
                }
            }
        }
        if self.busy.is_empty() {
            return;
        }
        for guard in now {
            for &busy in self.busy.iter().filter(|b| b.0 == guard.id) {
                director.event(on(busy, guard.at));
            }
        }
    }
}

fn on((guard, activity): (GuardId, Task), at: Vec3) -> Heard {
    Heard::ActivityOn {
        guard_id: guard as u32,
        activity,
        at: spot(at),
    }
}

/// Everything that sounds once. `None` is silence on purpose.
fn moment(event: &GuardEvent) -> Option<Heard> {
    let (guard, at) = (who(event.kind), spot(event.at));
    Some(match event.what {
        Happening::Footstep { strength } => Heard::Footstep {
            guard,
            at,
            strength,
        },
        // A newcomer makes itself known, so that the player can count the guards.
        Happening::Joined => Heard::GuardMood {
            guard,
            at,
            mood: GuardMood::Curious,
        },
        Happening::MoodChanged(mood) => Heard::GuardMood {
            guard,
            at,
            mood: match mood {
                Mood::Calm => GuardMood::Calm,
                Mood::Curious => GuardMood::Curious,
                Mood::Alert => GuardMood::Alert,
                Mood::Hunting => GuardMood::Hunting,
            },
        },
        Happening::CalledOut => Heard::CalledOut { guard, at },
        // This cue means "move now". Burying a trap or scanning does not hurt by itself, so
        // sounding it there would teach the player to ignore it.
        Happening::WindingUp {
            action: Action::SetTrap | Action::Scan,
            ..
        } => return None,
        Happening::WindingUp { seconds, .. } => Heard::WindingUp { guard, at, seconds },
        Happening::Acted {
            action: Action::Whack | Action::Pounce,
            target,
        } => Heard::Attack {
            guard,
            at: spot(target),
        },
        Happening::Burrowed { depth } => Heard::DirtFall { at, amount: depth },
        Happening::TrapPlaced { .. } => Heard::TrapPlaced { at },
        Happening::TrapSprung { .. } => Heard::TrapSprung { at },
        Happening::Dazed { .. } => Heard::Dazed { at },
        Happening::MoleHit { .. } => Heard::MoleHit,
        Happening::MoleCaught => Heard::MoleCaught,
        // The other actions start an activity or place a trap, and those have sounds.
        Happening::Acted { .. }
        | Happening::ActivityStarted(_)
        | Happening::ActivityStopped(_)
        | Happening::ScanFinished { .. }
        | Happening::TrapDestroyed { .. } => return None,
    })
}

fn who(kind: GuardKind) -> Guard {
    match kind {
        GuardKind::Homeowner => Guard::Homeowner,
        GuardKind::Dog => Guard::Dog,
        GuardKind::Gardener => Guard::Gardener,
        GuardKind::PestController => Guard::PestController,
    }
}

fn task(activity: Activity) -> Task {
    match activity {
        Activity::Sniffing => Task::Sniffing,
        Activity::Digging => Task::Digging,
        Activity::Hose => Task::Hose,
        Activity::Scanner => Task::Scanner,
        Activity::Smoke => Task::Smoke,
    }
}

fn spot(at: Vec3) -> Spot {
    [at.x, at.y, at.z]
}
