//! Decides which shadows to draw again. The soil, the garden and a standing house go into one map
//! that is kept. Each frame copies it and adds only what moves.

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

    /// Whether to draw the kept map, and whether to draw the map of this frame.
    pub fn due(&mut self, people: bool, dt: f32) -> (bool, bool) {
        self.wait -= dt;
        let still = self.wrong || (self.changed && self.wait <= 0.0);
        if still {
            (self.wrong, self.changed, self.wait) = (false, false, STEP);
        }
        if still && std::mem::replace(&mut self.begun, true) {
            // Both maps in one frame would be the most expensive frame of all, and nobody sees
            // that a shadow comes one frame late.
            self.moved = true;
            return (true, false);
        }
        // Without people, their last shadow must still go.
        let moving = still || self.moved || people || self.people;
        (self.moved, self.people) = (false, people);
        (still, moving)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_quiet_garden_costs_nothing() {
        let mut s = Shadows::default();
        assert_eq!(s.due(false, DT), (true, true));
        s.house(false, DT);
        assert_eq!(s.due(false, DT), (false, false));
        assert_eq!(s.due(true, DT), (false, true));
        assert_eq!(s.due(false, DT), (false, true), "the last shadow goes");
        assert_eq!(s.due(false, DT), (false, false));
    }

    #[test]
    fn digging_draws_the_soil_ten_times_a_second() {
        let mut s = Shadows::default();
        let drawn = (0..60).filter(|_| {
            s.changed = true;
            s.due(false, DT).0
        });
        assert!((8..=11).contains(&drawn.count()));
    }

    #[test]
    fn a_falling_house_leaves_the_kept_map_and_comes_back() {
        let mut s = Shadows::default();
        s.due(false, DT);
        s.house(true, DT);
        assert!(!s.house_is_still);
        assert_eq!(s.due(false, DT), (true, false), "one map in each frame");
        s.house(true, DT);
        assert_eq!(s.due(false, DT), (false, true));
        let mut kept = 0;
        for _ in 0..60 {
            s.house(false, DT);
            kept += u32::from(s.due(false, DT).0);
        }
        assert!(s.house_is_still);
        assert_eq!(kept, 1);
    }
}
