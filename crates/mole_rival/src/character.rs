//! The numbers that make one neighbour feel different from another. Tune the fight here.
//!
//! Strength, reload times and prices are not here, because the tools have them for both sides.

/// One neighbour's habits. Times in seconds, distances in metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Character {
    pub walk: f32,
    pub run: f32,
    /// Pause between two activities when things go well, and when the neighbour is losing. Half as
    /// long after a rock.
    pub rest: (f32, f32),
    /// How far the first shot at a spot can miss.
    pub spread: f32,
    /// Share of the miss that is left with each further shot at the same spot.
    pub learning: f32,

    /// How much they like each attack, up to 1. They never use one that they like 0.
    pub likes_rocks: f32,
    pub likes_catapult: f32,
    pub likes_phone: f32,
    /// Chance that a new target is the player's catapult and not the house.
    pub spite: f32,
    /// Time between two rocks at the player instead of the house.
    pub player_pause: f32,
    /// Time between two calls, however many coins they have.
    pub call_pause: f32,
    /// Time between two repaired holes. `None` for a neighbour who never repairs.
    pub repair_pause: Option<f32>,

    /// Chance to notice something that is about to land on them.
    pub alertness: f32,
    /// Time between noticing and running.
    pub reaction: f32,
    /// Weak point: stays this long beside the catapult after a shot to watch the stone fly, and
    /// steps aside for nothing while there. 0 for a neighbour who doesn't.
    pub admires_machine: f32,
    pub hide: f32,
    pub gloat: f32,
}

impl Character {
    /// The neighbour in the brick cottage, who loves the catapult and never leaves it.
    pub fn pensioner() -> Self {
        Self {
            walk: 1.6,
            run: 3.2,
            rest: (1.8, 0.8),
            spread: 2.2,
            learning: 0.55,

            likes_rocks: 0.5,
            likes_catapult: 0.75,
            likes_phone: 0.7,
            spite: 0.15,
            player_pause: 12.0,
            call_pause: 45.0,
            repair_pause: Some(14.0),

            alertness: 0.6,
            reaction: 0.45,
            admires_machine: 2.5,
            hide: 3.5,
            gloat: 2.5,
        }
    }
}
