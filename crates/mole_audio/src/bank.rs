//! Everything that has to be generated before it can be heard, as one numbered list.
//!
//! [`render`] needs no browser and no other state, so it can run anywhere: in a background
//! worker, in several at once, or in a test. The numbers are the same everywhere, so one side can
//! make item 12 and the other side knows what it is.

use std::sync::LazyLock;

use crate::music::Instrument;
use crate::sounds::Sound;

/// One buffer to generate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    /// One version of a sound effect.
    Sound(Sound, u8),
    /// One instrument of the music.
    Instrument(Instrument),
}

/// One version of every sound comes first, starting with digging. Then the music can start, and
/// the other versions only add variety.
static ITEMS: LazyLock<Vec<Item>> = LazyLock::new(|| {
    let takes = |from: u8, to: u8| {
        (from..to).flat_map(|take| {
            let has_it = move |sound: &&Sound| take < sound.spec().takes;
            Sound::ALL
                .iter()
                .filter(has_it)
                .map(move |&sound| Item::Sound(sound, take))
        })
    };
    let most = Sound::ALL.iter().map(|s| s.spec().takes).max();
    takes(0, 1)
        .chain(Instrument::ALL.iter().map(|&i| Item::Instrument(i)))
        .chain(takes(1, most.unwrap_or(1)))
        .collect()
});

/// Number of items. They are numbered from 0, with the most needed ones first.
#[must_use]
pub fn count() -> usize {
    ITEMS.len()
}

/// What item number `n` is. `None` if there is no such item.
#[must_use]
pub fn item(n: usize) -> Option<Item> {
    ITEMS.get(n).copied()
}

/// Generates item number `n`: mono samples at [`crate::dsp::SAMPLE_RATE`]. Empty if there is no
/// such item.
#[must_use]
pub fn render(n: usize) -> Vec<f32> {
    match item(n) {
        Some(Item::Sound(sound, take)) => sound.render(take),
        Some(Item::Instrument(instrument)) => instrument.render(),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_buffer_is_in_the_list_once() {
        let all: HashSet<Item> = (0..count()).filter_map(item).collect();
        let takes: usize = Sound::ALL.iter().map(|s| usize::from(s.spec().takes)).sum();
        assert_eq!(all.len(), count());
        assert_eq!(count(), takes + Instrument::ALL.len());
    }

    #[test]
    fn the_needed_ones_come_first() {
        assert_eq!(item(0), Some(Item::Sound(Sound::DigTopsoil, 0)));
        let first: HashSet<Item> = (0..Sound::ALL.len()).filter_map(item).collect();
        assert!(
            Sound::ALL
                .iter()
                .all(|&s| first.contains(&Item::Sound(s, 0)))
        );
    }

    #[test]
    fn a_number_past_the_end_is_harmless() {
        assert_eq!(item(count()), None);
        assert!(render(usize::MAX).is_empty());
    }
}
