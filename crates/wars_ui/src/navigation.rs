//! Moving the focus around a menu with arrow keys or a gamepad.

use std::ops::Range;

/// A step a player takes through a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    /// Use the focused control.
    Activate,
    /// Leave the screen.
    Back,
}

/// Where a control is on screen: left, top, right, bottom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area(pub [f32; 4]);

/// The control to focus next, or `None` to stay put.
///
/// Up and down wrap around at the ends, so no control is ever out of reach.
pub fn next_focus(areas: &[Area], from: usize, nav: Nav) -> Option<usize> {
    let here = areas.get(from)?;
    nearest(areas, from, here, nav).or_else(|| {
        // Look again from just past the opposite edge.
        const FAR: f32 = 100_000.0;
        let Area([left, top, right, bottom]) = *here;
        let shift = match nav {
            Nav::Down => -FAR,
            Nav::Up => FAR,
            _ => return None,
        };
        let outside = Area([left, top + shift, right, bottom + shift]);
        nearest(areas, from, &outside, nav)
    })
}

/// A row of controls where one is chosen, such as the shelves of the shop. The arrow keys choose
/// while they move along it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The controls that belong to it.
    pub controls: Range<usize>,
    /// The chosen one of them.
    pub chosen: usize,
    /// Where the focus goes from the chosen one, if the player presses it once more.
    pub then: Option<usize>,
}

/// Where a step from one control to another really ends, and whether it chooses what is there.
///
/// Who comes to a choice from outside arrives at the chosen one, so that nothing changes on the way
/// past.
pub fn arrive(choices: &[Choice], from: usize, to: usize) -> (usize, bool) {
    match choices.iter().find(|one| one.controls.contains(&to)) {
        Some(choice) if choice.controls.contains(&from) => (to, to != choice.chosen),
        Some(choice) => (choice.chosen, false),
        None => (to, false),
    }
}

fn nearest(areas: &[Area], from: usize, here: &Area, nav: Nav) -> Option<usize> {
    let cost = |there: &Area| {
        // Turn the page so that every direction becomes "down".
        let turn = |Area([left, top, right, bottom]): Area| match nav {
            Nav::Down => Some([left, right, top, bottom]),
            Nav::Up => Some([left, right, -bottom, -top]),
            Nav::Right => Some([top, bottom, left, right]),
            Nav::Left => Some([top, bottom, -right, -left]),
            Nav::Activate | Nav::Back => None,
        };
        let ([a0, a1, a_near, a_far], [b0, b1, b_near, b_far]) = (turn(*here)?, turn(*there)?);
        if (b_near + b_far) <= (a_near + a_far) || b_near < (a_near + a_far) / 2.0 {
            return None;
        }
        let ahead = (b_near - a_far).max(0.0);
        // Sideways distance counts double: a control straight ahead feels right
        // even when a diagonal one is a little closer.
        let aside = (b0 - a1).max(a0 - b1).max(0.0);
        let off_centre = ((a0 + a1) - (b0 + b1)).abs() / 20.0;
        Some(ahead + aside * 2.0 + off_centre)
    };
    areas
        .iter()
        .enumerate()
        .filter(|&(index, _)| index != from)
        .filter_map(|(index, there)| Some((index, cost(there)?)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three columns, two rows and a wide button underneath.
    fn grid() -> Vec<Area> {
        let mut areas = Vec::new();
        for row in 0..2 {
            for column in 0..3 {
                let (x, y) = (column as f32 * 100.0, row as f32 * 100.0);
                areas.push(Area([x, y, x + 80.0, y + 40.0]));
            }
        }
        areas.push(Area([0.0, 200.0, 60.0, 240.0]));
        areas
    }

    #[test]
    fn right_goes_to_the_neighbour() {
        assert_eq!(next_focus(&grid(), 0, Nav::Right), Some(1));
    }

    #[test]
    fn down_stays_in_the_column() {
        assert_eq!(next_focus(&grid(), 2, Nav::Down), Some(5));
    }

    #[test]
    fn down_reaches_a_button_that_is_off_to_the_side() {
        assert_eq!(next_focus(&grid(), 5, Nav::Down), Some(6));
    }

    #[test]
    fn left_stops_at_the_edge() {
        assert_eq!(next_focus(&grid(), 0, Nav::Left), None);
    }

    #[test]
    fn down_wraps_from_the_last_row() {
        assert_eq!(next_focus(&grid(), 6, Nav::Down), Some(0));
    }

    #[test]
    fn up_wraps_from_the_first_row() {
        assert_eq!(next_focus(&grid(), 0, Nav::Up), Some(6));
    }

    #[test]
    fn a_choice_changes_only_from_inside() {
        let shelves = [Choice {
            controls: 1..6,
            chosen: 3,
            then: None,
        }];
        assert_eq!(arrive(&shelves, 0, 1), (3, false), "from the button above");
        assert_eq!(arrive(&shelves, 3, 4), (4, true));
        assert_eq!(arrive(&shelves, 4, 3), (3, false), "already chosen");
        assert_eq!(arrive(&shelves, 3, 7), (7, false), "away from it");
    }

    #[test]
    fn every_control_can_be_reached() {
        let areas = grid();
        let mut reached = vec![0];
        let mut next = 0;
        while let Some(&from) = reached.get(next) {
            next += 1;
            for nav in [Nav::Up, Nav::Down, Nav::Left, Nav::Right] {
                if let Some(to) = next_focus(&areas, from, nav)
                    && !reached.contains(&to)
                {
                    reached.push(to);
                }
            }
        }
        assert_eq!(reached.len(), areas.len());
    }
}
