//! Teaches a new player the game while they play, and puts the sounds of the fight into words.
//!
//! [`Guide::step`] follows every step of the simulation, and [`Guide::view`] says once in each frame
//! what to show. It knows nothing about the browser.
//!
//! A hint appears when it is needed and goes when the player has done it. Each one is learnt once
//! and kept in [`Lessons`], so nobody is told twice.
//!
//! To teach something new, add a [`Lesson`]: its words in `words.rs`, and in `rules.rs` when it is
//! wanted and when it is done.

mod captions;
mod facts;
mod lessons;
mod route;
mod rules;
mod words;

use wars_sim::{STEP, Sim, Vector};
use wars_tools::{Event, Tools};
use wars_ui::GameAction;
use wars_ui::guide::{GuideView, Tip, Way};

use captions::Captions;
use facts::{Deed, Facts};
pub use lessons::{Lesson, Lessons};

/// How long a card with a tick on it stays, in seconds.
const TICK_SECONDS: f32 = 0.9;
/// A card that can wait makes room after this many seconds, and stays away for that long.
const PATIENCE: f32 = 20.0;
const PAUSE: f32 = 40.0;

/// The card that is up.
#[derive(Clone, Copy, Debug)]
struct Shown {
    lesson: Lesson,
    seconds: f32,
    /// Seconds since the player did it.
    ticked: Option<f32>,
}

/// The help for one fight, from its start to its end.
pub struct Guide {
    lessons: Lessons,
    changed: bool,
    facts: Facts,
    captions: Captions,
    shown: Option<Shown>,
    /// Seconds until a card may come back that the player did not follow, by [`Lesson`].
    pauses: [f32; Lesson::ALL.len()],
}

impl Guide {
    /// `lessons` is what the player knows already.
    #[must_use]
    pub fn new(sim: &Sim, lessons: Lessons) -> Self {
        Self {
            lessons,
            changed: false,
            facts: Facts::new(sim),
            captions: Captions::default(),
            shown: None,
            pauses: [0.0; Lesson::ALL.len()],
        }
    }

    /// Somebody of the family has come along, and this key asks them for something.
    pub fn family_comes(&mut self, key: GameAction) {
        self.facts.family_key.get_or_insert(key);
    }

    /// The player has asked the family for something.
    pub fn family_asked(&mut self) {
        self.facts.note(Deed::AskedFamily);
    }

    /// Follows one step of the fight. Call it after the tools and the simulation have taken theirs.
    /// `events` is what the tools did in it, `coins` is what the player owns, and `yaw` is the
    /// direction of the view.
    pub fn step(&mut self, sim: &Sim, tools: &Tools, events: &[Event], coins: u32, yaw: f32) {
        self.facts.step(sim, tools, events, coins, yaw);
        self.captions.step(sim, events);
        for pause in &mut self.pauses {
            *pause -= STEP;
        }
        self.turn_the_card();
    }

    fn turn_the_card(&mut self) {
        if let Some(shown) = &mut self.shown {
            shown.seconds += STEP;
            if let Some(ticked) = &mut shown.ticked {
                *ticked += STEP;
                if *ticked >= TICK_SECONDS {
                    self.shown = None;
                }
            } else if rules::is_done(shown.lesson, &self.facts) {
                // Nobody can read a tick on a card that was up for a blink.
                shown.ticked = Some(0.0);
                let lesson = shown.lesson;
                self.learn(lesson);
            } else if words::is_news(shown.lesson)
                && shown.seconds >= words::reading_seconds(shown.lesson)
            {
                let lesson = shown.lesson;
                self.learn(lesson);
                self.shown = None;
            } else if !rules::still_wanted(shown.lesson, &self.facts) {
                self.shown = None;
            } else if rules::can_wait(shown.lesson) && shown.seconds > PATIENCE {
                self.pauses[shown.lesson as usize] = PAUSE;
                self.shown = None;
            }
        }
        // What the player does without help needs no card.
        for lesson in Lesson::ALL {
            let shown = self.shown.is_some_and(|shown| shown.lesson == lesson);
            let known = self.lessons.knows(lesson);
            if !shown && !known && rules::needs_no_card(lesson, &self.facts) {
                self.learn(lesson);
            }
        }
        let next = Lesson::ALL
            .into_iter()
            .filter(|&lesson| !self.lessons.knows(lesson) && self.pauses[lesson as usize] <= 0.0)
            .find(|&lesson| rules::is_wanted(lesson, &self.facts, &self.lessons));
        let Some(next) = next else { return };
        let makes_room = self
            .shown
            .is_none_or(|shown| rules::urgency(next) > rules::urgency(shown.lesson));
        if makes_room {
            self.put_aside();
            self.shown = Some(Shown {
                lesson: next,
                seconds: 0.0,
                ticked: None,
            });
        }
    }

    /// A card that had to go early comes back later, unless most of it was read.
    fn put_aside(&mut self) {
        let Some(shown) = self.shown.take() else {
            return;
        };
        let read = shown.seconds >= words::reading_seconds(shown.lesson) / 2.0;
        if words::is_news(shown.lesson) && read {
            self.learn(shown.lesson);
        }
    }

    fn learn(&mut self, lesson: Lesson) {
        self.changed |= self.lessons.learn(lesson);
    }

    /// What to show in this frame. `yaw` is the direction of the view.
    #[must_use]
    pub fn view(&self, sim: &Sim, yaw: f32) -> GuideView {
        let eye = sim.person().eye().to_array();
        let tip = self.shown.map(|shown| {
            let (title, words) = words::of(
                shown.lesson,
                self.facts.plane_key.unwrap_or(1),
                self.facts.family_key.unwrap_or(GameAction::Grandpa),
            );
            let goal = rules::goal(shown.lesson, &self.facts);
            let goal = match shown.lesson {
                // Nobody walks to the other house.
                Lesson::Throw | Lesson::Phone => goal,
                _ => goal.map(|goal| self.way_round(sim.person().feet, goal)),
            };
            Tip {
                title,
                words,
                brief: !words::is_news(shown.lesson)
                    && goal.is_some()
                    && shown.seconds > 2.0 * words::reading_seconds(shown.lesson),
                way: goal.map(|goal| Way::new(eye, goal.to_array(), yaw)),
                done: shown.ticked.is_some(),
            }
        });
        GuideView {
            tip,
            captions: self.captions.view(eye, yaw),
        }
    }

    /// Where to go next on the way to a place in the garden: the place itself, or a corner of the
    /// player's house before it.
    #[must_use]
    pub fn way_round(&self, feet: Vector, goal: Vector) -> Vector {
        self.facts.your_house.next(feet, goal)
    }

    /// The card that is up now.
    #[must_use]
    pub fn lesson(&self) -> Option<Lesson> {
        self.shown.map(|shown| shown.lesson)
    }

    /// Everything the player knows, if that grew since the last call.
    pub fn take_learnt(&mut self) -> Option<&Lessons> {
        std::mem::take(&mut self.changed).then_some(&self.lessons)
    }
}
