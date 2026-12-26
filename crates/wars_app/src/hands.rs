//! What your own hands do in the picture.

use std::f32::consts::PI;

use wars_core::{Owner, Who};
use wars_feel::Sway;
use wars_render::{BEAT_SECONDS, Hands, Hold, ThingKind};
use wars_sim::{STEP, Vector};
use wars_tools::{Event, Item, JobKind, Moment, Readiness, Tool, Use};

use crate::{Fight, both_hands};

/// The hand is empty for this many seconds after a throw.
const THROW: f32 = 0.4;
/// A throw out of the net takes this many seconds, and is this share of a swing. Before it, the net
/// goes back by the second share.
const FLICK: f32 = 0.28;
const FLICKS: [f32; 2] = [0.32, 0.12];
/// Seconds between two blows of the hammer.
const BLOW: f32 = 0.4;
/// Metres in two steps, and speed of a full walk in metres per second.
const DOUBLE_STEP: f32 = 1.3;
const WALK: f32 = 4.0;
/// While you dance, your eye goes this far to the side and up, in metres. It never turns, which would
/// make people sick.
const DANCES: [f32; 2] = [0.030, 0.012];

/// What is thrown lies on the palm.
fn palm(tool: Tool, pull: f32) -> Hold {
    let kind = match tool {
        Tool::Item(Item::Gnomes) => ThingKind::Gnome,
        Tool::Item(Item::BowlingBall) => ThingKind::BowlingBall,
        Tool::Item(Item::FryingPan) => ThingKind::FryingPan,
        Tool::Item(Item::PaintBalloon) => ThingKind::Balloon,
        _ => return Hold::Rock { pull },
    };
    Hold::Thing { kind, pull }
}

/// Follows a fight for what the hands need to know.
#[derive(Debug, Default)]
pub struct Follow {
    /// Seconds since the last throw.
    thrown: f32,
    worked: f32,
    walked: f32,
    walk: f32,
    before: Option<Vector>,
    /// How much you dance, from 0 to 1, and the beats of the music so far.
    groove: f32,
    beats: f32,
    /// The hose, the leaf blower or the vacuum cleaner while it works.
    runs: Option<Item>,
}

impl Follow {
    /// Follows one step of the fight.
    pub fn step(&mut self, fight: &Fight) {
        self.thrown += STEP;
        // Your family uses the same tools.
        let yours = |item| fight.tools().user(Owner::You, item) == Some(Who::You);
        let threw = |event: &Event| match *event {
            Event::Threw { who, .. } => who == Who::You,
            Event::Used {
                owner,
                item:
                    item @ (Item::Gnomes
                    | Item::BowlingBall
                    | Item::FryingPan
                    | Item::PaintBalloon
                    | Item::ButterflyNet),
                moment: Moment::Fires,
                ..
            } => owner == Owner::You && yours(item),
            _ => false,
        };
        if fight.tool_events().iter().any(threw) {
            self.thrown = 0.0;
        }
        for event in fight.tool_events() {
            if let Event::Used {
                owner: Owner::You,
                item: item @ (Item::Hose | Item::LeafBlower | Item::Vacuum),
                moment,
                ..
            } = *event
            {
                // The vacuum cleaner howls before it shoots, and the others as long as they work.
                let starts = match item {
                    Item::Vacuum => Moment::Warns,
                    _ => Moment::Fires,
                };
                self.runs = (moment == starts && yours(item)).then_some(item);
            }
        }
        self.worked = match fight.tools().work(Owner::You) {
            Some(_) => self.worked + STEP,
            None => 0.0,
        };
        let you = fight.sim().person();
        let metres = you.feet.distance(self.before.unwrap_or(you.feet));
        self.before = Some(you.feet);
        let speed = if you.grounded { metres / STEP } else { 0.0 };
        // More than a walk is a way back to the garden.
        self.walked += metres.min(0.2);
        self.walk += ((speed / WALK).min(1.0) - self.walk) * 0.15;
        let song = fight.dances(Owner::You);
        self.groove += (f32::from(song.is_some()) - self.groove) * 0.08;
        self.beats += STEP / BEAT_SECONDS;
        if let Some(seconds) = song {
            self.beats = seconds / BEAT_SECONDS;
            // One hand goes down on every beat.
            let off = (0.5 * self.beats - self.walked / DOUBLE_STEP + 0.5).rem_euclid(1.0) - 0.5;
            self.walked += off * 0.2 * DOUBLE_STEP;
        }
    }

    /// How your view moves while you dance: to one side on every beat, and then to the other.
    #[must_use]
    pub fn sway(&self) -> Sway {
        let turn = PI * self.beats;
        Sway {
            right: DANCES[0] * self.groove * turn.cos(),
            up: -DANCES[1] * self.groove * turn.cos().powi(2),
            ..Sway::default()
        }
    }

    /// The hands with `tool` in them. None while you sit on the ground.
    #[must_use]
    pub fn hands(&self, fight: &Fight, tool: Tool) -> Option<Hands> {
        let (tools, you) = (fight.tools(), Owner::You);
        let waits = |tool| match tool {
            Tool::Item(item) => tools.readiness(you, item) != Readiness::Ready,
            Tool::Rocks => false,
        };
        let nails = matches!(tools.offer(you), Some(Use::Repair(job)) if job.kind == JobKind::Hole);
        let hold = if tools.holds(you).is_some() || tools.hauls(you).is_some() {
            Hold::Machine
        } else if self.worked > 0.0 {
            Hold::Hammer {
                beat: self.worked / BLOW,
            }
        } else if tool.is_phone() {
            Hold::Phone
        } else if tool == Tool::Item(Item::Trampoline) {
            // The view knows how far up it is.
            Hold::Tool {
                kind: ThingKind::Trampoline,
                on: 0.0,
            }
        } else if let Tool::Item(item) = tool
            && let Some(kind) = both_hands::kind(item)
        {
            let away = tools.lies(you, item).is_some() || waits(tool);
            if matches!(item, Item::CardboardHouse | Item::Barbecue) && away {
                Hold::Empty
            } else {
                // The view knows how far a net has swung, and whether the rug lies on the lawn.
                let on = if item != Item::ButterflyNet {
                    0.0
                } else if self.thrown < FLICK {
                    FLICKS[0] * (self.thrown / FLICK * PI).sin()
                } else {
                    -FLICKS[1] * tools.power(you).unwrap_or(0.0)
                };
                Hold::Tool { kind, on }
            }
        } else if let Tool::Item(item @ (Item::Hose | Item::LeafBlower | Item::Vacuum)) = tool {
            Hold::Tool {
                kind: match item {
                    Item::Hose => ThingKind::Nozzle,
                    Item::LeafBlower => ThingKind::LeafBlower,
                    _ => ThingKind::Vacuum,
                },
                on: f32::from(self.runs == Some(item)),
            }
        } else if tool.marks() {
            Hold::Empty
        } else if self.thrown < THROW {
            Hold::Thrown { since: self.thrown }
        } else if let Some(pull) = tools.power(you) {
            palm(tool, pull)
        } else if nails && tools.planks(you) > 0 {
            Hold::Plank
        } else if waits(tool) {
            Hold::Empty
        } else {
            palm(tool, 0.0)
        };
        (fight.sim().down(you) <= 0.0).then_some(Hands {
            hold,
            stride: self.walked / DOUBLE_STEP,
            walk: self.walk.max(self.groove),
        })
    }
}
