//! What the help for new players looks like on the screen: one card at the top and lines for
//! sounds at the bottom. When to show which is decided in `mole_guide`.

use crate::controls::GameAction;

/// Lines for sounds that fit on the screen at once.
pub const MAX_CAPTIONS: usize = 2;
/// The arrow turns in steps of this many degrees, so that the page is not touched all the time.
const ARROW_STEP: f32 = 15.0;
/// A place this much higher or lower than it is far away needs a word besides the arrow.
const STEEP: f32 = 0.5;
/// This much higher or lower, and the player has to look nearly straight up or down.
const STRAIGHT: f32 = 1.3;
/// Height differences below this many metres are not worth a word.
const LEVEL_M: f32 = 0.35;
/// So close to straight above or below, the arrow would only spin.
const UPRIGHT_M: f32 = 0.4;

/// A piece of a hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    /// Plain text, without spaces around it.
    Say(&'static str),
    /// The key or button that the player uses for this.
    Key(GameAction),
}

/// Whether a place is higher or lower than the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Height {
    StraightDown,
    Below,
    Level,
    Above,
    StraightUp,
}

/// Where a place is, seen from the player and rounded to what a player can use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Way {
    /// 0 is ahead and right is positive, from -180 to 180.
    pub degrees: i16,
    /// Distance in whole metres.
    pub metres: u16,
    /// Whether to go up or down as well.
    pub height: Height,
}

impl Way {
    /// The way from one place to another, for a player who looks along `heading`. Zero looks along
    /// negative z, and turning right makes it larger.
    pub fn new(from: [f32; 3], to: [f32; 3], heading: f32) -> Self {
        let [x, y, z] = [0, 1, 2].map(|axis| to[axis] - from[axis]);
        let level = x.hypot(z);
        let height = if y.abs() < LEVEL_M || y.abs() < level * STEEP {
            Height::Level
        } else {
            match (y < 0.0, y.abs() > level * STRAIGHT) {
                (true, true) => Height::StraightDown,
                (true, false) => Height::Below,
                (false, false) => Height::Above,
                (false, true) => Height::StraightUp,
            }
        };
        Self {
            degrees: if level < UPRIGHT_M {
                0
            } else {
                turn(x, z, heading, ARROW_STEP)
            },
            metres: level.hypot(y).round() as u16,
            height,
        }
    }
}

/// How far to turn towards something at `x`, `z` from here, in whole steps of `step` degrees.
fn turn(x: f32, z: f32, heading: f32, step: f32) -> i16 {
    let turn = (x.atan2(-z) - heading).to_degrees();
    let steps = (turn / step).round() * step;
    let turn = (steps + 180.0).rem_euclid(360.0) - 180.0;
    turn as i16
}

/// The card at the top of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tip {
    /// What it is about, in two or three words.
    pub title: &'static str,
    /// One or two short sentences.
    pub words: &'static [Word],
    /// Where the player has to go, if the hint is about a place.
    pub way: Option<Way>,
    /// The player has read it by now. The title and the arrow are enough.
    pub brief: bool,
    /// The player has just done it, and the card is about to go.
    pub done: bool,
}

/// Where a sound comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Side {
    Ahead,
    Right,
    Behind,
    Left,
}

impl Side {
    /// The side on which a sound at `at` is, for a player who looks along `heading`.
    pub fn new(player: [f32; 3], at: [f32; 3], heading: f32) -> Self {
        match turn(at[0] - player[0], at[2] - player[2], heading, 90.0) {
            0 => Self::Ahead,
            90 => Self::Right,
            -90 => Self::Left,
            _ => Self::Behind,
        }
    }

    /// The same as an angle, where 0 is ahead and right is positive.
    pub fn degrees(self) -> i16 {
        match self {
            Self::Ahead => 0,
            Self::Right => 90,
            Self::Behind => 180,
            Self::Left => -90,
        }
    }
}

/// A warning sound in words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caption {
    /// What sounds.
    pub text: &'static str,
    /// Where it comes from. `None` when a player who hears it could not tell either.
    pub side: Option<Side>,
    /// It means "move now".
    pub urgent: bool,
}

/// Everything the guide shows in this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GuideView {
    /// The card at the top.
    pub tip: Option<Tip>,
    /// Sounds in words, the most urgent one first.
    pub captions: [Option<Caption>; MAX_CAPTIONS],
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    const PLAYER: [f32; 3] = [1.0, -1.0, 1.0];

    #[test]
    fn arrow_turns_with_the_player() {
        let east = [6.0, -1.0, 1.0];
        assert_eq!(Way::new(PLAYER, east, 0.0).degrees, 90);
        assert_eq!(Way::new(PLAYER, east, FRAC_PI_2).degrees, 0);
        assert_eq!(Way::new(PLAYER, east, FRAC_PI_2 * 2.0).degrees, -90);
    }

    #[test]
    fn small_turn_does_not_move_the_arrow() {
        let there = [6.0, -1.0, -4.0];
        let way = Way::new(PLAYER, there, 0.0);
        assert_eq!(way, Way::new(PLAYER, there, 0.05));
        assert_eq!((way.degrees, way.metres), (45, 7));
    }

    #[test]
    fn height_is_mentioned_only_when_it_matters() {
        let height = |to| Way::new(PLAYER, to, 0.0).height;
        assert_eq!(height([1.0, -3.0, 3.0]), Height::Below);
        assert_eq!(height([1.0, -3.0, 1.5]), Height::StraightDown);
        assert_eq!(height([1.0, 1.0, 3.0]), Height::Above);
        assert_eq!(height([1.0, 1.0, 1.0]), Height::StraightUp);
        assert_eq!(height([1.0, -3.0, 20.0]), Height::Level, "far away");
        assert_eq!(height([1.0, -1.3, 1.0]), Height::Level, "nearly there");
    }

    #[test]
    fn sound_is_on_one_of_four_sides() {
        let side = |to| Side::new(PLAYER, to, 0.0);
        assert_eq!(side([1.0, 0.0, -9.0]), Side::Ahead);
        assert_eq!(side([9.0, 0.0, 2.0]), Side::Right);
        assert_eq!(side([0.0, 0.0, 9.0]), Side::Behind);
        assert_eq!(side([-9.0, 0.0, 0.0]), Side::Left);
    }
}
