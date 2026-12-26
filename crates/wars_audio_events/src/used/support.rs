//! Tools that help their own side: the barbecue, the remote-controlled car and the party speaker.

use wars_audio::{Fight, Sound};
use wars_core::{Owner, Who};
use wars_sim::Vector;
use wars_tools::{Cooking, Item, Moment, Moving, Tools, Use};

use super::{Cx, Hum, Running, Used, makes};

/// Top speed of the car, in metres per second, and the speed from which it is heard.
const FASTEST: f32 = 5.0;
const STANDS: f32 = 0.15;
/// Seconds between two beats of the party speaker, as in its rules.
const BEAT: f32 = 0.6;

/// Notes of the party, in semitones: of the drum and the trumpets from D, and of the tune from C.
/// The chords are F, D minor, B flat, C and F again.
const ROOTS: [f32; 13] = [
    3.0, 3.0, 3.0, 3.0, 0.0, 0.0, 0.0, 0.0, -4.0, -4.0, -2.0, -2.0, 3.0,
];
/// The first two beats are only there to listen, and the last chord has the last note in it.
const TUNE: [f32; 10] = [-3.0, 0.0, 2.0, 5.0, 2.0, -3.0, -2.0, 2.0, 0.0, 4.0];

pub fn moment(used: &mut Used, owner: Owner, item: Item, moment: Moment, at: Vector, cx: &mut Cx) {
    let mut pitch = 1.0;
    let sound = match (item, moment) {
        (Item::Barbecue, Moment::Fires) => Sound::GrillStands,
        (Item::Barbecue, Moment::Warns) => Sound::SausageOn,
        (Item::Barbecue, Moment::Works) => {
            // Nobody should run to their own grill because of the one next door.
            if owner == Owner::Neighbour {
                pitch = 0.75;
            }
            Sound::SausageGolden
        }
        (Item::Barbecue, Moment::Ends) => Sound::SausageEaten,
        (Item::Barbecue, Moment::Spoils) => Sound::SausageBurns,
        (Item::Barbecue, Moment::Stopped) => Sound::GrillFalls,

        (Item::RemoteCar, Moment::Fires) => Sound::CarStarts,
        (Item::RemoteCar, Moment::Warns) => {
            // Up when it goes on, and down when it stops.
            if !cx.tools.drives(owner) {
                pitch = 0.75;
            }
            Sound::CarBeeps
        }
        (Item::RemoteCar, Moment::Works) => Sound::CarTakes,
        (Item::RemoteCar, Moment::Ends) => Sound::CarHome,
        (Item::RemoteCar, Moment::Stopped) => Sound::CarCrashes,

        (Item::PartySpeaker, moment) => return sings(used, owner, moment, at, cx),
        _ => return,
    };
    cx.tell(makes(sound, at, pitch));
}

/// Each beat has its own chord and note. So whoever claps on all of them plays the whole tune, and
/// a missed one leaves a hole.
fn sings(used: &mut Used, owner: Owner, moment: Moment, at: Vector, cx: &mut Cx) {
    let song = &mut used.songs[owner.index()];
    if moment == Moment::Fires {
        *song = 0.0;
    }
    // A click belongs to the closest beat, which may still come.
    let beat = (*song / BEAT).round() as usize;
    let mut sing = |sound, semitones: f32, after| {
        cx.tell(Fight::Sings {
            sound,
            at: at.into(),
            pitch: (semitones / 12.0).exp2(),
            after,
        });
    };
    let root = beat.checked_sub(1).and_then(|n| ROOTS.get(n)).copied();
    let root = root.unwrap_or_default();
    match moment {
        Moment::Fires => sing(Sound::PartyStarts, 0.0, 0.0),
        Moment::Warns => {
            sing(Sound::PartyBeat, root, 0.0);
            sing(Sound::PartyHat, 0.0, BEAT / 2.0);
        }
        Moment::Works => {
            // The last good click is answered by the last chord.
            if let Some(&note) = beat.checked_sub(3).and_then(|n| TUNE.get(n)) {
                sing(Sound::PartyStab, root, 0.0);
                sing(Sound::PartyNote, note, 0.0);
            }
        }
        Moment::Stopped => sing(Sound::PartyStops, 0.0, 0.0),
        Moment::Ends => sing(Sound::PartyEnds, 0.0, 0.0),
        Moment::Spoils | Moment::Called => {}
    }
}

pub fn hums(used: &mut Used, owner: Owner, cx: &Cx) {
    if let Some((at, cue)) = cx.tools.cooks(owner) {
        let (pitch, level) = if cue.perfect {
            (1.25, 1.0)
        } else {
            (0.85 + 0.25 * cue.close, 0.3 + 0.4 * cue.close)
        };
        runs(
            used,
            Hum::Grill,
            owner,
            Sound::SausageSizzles,
            at,
            (pitch, level),
        );
    }
    if cx.tools.out(owner, Item::RemoteCar).is_none() {
        return;
    }
    let mut movers = cx.tools.movers(owner.other()).into_iter();
    if let Some(car) = movers.find(|one| one.what == Moving::Car) {
        let speed = car.velocity.length();
        if speed > STANDS {
            let share = (speed / FASTEST).min(1.0);
            let voice = (0.6 + 0.8 * share, 0.5 + 0.5 * share);
            runs(used, Hum::Car, owner, Sound::CarRuns, car.at, voice);
        }
    }
}

fn runs(
    used: &mut Used,
    hum: Hum,
    owner: Owner,
    sound: Sound,
    at: Vector,
    (pitch, level): (f32, f32),
) {
    used.now.push(Running {
        id: hum.id(owner),
        sound,
        at,
        pitch,
        level,
    });
}

/// Whether what the player does now says by itself when to click. The sausage sizzles louder and
/// the bell rings. The drum plays on the beat, and a tick as early as a click may come would only
/// confuse it.
pub fn has_own_sign(tools: &Tools) -> bool {
    tools.offer(Owner::You) == Some(Use::Cook(Cooking::TakeOff))
        || tools.user(Owner::You, Item::PartySpeaker) == Some(Who::You)
}
