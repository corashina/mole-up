//! Builds a house in small parts, so that the page can draw and answer the player in between. It
//! knows nothing about the browser.

use mole_gear::Kit;
use mole_guide::Lessons;
use mole_levels::{House, Rules};
use mole_sim::{Sim, SimBuilder};

use crate::{Playing, View};

pub struct Loading {
    /// What the mole carries.
    kit: Kit,
    /// Decides what happens by chance in the house.
    seed: u64,
    /// What the player knows already.
    lessons: Lessons,
    stage: Stage,
}

enum Stage {
    /// The sign has to be on the screen before the work starts.
    Sign(SimBuilder),
    Build(SimBuilder),
    Show(Box<Playing>),
    /// Everything is there. The first pictures still load the garden and what the driver needs.
    Draw,
}

pub enum Progress {
    /// There is more to do, in this frame if there is time.
    More,
    /// Draw a picture before the next part.
    Wait,
    Ready(Box<Playing>),
}

impl Loading {
    /// `old` is the same house from the last attempt, if there is one. That saves some work.
    #[must_use]
    pub fn new(old: Option<Sim>, kit: Kit, seed: u64, lessons: Lessons) -> Self {
        let builder = old.map_or_else(SimBuilder::default, SimBuilder::again);
        Self {
            kit,
            seed,
            lessons,
            stage: Stage::Sign(builder),
        }
    }

    /// Does the next part. Call it with the same house every time.
    ///
    /// # Errors
    /// If the graphics card is out of memory. The house can still be played.
    pub fn step(
        &mut self,
        house: &House,
        rules: &Rules,
        view: &mut View,
    ) -> Result<Progress, String> {
        let (stage, progress) = match std::mem::replace(&mut self.stage, Stage::Draw) {
            Stage::Sign(builder) => (Stage::Build(builder), Progress::Wait),
            Stage::Build(mut builder) => match builder.step(house, rules) {
                None => (Stage::Build(builder), Progress::More),
                Some(sim) => {
                    let playing = Box::new(Playing::new(
                        sim,
                        house,
                        rules,
                        self.kit.clone(),
                        self.seed,
                        self.lessons.clone(),
                    ));
                    view.load(house, &playing.level);
                    (Stage::Show(playing), Progress::More)
                }
            },
            Stage::Show(mut playing) => match view.load_next(&mut playing.level) {
                Ok(true) => (Stage::Show(playing), Progress::More),
                Ok(false) => (Stage::Draw, Progress::Ready(playing)),
                Err(error) => {
                    self.stage = Stage::Show(playing);
                    return Err(error);
                }
            },
            Stage::Draw => (Stage::Draw, Progress::Wait),
        };
        self.stage = stage;
        Ok(progress)
    }

    /// Whether only the first pictures are left to draw.
    #[must_use]
    pub fn only_draws(&self) -> bool {
        matches!(self.stage, Stage::Draw)
    }
}
