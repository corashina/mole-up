//! The numbers that make one neighbour feel different from another. The ten are in
//! [`crate::roster`].
//!
//! Strength, reload times and prices are not here, because the tools have them for both sides. Which
//! tools a neighbour brings is in `wars_levels/data/neighbours.json`.

use wars_tools::Item;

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

    /// How much they like to throw rocks, up to 1. They never do what they like 0.
    pub likes_rocks: f32,
    /// The same for tools, by [`Item::id`]. They leave a tool alone that is not in the list. The
    /// list may name tools that the game does not have yet.
    pub likes: &'static [(&'static str, f32)],
    /// Chance that a new spot is a corner of the ground floor, which brings down the most.
    pub cunning: f32,
    /// Chance that a new target is one of the player's machines and not the house.
    pub spite: f32,
    /// Time between two rocks at the player instead of the house.
    pub player_pause: f32,
    /// Time between two calls, however many coins they have.
    pub call_pause: f32,
    /// Time between two repaired holes. `None` for a neighbour who never repairs.
    pub repair_pause: Option<f32>,

    /// Chance that a block is perfect, and that it at least helps. The rest goes wrong.
    pub timing: (f32, f32),
    /// Chance to notice something that is about to land on them.
    pub alertness: f32,
    /// Time between noticing and running.
    pub reaction: f32,
    pub hide: f32,
    pub gloat: f32,
    /// Hits within a short time that send them into hiding: 1 or 2.
    pub nerves: u32,
    /// Shots at one spot before they try another.
    pub stubborn: u32,
    /// Shots that their machines send to one place before they choose another. Everybody else's
    /// machines choose a new place each time.
    pub machines_stare: u32,

    // Weak points that not everybody has.
    /// Stays this long beside a machine after loading it to watch it, and steps aside for nothing
    /// while there. 0 for a neighbour who doesn't.
    pub admires_machine: f32,
    /// Lies down on the lawn after so many attacks, for so many seconds, and looks out for nothing.
    pub breaks: Option<(u32, f32)>,
    /// Chance to walk away from a repair that they have begun.
    pub forgets: f32,
    /// Runs after things that land on their lawn.
    pub fetches: bool,
    /// Has another weak point after so many seconds.
    pub moods: Option<f32>,
}

impl Character {
    /// How much they like a tool, up to 1.
    #[must_use]
    pub fn likes(&self, item: Item) -> f32 {
        let found = self.likes.iter().find(|one| one.0 == item.id());
        found.map_or(0.0, |one| one.1)
    }

    /// Stands in for a player who has understood the game, to test fights.
    #[must_use]
    pub fn average() -> Self {
        Self {
            walk: 3.0,
            run: 4.2,
            rest: (1.2, 0.9),
            spread: 1.8,
            learning: 0.6,
            likes_rocks: 0.5,
            likes: PLAYER,
            cunning: 0.5,
            spite: 0.15,
            player_pause: 12.0,
            call_pause: 45.0,
            repair_pause: Some(14.0),
            timing: (0.3, 0.3),
            alertness: 0.8,
            reaction: 0.4,
            hide: 3.5,
            gloat: 2.5,
            nerves: 2,
            stubborn: 5,
            machines_stare: 1,
            admires_machine: 0.0,
            breaks: None,
            forgets: 0.0,
            fetches: false,
            moods: None,
        }
    }

    /// Stands in for a player in their first fight: slow, aims badly, rarely looks up.
    #[must_use]
    pub fn beginner() -> Self {
        Self {
            walk: 2.5,
            rest: (2.8, 2.4),
            spread: 2.8,
            learning: 0.75,
            cunning: 0.3,
            timing: (0.1, 0.3),
            alertness: 0.4,
            reaction: 0.8,
            ..Self::average()
        }
    }

    /// Stands in for a player who has beaten most neighbours: quick, aims well, goes for the
    /// corners.
    #[must_use]
    pub fn skilled() -> Self {
        Self {
            rest: (0.7, 0.6),
            spread: 1.1,
            learning: 0.5,
            cunning: 0.75,
            spite: 0.25,
            call_pause: 25.0,
            repair_pause: Some(8.0),
            timing: (0.5, 0.3),
            alertness: 0.9,
            reaction: 0.3,
            ..Self::average()
        }
    }
}

/// What players think of the tools.
const PLAYER: &[(&str, f32)] = &[
    ("catapult", 0.75),
    ("crane", 0.75),
    ("plane", 0.7),
    ("laser", 0.7),
    ("slingshot", 0.7),
    ("water_truck", 0.7),
    ("storm", 0.7),
    ("cyclone", 0.7),
    ("thundercloud", 0.65),
    ("hail", 0.6),
    ("cannon", 0.65),
    ("fireworks", 0.65),
    ("lawnmower", 0.6),
    ("bowling_ball", 0.55),
    ("hose", 0.5),
    ("gnomes", 0.45),
    ("mattress", 0.5),
    ("paint_balloon", 0.45),
    ("trampoline", 0.5),
    ("butterfly_net", 0.5),
    ("rug", 0.5),
    ("cardboard_house", 0.4),
    ("barbecue", 0.45),
    ("remote_car", 0.45),
    ("party_speaker", 0.5),
];
