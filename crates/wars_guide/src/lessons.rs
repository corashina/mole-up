//! What there is to learn, and what the player knows already.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wars_gear::save::SaveDocument;

/// One thing to learn. When several are wanted at once, the first one in [`Lesson::ALL`] goes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lesson {
    /// Something heavy is about to land on the player.
    Dodge,
    /// The player was knocked over.
    Hit,
    /// Rubble holds the player.
    Stuck,
    /// A room of the player's house is about to fall.
    Prop,
    Walk,
    /// A machine waits in the shed.
    Fetch,
    /// The player carries one, and it belongs into the front garden.
    SetUp,
    /// Nobody can throw over their own house.
    Front,
    Throw,
    /// What the damage numbers mean.
    Damage,
    /// The player's own catapult is broken.
    Fix,
    Planks,
    /// Where new planks come from.
    Pile,
    /// Where the catapult gets its stones from.
    Stones,
    /// The player carries stones, and the catapult needs them.
    Load,
    Phone,
}

impl Lesson {
    pub const ALL: [Self; 16] = [
        Self::Dodge,
        Self::Hit,
        Self::Stuck,
        Self::Prop,
        Self::Walk,
        Self::Fetch,
        Self::SetUp,
        Self::Front,
        Self::Throw,
        Self::Damage,
        Self::Fix,
        Self::Planks,
        Self::Pile,
        Self::Stones,
        Self::Load,
        Self::Phone,
    ];

    /// Name in the save. Never change one, or players are told again.
    fn save_name(self) -> &'static str {
        match self {
            Self::Dodge => "dodge",
            Self::Hit => "hit",
            Self::Stuck => "stuck",
            Self::Prop => "prop",
            Self::Walk => "walk",
            Self::Fetch => "fetch",
            Self::SetUp => "set_up",
            Self::Front => "front",
            Self::Throw => "throw",
            Self::Damage => "damage",
            Self::Fix => "fix",
            Self::Planks => "planks",
            Self::Pile => "pile",
            Self::Stones => "stones",
            Self::Load => "load",
            Self::Phone => "phone",
        }
    }
}

/// What the player has learnt, in this fight and before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lessons {
    learnt: BTreeSet<String>,
}

impl Lessons {
    #[must_use]
    pub fn knows(&self, lesson: Lesson) -> bool {
        self.learnt.contains(lesson.save_name())
    }

    /// Returns whether it was new.
    pub fn learn(&mut self, lesson: Lesson) -> bool {
        self.learnt.insert(lesson.save_name().to_owned())
    }
}

impl SaveDocument for Lessons {
    const KEY: &'static str = "neighbor-wars.lessons";
    const OLD_KEYS: &'static [&'static str] = &["mole-up.lessons"];
    const VERSION: u64 = 2;

    fn migrate(from: u64, _data: Value) -> Option<Value> {
        // Version 1 taught how to play the mole, which helps nobody in a fight.
        (from == 1).then(|| serde_json::json!({}))
    }

    fn repair(self) -> Self {
        // Names from another version do no harm.
        self
    }
}

#[cfg(test)]
mod tests {
    use wars_gear::save::{Loaded, MemoryStore, load, save};

    use super::*;

    #[test]
    fn every_lesson_has_its_own_name_in_the_save() {
        let names: BTreeSet<_> = Lesson::ALL
            .iter()
            .map(|lesson| lesson.save_name())
            .collect();
        assert_eq!(names.len(), Lesson::ALL.len());
    }

    #[test]
    fn lessons_survive_closing_the_page() {
        let mut store = MemoryStore::default();
        let mut lessons = Lessons::default();
        assert!(lessons.learn(Lesson::Throw));
        assert!(!lessons.learn(Lesson::Throw), "it is not new any more");
        save(&mut store, &lessons).expect("the store works");
        let Ok(Loaded::Latest(loaded)) = load::<Lessons>(&store) else {
            panic!("the lessons are gone");
        };
        assert!(loaded.knows(Lesson::Throw) && !loaded.knows(Lesson::Walk));
    }

    #[test]
    fn someone_who_played_the_mole_starts_afresh() {
        let old = serde_json::json!({ "learnt": ["walk", "hit"] });
        let new = Lessons::migrate(1, old).expect("it can be read");
        let lessons: Lessons = serde_json::from_value(new).expect("it fits");
        assert_eq!(lessons, Lessons::default());
    }
}
