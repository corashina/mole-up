//! Draws parts of a buffer in as few calls as possible.

use std::ops::Range;

/// A call costs more than this many triangles that nobody sees.
const SPARE: u32 = 300;

/// What may happen to the triangles of a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// They belong into the picture.
    Draw,
    /// They are outside of it, so they do no harm.
    Harmless,
    /// They would show something wrong.
    Never,
}

/// The ranges that draw all wanted parts. Parts must not overlap, and a range never holds triangles
/// that belong to none of them.
pub fn runs(parts: impl IntoIterator<Item = (Range<u32>, Need)>) -> Vec<Range<u32>> {
    joined(parts, SPARE)
}

/// The same for triangles so small that `spare` of them cost less than a call.
pub fn joined(parts: impl IntoIterator<Item = (Range<u32>, Need)>, spare: u32) -> Vec<Range<u32>> {
    let mut parts: Vec<_> = parts
        .into_iter()
        .filter(|(part, need)| !part.is_empty() && *need != Need::Never)
        .collect();
    parts.sort_unstable_by_key(|(part, _)| part.start);
    let mut runs: Vec<Range<u32>> = Vec::new();
    // How far one could go on from the last run without harm.
    let mut reach = 0;
    for (part, need) in parts {
        let touches = part.start == reach;
        match runs.last_mut() {
            Some(run) if touches && need == Need::Draw && part.start - run.end <= spare => {
                run.end = part.end;
            }
            _ if need == Need::Draw => runs.push(part.clone()),
            _ if !touches => continue,
            _ => {}
        }
        reach = part.end;
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_gaps_are_drawn_only_where_they_do_no_harm() {
        let parts = [
            (0..10, Need::Draw),
            (10..20, Need::Harmless),
            (20..30, Need::Draw),
            (30..40, Need::Never),
            (40..50, Need::Draw),
            // Nobody knows what is between 50 and 60.
            (60..70, Need::Draw),
            (70..70 + SPARE + 1, Need::Harmless),
            (71 + SPARE..500, Need::Draw),
        ];
        assert_eq!(runs(parts), [0..30, 40..50, 60..70, 71 + SPARE..500]);
    }
}
