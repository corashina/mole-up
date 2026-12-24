//! The fight being played, with its sound, its hints and how it feels. It knows nothing about the
//! browser.

use wars_audio::{Director, Ear, Event as Heard, Fight as Ended, Scene};
use wars_audio_events::{SoundLink, ear};
use wars_core::{Owner, Relative};
use wars_feel::Feel;
use wars_guide::{Guide, Lessons};
use wars_levels::{House, Rules};
use wars_sim::{STEP, Sim};
use wars_tools::Kit;
use wars_ui::GameAction;
use wars_ui::fight::Refusal;
use wars_ui::guide::{GuideView, Tip};

use crate::opening::{Line, Opening, Shot};
use crate::{Fight, Helper, Intent, display, hands::Follow, lead::Lead, neighbours};

/// Where you look when a fight begins, to the right: along the back of your house, at the shed.
pub const FIRST_LOOK: f32 = -1.05;

pub struct Playing {
    pub fight: Fight,
    pub feel: Feel,
    pub guide: Guide,
    pub hands: Follow,
    pub lead: Lead,
    sound: SoundLink,
    refusal: Option<Refusal>,
    /// The scene before the fight, while it lasts.
    opening: Option<Opening>,
    /// Seconds for which a sign says that the battle has begun.
    begins: f32,
}

/// How long that sign stays.
const BEGINS: f32 = 2.5;

impl Playing {
    /// `sim` must be new and have the same `houses`: yours and the neighbour's. `kits` are what you
    /// and the neighbour bring. `seed` decides what
    /// happens by chance, and `lessons` is what the player knows already.
    #[must_use]
    pub fn new(
        sim: Sim,
        houses: [&House; 2],
        rules: &Rules,
        kits: [Kit; 2],
        seed: u64,
        lessons: Lessons,
    ) -> Self {
        let mut sound = SoundLink::new(&sim, rules.win_share);
        sound.person = neighbours::voice(&houses[Owner::Neighbour.index()].id);
        Self {
            feel: Feel::default(),
            hands: Follow::default(),
            lead: Lead::default(),
            guide: Guide::new(&sim, lessons),
            sound,
            refusal: None,
            opening: None,
            begins: 0.0,
            fight: Fight::new(sim, houses, rules, kits, seed),
        }
    }

    /// Lets the fight begin at the back of the garden, after a `scene` if there is time for one. Call
    /// it before the first step, with the same houses.
    pub fn begin(&mut self, houses: [&House; 2], rules: &Rules, scene: bool) {
        self.fight.get_ready(houses, rules);
        if scene {
            let sim = self.fight.sim();
            let last = Shot {
                eye: sim.person().eye(),
                look: [FIRST_LOOK, 0.0],
            };
            let feet = self.fight.neighbour(1.0).at;
            self.opening = Some(Opening::new(sim, feet, last));
            self.sound.greets_in(Opening::SPEAKS);
        }
    }

    /// Whether the scene before the fight still runs.
    #[must_use]
    pub fn in_scene(&self) -> bool {
        self.opening.is_some()
    }

    /// Ends the scene before the fight.
    pub fn skip_scene(&mut self) {
        if let Some(mut opening) = self.opening.take() {
            self.fight.end_scene(opening.skip());
        }
    }

    /// Where the camera is in the scene before the fight. It keeps still for somebody who wants it
    /// `calm`.
    #[must_use]
    pub fn shot(&self, calm: bool) -> Option<Shot> {
        self.opening.map(|opening| opening.shot(calm))
    }

    /// What is said in the scene before the fight.
    #[must_use]
    pub fn line(&self) -> Option<Line> {
        self.opening?.line()
    }

    /// Whether the battle has begun a moment ago.
    #[must_use]
    pub fn begins(&self) -> bool {
        self.begins > 0.0
    }

    /// One step of the scene before the fight. Returns whether there is one.
    fn play_scene(&mut self, director: Option<&mut Director>) -> bool {
        let Some(opening) = &mut self.opening else {
            return false;
        };
        let Some(cue) = opening.step() else {
            self.skip_scene();
            return false;
        };
        let heard = opening.heard();
        self.fight.play(&cue);
        if let Some(director) = director {
            let at = cue.neighbour.at.to_array();
            let events = heard.as_slice();
            self.sound
                .step(self.fight.sim(), None, events, at, director);
        }
        true
    }

    /// Moves the fight on by one step. `director` hears what happens, if there is sound.
    pub fn step(&mut self, intent: &Intent, mut director: Option<&mut Director>) {
        if self.play_scene(director.as_deref_mut()) {
            return;
        }
        let fight = &mut self.fight;
        let before = fight.winner();
        let truce = fight.truce().is_some();
        fight.step(intent);
        self.begins = if truce && fight.truce().is_none() {
            BEGINS
        } else {
            (self.begins - STEP).max(0.0)
        };
        self.feel.step(fight.sim(), &intent.walk());
        self.hands.step(fight);
        self.lead.step(fight.tools());
        let used = fight.tool_events();
        self.refusal = display::refusal(used).or(self.refusal);
        self.guide.step(
            fight.sim(),
            fight.tools(),
            used,
            fight.coins(Owner::You),
            intent.yaw,
        );
        let Some(director) = director else {
            return;
        };
        let neighbour = fight.neighbour(1.0).at.to_array();
        let events = fight.rival().events();
        let tools = before.is_none().then(|| fight.tools());
        self.sound
            .step(fight.sim(), tools, events, neighbour, director);
        let sky = fight.sky();
        self.sound.weather(sky.air(), sky.thunders(), director);
        if let (None, Some((winner, _))) = (before, fight.winner()) {
            let voice = self.sound.person.voice();
            director.event(Heard::Fight(match winner {
                Owner::You => Ended::Won { neighbour, voice },
                Owner::Neighbour => Ended::Lost { neighbour, voice },
            }));
        }
    }

    /// Brings the player back to their garden.
    pub fn go_home(&mut self) {
        if self.fight.go_home() {
            self.feel.moved();
        }
    }

    /// Takes some of the family along. Call it once, before the first step.
    pub fn invite(&mut self, helpers: &[Helper]) {
        self.fight.invite(helpers);
        for helper in helpers {
            self.guide.family_comes(GameAction::ask(helper.who));
        }
    }

    /// Asks one of the family for what fits to the place that the player looks at.
    pub fn ask(&mut self, who: Relative, intent: &Intent) {
        if !self.fight.family().has(who) {
            return;
        }
        if self.fight.call(who, intent) {
            self.guide.family_asked();
        } else {
            self.refusal = Some(Refusal::NothingForFamily);
        }
    }

    /// Why the last press did nothing, once.
    pub fn take_refusal(&mut self) -> Option<Refusal> {
        self.refusal.take()
    }

    /// What the guide shows to a player who looks along `yaw`.
    #[must_use]
    pub fn help(&self, yaw: f32) -> GuideView {
        self.guide.view(self.fight.sim(), yaw)
    }

    /// The way to what the player chose in the arsenal.
    #[must_use]
    pub fn way(&self, yaw: f32) -> Option<Tip> {
        let eye = self.fight.sim().person().eye();
        let feet = self.fight.sim().person().feet;
        let round = |at| self.guide.way_round(feet, at);
        self.lead.tip(self.fight.tools(), eye, yaw, round)
    }

    /// Where the player listens from, and how the fight sounds in this frame.
    #[must_use]
    pub fn sound(&self, yaw: f32) -> (Ear, Scene) {
        let sim = self.fight.sim();
        let ear = match self.shot(false) {
            Some(shot) => ear(shot.eye, shot.look[0]),
            None => ear(sim.person().eye(), yaw),
        };
        (ear, self.sound.scene(sim))
    }
}
