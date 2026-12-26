//! What goes off, and what that sounds like.

use wars_audio::Sound;
use wars_core::BurstKind;

/// Each kind has a sound of its own. The crash of whatever carried it is heard at the same moment,
/// so these say what was inside.
pub fn sound(kind: BurstKind) -> Sound {
    match kind {
        BurstKind::Pop => Sound::GnomePops,
        BurstKind::LittleGnome => Sound::LittleGnome,
        BurstKind::Strike => Sound::PinsFall,
        BurstKind::Gong => Sound::Gong,
        BurstKind::Pollen => Sound::Pollen,
        BurstKind::Thud => Sound::GroundShakes,
        BurstKind::Chord => Sound::LastChord,
        BurstKind::Splash => Sound::Sploosh,
        BurstKind::Stink => Sound::Stink,
        // The simulation reports the hit of a rocket too, and the bang is only heard once.
        BurstKind::Stars => Sound::RocketBangs,
        BurstKind::Backfire => Sound::Backfire,
        BurstKind::Foam => Sound::Foam,
        BurstKind::Lightning => Sound::MagnetZaps,
        BurstKind::Dust => Sound::DustBag,
        BurstKind::Paint => Sound::PaintBursts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_kinds_sound_the_same_or_repeat_what_lands() {
        let mut heard = vec![
            Sound::Boulder,
            Sound::Piano,
            Sound::Bathtub,
            Sound::Splat,
            Sound::PanHits,
            Sound::GnomeSmashes,
        ];
        for kind in BurstKind::ALL {
            let sound = sound(kind);
            assert!(!heard.contains(&sound), "{kind:?}: {sound:?}");
            heard.push(sound);
        }
    }

    /// Eight little gnomes and a strike may never use up the voices that creaks need.
    #[test]
    fn a_warning_is_worth_more_than_any_of_them() {
        for kind in BurstKind::ALL {
            let sound = sound(kind);
            // The bang of a rocket is older than that rule, and only six come at a time.
            assert!(sound.spec().priority < 2 || sound == Sound::RocketBangs);
        }
        assert_eq!(Sound::CreakUrgent.spec().priority, 2);
    }
}
