//! Teaches a new player the game while they play, and puts warning sounds into words.
//!
//! [`Guide::step`] follows every step of the simulation, and [`Guide::view`] says once in each frame
//! what to show. It knows nothing about the browser.
//!
//! A hint appears when it is needed and goes when the player has done it. Each one is learnt once
//! and kept in [`Lessons`], so nobody is told twice. Only a player who is lost gets the same help
//! again.
//!
//! To teach something new, add a [`Lesson`]: its words in `words.rs`, and in `rules.rs` when it is
//! wanted and when it is done.

mod captions;
mod facts;
mod lessons;
mod rules;
mod words;

use mole_guards::{GuardEvent, Squad};
use mole_sim::{STEP, Sim};
use mole_ui::guide::{GuideView, Tip, Way};

use captions::Captions;
use facts::Facts;
pub use lessons::{Lesson, Lessons};

/// How long a card with a tick on it stays, in seconds.
const TICK_SECONDS: f32 = 0.9;

/// The card that is up.
#[derive(Clone, Copy, Debug)]
struct Shown {
    lesson: Lesson,
    seconds: f32,
    /// Seconds since the player did it.
    ticked: Option<f32>,
}

/// The help for one house, from its start to its end.
pub struct Guide {
    lessons: Lessons,
    changed: bool,
    facts: Facts,
    captions: Captions,
    shown: Option<Shown>,
}

impl Guide {
    /// `win_share` is the share of the house that has to come down, and `lessons` is what the player
    /// knows already.
    #[must_use]
    pub fn new(sim: &Sim, win_share: f32, lessons: Lessons) -> Self {
        Self {
            lessons,
            changed: false,
            facts: Facts::new(sim, win_share),
            captions: Captions::default(),
            shown: None,
        }
    }

    /// Follows one step of the simulation. `events` is what the guards did in it, and `yaw` is the
    /// direction of the view.
    pub fn step(&mut self, sim: &Sim, squad: &Squad, events: &[GuardEvent], yaw: f32) {
        self.facts.step(sim, squad, events, yaw);
        self.captions.step(sim, events);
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
            .filter(|&lesson| !self.lessons.knows(lesson))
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
        // Someone who gets lost again needs the same help again.
        if !lesson.repeats() {
            self.changed |= self.lessons.learn(lesson);
        }
    }

    /// What to show in this frame. `yaw` is the direction of the view.
    #[must_use]
    pub fn view(&self, sim: &Sim, yaw: f32) -> GuideView {
        let mole = sim.mole().eye().to_array();
        let tip = self.shown.map(|shown| {
            let (title, words) = words::of(shown.lesson);
            let goal = self.facts.goal().filter(|_| rules::has_arrow(shown.lesson));
            Tip {
                title,
                words,
                brief: !words::is_news(shown.lesson)
                    && goal.is_some()
                    && shown.seconds > 2.0 * words::reading_seconds(shown.lesson),
                way: goal.map(|goal| Way::new(mole, goal.to_array(), yaw)),
                done: shown.ticked.is_some(),
            }
        });
        GuideView {
            tip,
            captions: self.captions.view(mole, yaw),
        }
    }

    /// A large part of the house comes down soon, and the mole is still below it.
    #[must_use]
    pub fn is_falling(&self) -> bool {
        // The first time, a card says the same and more.
        let told = self.shown.is_some_and(|s| s.lesson == Lesson::Watch);
        self.facts.must_get_out() && !told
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
