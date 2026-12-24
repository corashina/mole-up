//! What your own hands do in the picture.

use wars_core::{Owner, Who};
use wars_render::{Hands, Hold, ThingKind};
use wars_sim::{STEP, Vector};
use wars_tools::{Event, Item, JobKind, Moment, Readiness, Tool, Use};

use crate::Fight;

/// The hand is empty for this many seconds after a throw.
const THROW: f32 = 0.4;
/// Seconds between two blows of the hammer.
const BLOW: f32 = 0.4;
/// Metres in two steps, and speed of a full walk in metres per second.
const DOUBLE_STEP: f32 = 1.3;
const WALK: f32 = 4.0;

/// What is thrown lies on the palm.
fn palm(tool: Tool, pull: f32) -> Hold {
    let kind = match tool {
        Tool::Item(Item::Gnomes) => ThingKind::Gnome,
        Tool::Item(Item::BowlingBall) => ThingKind::BowlingBall,
        Tool::Item(Item::FryingPan) => ThingKind::FryingPan,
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
                item: item @ (Item::Gnomes | Item::BowlingBall | Item::FryingPan),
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
            walk: self.walk,
        })
    }
}

#[cfg(test)]
mod tests {
    use wars_sim::Sim;
    use wars_tools::Kit;

    use super::*;
    use crate::Intent;

    #[test]
    fn a_throw_goes_from_the_palm_to_an_empty_hand_and_back() {
        let campaign = wars_levels::campaign().expect("the levels load");
        let houses = [&campaign.houses[0]; 2];
        let sim = Sim::new(houses, &campaign.rules);
        let mut fight = Fight::new(sim, houses, &campaign.rules, [Kit::default(); 2], 1);
        let mut follow = Follow::default();
        let mut hold = |fire, steps| {
            for _ in 0..steps {
                fight.step(&Intent {
                    fire,
                    ..Intent::default()
                });
                follow.step(&fight);
            }
            follow.hands(&fight, Tool::Rocks).expect("they stand").hold
        };
        assert!(matches!(hold(true, 30), Hold::Rock { pull } if pull > 0.3));
        assert!(matches!(hold(false, 3), Hold::Thrown { .. }));
        assert_eq!(hold(false, 40), Hold::Rock { pull: 0.0 });
    }
}
