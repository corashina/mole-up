//! Decides which shadows to draw again. The soil, the garden and a standing house go into one map
//! that is kept. Each frame copies it and adds only what moves.

use std::ops::Range;

/// The kept map is drawn in this many parts, one in each frame: two for the soil, and one for the
/// garden and the house.
pub const PARTS: u8 = 3;
/// Seconds between two drawings of the soil while someone digs.
const STEP: f32 = 0.1;
/// Seconds without a move before a house counts as standing again.
const REST: f32 = 0.5;

pub struct Shadows {
    /// Something that stands still is different now.
    pub changed: bool,
    /// The house is in the kept map.
    pub house_is_still: bool,
    /// The kept map is wrong now, not just old.
    wrong: bool,
    /// The kept map shows something that the map of this frame does not have yet.
    moved: bool,
    /// Both maps have been drawn once.
    begun: bool,
    /// Since the house last moved.
    rest: f32,
    /// The next part of the kept map, or [`PARTS`] if it is finished.
    next: u8,
    /// Until the kept map may be drawn again.
    wait: f32,
    people: bool,
}

impl Default for Shadows {
    fn default() -> Self {
        Self {
            changed: true,
            house_is_still: true,
            wrong: false,
            moved: false,
            begun: false,
            rest: 0.0,
            next: PARTS,
            wait: 0.0,
            people: false,
        }
    }
}

impl Shadows {
    /// Call once a frame with whether a piece of the house moved.
    pub fn house(&mut self, moved: bool, dt: f32) {
        self.moved |= moved;
        self.rest = if moved { 0.0 } else { self.rest + dt };
        let still = !moved && (self.house_is_still || self.rest > REST);
        self.wrong |= still != self.house_is_still;
        self.house_is_still = still;
    }

    /// The parts of the kept map to draw, and whether to draw the map of this frame.
    pub fn due(&mut self, people: bool, dt: f32) -> (Range<u8>, bool) {
        self.wait -= dt;
        if self.wrong || (self.changed && self.wait <= 0.0 && self.next == PARTS) {
            (self.wrong, self.changed, self.next) = (false, false, 0);
        }
        if !std::mem::replace(&mut self.begun, true) {
            self.next = PARTS;
            return (0..PARTS, true);
        }
        if self.next < PARTS {
            // The whole map in one frame would make it the most expensive frame of all. Nobody
            // sees that a shadow comes three frames late.
            self.next += 1;
            (self.moved, self.wait) = (true, STEP);
            return (self.next - 1..self.next, false);
        }
        // Without people, their last shadow must still go.
        let moving = self.moved || people || self.people;
        (self.moved, self.people) = (false, people);
        (0..0, moving)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Whether a frame draws a part of the kept map, and the map of this frame.
    fn due(s: &mut Shadows, people: bool) -> (bool, bool) {
        let (parts, moving) = s.due(people, DT);
        (!parts.is_empty(), moving)
    }

    #[test]
    fn a_quiet_garden_costs_nothing() {
        let mut s = Shadows::default();
        assert_eq!(s.due(false, DT), (0..PARTS, true));
        s.house(false, DT);
        assert_eq!(due(&mut s, false), (false, false));
        assert_eq!(due(&mut s, true), (false, true));
        assert_eq!(due(&mut s, false), (false, true), "the last shadow goes");
        assert_eq!(due(&mut s, false), (false, false));
    }

    #[test]
    fn digging_draws_the_soil_in_parts_and_leaves_time_for_people() {
        let mut s = Shadows::default();
        s.due(true, DT);
        let mut parts = Vec::new();
        let mut moving = 0;
        for _ in 0..90 {
            s.changed = true;
            let (part, people) = s.due(true, DT);
            assert!(part.is_empty() || !people, "one map in each frame");
            parts.extend(part);
            moving += u32::from(people);
        }
        assert_eq!(parts[..6], [0, 1, 2, 0, 1, 2]);
        assert!((24..=36).contains(&parts.len()), "{}", parts.len());
        assert!(moving > 50, "{moving}");
    }

    #[test]
    fn a_falling_house_leaves_the_kept_map_and_comes_back() {
        let mut s = Shadows::default();
        s.due(false, DT);
        s.house(true, DT);
        assert!(!s.house_is_still);
        for part in 0..PARTS {
            assert_eq!(s.due(false, DT), (part..part + 1, false));
            s.house(true, DT);
        }
        assert_eq!(s.due(false, DT), (0..0, true));
        let mut kept = Vec::new();
        for _ in 0..60 {
            s.house(false, DT);
            kept.extend(s.due(false, DT).0);
        }
        assert!(s.house_is_still);
        assert_eq!(kept, [0, 1, 2]);
    }
}
