//! Builds a fight in small parts, so that the page can draw and answer the player in between. It
//! can begin while the player still looks at the neighbour in a menu. It knows nothing about the
//! browser.

use wars_guide::Lessons;
use wars_levels::{House, Rules};
use wars_sim::{Sim, SimBuilder};
use wars_tools::Kit;

use crate::{Helper, Playing, View};

pub struct Loading {
    /// The house whose sky is over the fight.
    sky: String,
    stage: Stage,
    /// Set once the player wants to fight.
    start: Option<Start>,
    /// The sign has to be on the screen before the rest of the work goes on.
    sign_due: bool,
}

/// What a fight needs besides the houses.
pub struct Start {
    /// What you and the neighbour bring.
    pub kits: [Kit; 2],
    /// Who comes along to help you.
    pub family: Vec<Helper>,
    /// Decides what happens by chance in the fight.
    pub seed: u64,
    /// What the player knows already.
    pub lessons: Lessons,
}

enum Stage {
    Build(Box<SimBuilder>),
    /// The simulation is there, and the view does not know about it yet.
    Built(Box<Sim>),
    Plan(Box<Sim>),
    Show(Box<Sim>),
    /// Waits for the player.
    Shown(Box<Sim>),
    /// Everything is there. The first pictures still load what the driver needs.
    Draw,
}

pub enum Progress {
    /// There is more to do, in this frame if there is time.
    More,
    /// Nothing more to do in this frame.
    Wait,
    Ready(Box<Playing>),
}

impl Loading {
    /// `sky` is the id of the house whose sky is over the fight. `old` is the last fight at the same
    /// houses, if there is one. That saves some work.
    #[must_use]
    pub fn new(sky: &str, old: Option<Sim>) -> Self {
        let builder = old.map_or_else(SimBuilder::default, SimBuilder::again);
        Self {
            sky: sky.to_owned(),
            stage: Stage::Build(Box::new(builder)),
            start: None,
            sign_due: false,
        }
    }

    /// The player wants to fight now. Until then, everything else gets ready.
    pub fn start(&mut self, start: Start) {
        self.start = Some(start);
        self.sign_due = !matches!(self.stage, Stage::Shown(_));
    }

    /// Does the next part. Call it with the same houses every time: yours and the
    /// neighbour's. Without a `view`, because it still shows another fight, only the simulation
    /// gets ready.
    ///
    /// # Errors
    /// If the graphics card is out of memory. The fight can still be played.
    pub fn step(
        &mut self,
        houses: [&House; 2],
        rules: &Rules,
        view: Option<&mut View>,
    ) -> Result<Progress, String> {
        if std::mem::take(&mut self.sign_due) {
            return Ok(Progress::Wait);
        }
        let (stage, progress) = match (std::mem::replace(&mut self.stage, Stage::Draw), view) {
            (Stage::Build(mut builder), _) => match builder.step(houses, rules) {
                None => (Stage::Build(builder), Progress::More),
                Some(sim) => (Stage::Built(Box::new(sim)), Progress::More),
            },
            (Stage::Built(sim), Some(view)) => {
                view.load(houses, &self.sky);
                (Stage::Plan(sim), Progress::More)
            }
            (Stage::Plan(mut sim), Some(view)) => {
                if view.plan_next(houses, rules) {
                    (Stage::Plan(sim), Progress::More)
                } else {
                    sim.furnish(&view.furniture());
                    sim.stand(view.solids());
                    (Stage::Show(sim), Progress::More)
                }
            }
            (Stage::Show(mut sim), Some(view)) => match view.load_next(&mut sim) {
                Ok(true) => (Stage::Show(sim), Progress::More),
                Ok(false) => (Stage::Shown(sim), Progress::More),
                Err(error) => {
                    self.stage = Stage::Show(sim);
                    return Err(error);
                }
            },
            (Stage::Shown(sim), view) => match self.start.take() {
                None => (Stage::Shown(sim), Progress::Wait),
                Some(start) => {
                    // Or the first picture of them has to make their models.
                    if let Some(Err(error)) = view.map(|view| view.expect(&start.family)) {
                        self.stage = Stage::Shown(sim);
                        self.start = Some(start);
                        return Err(error);
                    }
                    let Start {
                        kits,
                        family,
                        seed,
                        lessons,
                    } = start;
                    let mut playing = Playing::new(*sim, houses, rules, kits, seed, lessons);
                    playing.invite(&family);
                    (Stage::Draw, Progress::Ready(Box::new(playing)))
                }
            },
            (waits, _) => (waits, Progress::Wait),
        };
        self.stage = stage;
        Ok(progress)
    }

    /// Whether nothing is left to do until the player wants to fight.
    #[must_use]
    pub fn waits(&self) -> bool {
        matches!(self.stage, Stage::Shown(_))
    }

    /// Whether only the first pictures are left to draw.
    #[must_use]
    pub fn only_draws(&self) -> bool {
        matches!(self.stage, Stage::Draw)
    }
}
