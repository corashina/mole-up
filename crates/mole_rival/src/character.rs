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
    /// For all the animals they have.
    pub likes_animals: f32,
    /// Chance that a new spot is a corner of the ground floor, which brings down the most.
    pub cunning: f32,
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
            rest: (2.0, 0.9),
            spread: 2.4,
            learning: 0.55,

            likes_rocks: 0.5,
            likes_catapult: 0.75,
            likes_phone: 0.7,
            likes_animals: 0.8,
            cunning: 0.3,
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

    /// Stands in for a player who has understood the game, to test fights.
    pub fn average() -> Self {
        Self {
            walk: 3.0,
            run: 4.2,
            rest: (1.2, 0.9),
            spread: 1.8,
            learning: 0.6,
            alertness: 0.8,
            reaction: 0.4,
            cunning: 0.5,
            admires_machine: 0.0,
            ..Self::pensioner()
        }
    }

    /// Stands in for a player in their first fight: slow, aims badly, rarely looks up.
    pub fn beginner() -> Self {
        Self {
            walk: 2.5,
            rest: (2.8, 2.4),
            spread: 2.8,
            learning: 0.75,
            cunning: 0.3,
            alertness: 0.4,
            reaction: 0.8,
            ..Self::average()
        }
    }
}
