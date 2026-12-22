//! The voices of the people who live in the house.

use mole_audio::{Cry, Director, Event as Heard};
use mole_residents::{Event, Happening, Look};

/// Reports what the residents did in their last step. Call it after each `Residents::step`.
pub fn residents(events: &[Event], director: &mut Director) {
    for event in events {
        if let Some(sound) = sound(event) {
            director.event(sound);
        }
    }
}

fn sound(event: &Event) -> Option<Heard> {
    let cry = match event.what {
        Happening::WokeUp => Cry::Huh,
        Happening::Fled => Cry::Scream,
        Happening::Gasped => Cry::Gasp,
        Happening::SawMole => Cry::Eek,
        Happening::ReachedSafety => Cry::Phew,
        Happening::Dodged => Cry::Hup,
        Happening::OpenedDoor => return Some(Heard::DoorBurst { at: event.at }),
        // The last one to get out has just said "phew".
        Happening::AllOut => return None,
    };
    Some(Heard::Resident {
        cry,
        voice: voice(event.look, event.resident),
        // Never 0, because the director drops a sound that starts together with its twin.
        after: 0.02 + 0.13 * (event.resident % 5) as f32,
        at: event.at,
    })
}

/// Everybody has a pitch of their own, so that five people do not sound like one.
fn voice(look: Look, resident: usize) -> f32 {
    let own = [0.0, 0.09, -0.07, 0.04, -0.03][resident % 5];
    match look {
        Look::Tall => 0.95 + own,
        Look::Small => 1.32 + own,
    }
}
