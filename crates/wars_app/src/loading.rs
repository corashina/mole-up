//! Builds a fight in small parts, so that the page can draw and answer the player in between. It
//! knows nothing about the browser.

use wars_guide::Lessons;
use wars_levels::{House, Rules};
use wars_sim::{Sim, SimBuilder};
use wars_tools::Kit;

use crate::{Playing, View};

pub struct Loading {
    /// Decides what happens by chance in the fight.
    kits: [Kit; 2],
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
    /// `old` is the last fight at the same houses, if there is one. That saves some work.
    /// `kits` are what you and the neighbour bring.
    #[must_use]
    pub fn new(old: Option<Sim>, kits: [Kit; 2], seed: u64, lessons: Lessons) -> Self {
        let builder = old.map_or_else(SimBuilder::default, SimBuilder::again);
        Self {
            kits,
            seed,
            lessons,
            stage: Stage::Sign(builder),
        }
    }

    /// Does the next part. Call it with the same houses every time: yours and the
    /// neighbour's.
    ///
    /// # Errors
    /// If the graphics card is out of memory. The fight can still be played.
    pub fn step(
        &mut self,
        houses: [&House; 2],
        rules: &Rules,
        view: &mut View,
    ) -> Result<Progress, String> {
        let (stage, progress) = match std::mem::replace(&mut self.stage, Stage::Draw) {
            Stage::Sign(builder) => (Stage::Build(builder), Progress::Wait),
            Stage::Build(mut builder) => match builder.step(houses, rules) {
                None => (Stage::Build(builder), Progress::More),
                Some(mut sim) => {
                    view.load(houses, rules);
                    sim.furnish(&view.furniture());
                    sim.stand(view.solids());
                    let playing = Box::new(Playing::new(
                        sim,
                        houses,
                        rules,
                        self.kits,
                        self.seed,
                        self.lessons.clone(),
                    ));
                    (Stage::Show(playing), Progress::More)
                }
            },
            Stage::Show(mut playing) => match view.load_next(&mut playing.fight) {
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
