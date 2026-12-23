//! What there is to learn, and what the player knows already.

use std::collections::BTreeSet;

use mole_gear::save::SaveDocument;
use mole_guards::GuardKind;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One thing to learn. When several are wanted at once, the first one in [`Lesson::ALL`] goes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lesson {
    /// A guard is about to strike.
    Strike,
    /// The mole has been hit.
    Hit,
    /// The house comes down and the mole should go and look.
    Watch,
    /// A water pipe is near.
    Pipe,
    /// A power cable is near.
    Cable,
    Homeowner,
    Dog,
    Gardener,
    PestController,
    /// A guard sees the mole on the lawn.
    Seen,
    /// A guard has heard the mole.
    Heard,
    /// What creaks mean.
    Creaks,
    Clay,
    Sand,
    Mud,
    Gravel,
    Rock,
    Walk,
    Dive,
    /// Getting up again from a hole that is too deep.
    Climb,
    /// Finding the house from below.
    Approach,
    Undermine,
    /// The house stopped falling too early.
    Rest,
    /// Nothing has happened for a while.
    Lost,
}

impl Lesson {
    pub const ALL: [Self; 24] = [
        Self::Strike,
        Self::Hit,
        Self::Watch,
        Self::Pipe,
        Self::Cable,
        Self::Homeowner,
        Self::Dog,
        Self::Gardener,
        Self::PestController,
        Self::Seen,
        Self::Heard,
        Self::Creaks,
        Self::Clay,
        Self::Sand,
        Self::Mud,
        Self::Gravel,
        Self::Rock,
        Self::Walk,
        Self::Dive,
        Self::Climb,
        Self::Approach,
        Self::Undermine,
        Self::Rest,
        Self::Lost,
    ];

    /// Name in the save. Never change one, or players are told again.
    fn save_name(self) -> &'static str {
        match self {
            Self::Strike => "strike",
            Self::Hit => "hit",
            Self::Watch => "watch",
            Self::Homeowner => "homeowner",
            Self::Dog => "dog",
            Self::Gardener => "gardener",
            Self::PestController => "pest_controller",
            Self::Seen => "seen",
            Self::Heard => "heard",
            Self::Creaks => "creaks",
            Self::Clay => "clay",
            Self::Sand => "sand",
            Self::Mud => "mud",
            Self::Gravel => "gravel",
            Self::Rock => "rock",
            Self::Pipe => "pipe",
            Self::Cable => "cable",
            Self::Walk => "walk",
            Self::Dive => "dive",
            Self::Climb => "climb",
            Self::Approach => "approach",
            Self::Undermine => "undermine",
            Self::Rest => "rest",
            Self::Lost => "lost",
        }
    }

    /// Whether the player gets this again whenever it is needed.
    pub(crate) fn repeats(self) -> bool {
        matches!(self, Self::Climb | Self::Rest | Self::Lost)
    }

    /// Meeting this kind of guard.
    pub(crate) fn meeting(guard: GuardKind) -> Self {
        match guard {
            GuardKind::Homeowner => Self::Homeowner,
            GuardKind::Dog => Self::Dog,
            GuardKind::Gardener => Self::Gardener,
            GuardKind::PestController => Self::PestController,
        }
    }

    /// Meeting this soil, by its name in the level files. Topsoil is what everything else is
    /// compared with, so there is nothing to say about it.
    pub(crate) fn digging(soil: &str) -> Option<Self> {
        Some(match soil {
            "clay" => Self::Clay,
            "sand" => Self::Sand,
            "mud" => Self::Mud,
            "gravel" => Self::Gravel,
            "rock" => Self::Rock,
            _ => return None,
        })
    }
}

/// What the player has learnt, in this house and before.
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
    const KEY: &'static str = "mole-up.lessons";
    const VERSION: u64 = 1;

    fn migrate(_from: u64, _data: Value) -> Option<Value> {
        None
    }

    fn repair(self) -> Self {
        // Names from another version do no harm.
        self
    }
}

#[cfg(test)]
mod tests {
    use mole_gear::save::{Loaded, MemoryStore, load, save};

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
        assert!(lessons.learn(Lesson::Dive));
        assert!(!lessons.learn(Lesson::Dive), "it is not new any more");
        save(&mut store, &lessons).expect("the store works");
        let Ok(Loaded::Latest(loaded)) = load::<Lessons>(&store) else {
            panic!("the lessons are gone");
        };
        assert!(loaded.knows(Lesson::Dive) && !loaded.knows(Lesson::Walk));
    }

    #[test]
    fn every_soil_in_the_level_files_is_introduced() {
        let campaign = mole_levels::campaign().expect("the levels load");
        let without: Vec<_> = campaign
            .rules
            .soils
            .keys()
            .filter(|name| Lesson::digging(name).is_none())
            .collect();
        assert_eq!(without, ["topsoil"]);
    }
}
