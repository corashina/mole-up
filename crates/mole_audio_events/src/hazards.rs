//! Broken pipes and cables, explosions and sliding sand, as sound.

use mole_audio::{Director, Event as Heard, LoopSound};
use mole_sim::{Event, UtilityKind};

/// Lasting sounds are told apart by number. These lie far above what the equipment uses.
const FIRST_LOOP: u32 = 1000;
/// This many cubic metres of sand in one event are as loud as it gets.
const LOUD_SLIDE: f32 = 1.0;

/// Reports an event if it is about a hazard.
pub fn hear(event: &Event, director: &mut Director) {
    match *event {
        Event::CavedIn { at, volume, .. } => director.event(Heard::DirtFall {
            at: at.into(),
            amount: volume / LOUD_SLIDE,
        }),
        Event::Exploded { at, .. } => director.event(Heard::Explosion { at: at.into() }),
        Event::UtilityBroke { at, utility, kind } => {
            let at = at.into();
            let (burst, sound) = match kind {
                UtilityKind::WaterPipe => (Heard::PipeBurst { at }, LoopSound::Water),
                UtilityKind::PowerCable => (Heard::CableCut { at }, LoopSound::CableArc),
            };
            director.event(burst);
            director.event(Heard::LoopOn {
                id: FIRST_LOOP + utility as u32,
                sound,
                at,
            });
        }
        Event::UtilityEnded { utility, .. } => director.event(Heard::LoopOff {
            id: FIRST_LOOP + utility as u32,
        }),
        _ => {}
    }
}
