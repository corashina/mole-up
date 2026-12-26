//! Catapults, planes, hammers and planks.

use wars_audio::{BigTool, Director, Event as Heard, Fight, Sound, Ui};
use wars_core::{Owner, Who};
use wars_tools::{Body, Catapult, Event, Item, Threat, Tools};

use crate::{Neighbour, side, used};

/// What is in the air, or was a step ago.
#[derive(Debug, Default)]
pub struct Sky {
    /// Whose plane was close in the last step, by [`Owner::index`].
    planes: [bool; 2],
    /// The stone that is or was last in each catapult, by [`Owner::index`], as the number of its
    /// [`Threat`].
    stones: [u32; 2],
}

impl Sky {
    pub fn step(&mut self, tools: Option<&Tools>, there: Neighbour, director: &mut Director) {
        if let Some(tools) = tools {
            for event in tools.events() {
                self.hear(event, tools, there, director);
            }
        }
        for owner in Owner::BOTH {
            let plane = tools.and_then(|tools| tools.plane(owner));
            let plane = plane.filter(|plane| plane.close());
            let place = plane.map(|plane| plane.position(1.0));
            let before = std::mem::replace(&mut self.planes[owner.index()], place.is_some());
            let side = side(owner);
            if let Some(at) = place {
                let at = at.into();
                director.event(Fight::PlaneAt { side, at }.into());
            } else if before {
                director.event(Fight::PlaneGone { side }.into());
            }
        }
    }

    fn hear(&mut self, event: &Event, tools: &Tools, there: Neighbour, director: &mut Director) {
        let mut tell = |event: Fight| director.event(event.into());
        match *event {
            // The simulation reports each rock too, and nobody wants to hear it twice.
            Event::Threw { .. } | Event::LetGo { .. } => {}
            // A shield has sounds of its own.
            Event::TookHold { item, .. } if used::moved(item).is_some() => {}
            Event::MachineHit { owner, at } | Event::MachineBroke { owner, at }
                if used::shield_at(tools, owner, at).is_some() => {}
            // The plane itself is heard as soon as it is close.
            Event::PlaneHeard { .. } => {}
            Event::TookHold { owner, item } => {
                let body = tools.body(owner, item).map(Body::middle);
                let at = body.unwrap_or(tools.catapult(owner).middle());
                tell(Fight::Takes {
                    side: side(owner),
                    at: at.into(),
                });
            }
            Event::TookPlanks { owner } => tell(Fight::Takes {
                side: side(owner),
                at: tools.pile(owner).into(),
            }),
            Event::PickedUp { owner, at, .. }
            | Event::Filled { owner, at, .. }
            | Event::Lifted { owner, at }
            | Event::PutDown { owner, at }
            | Event::SwitchedOn { owner, at, .. } => tell(Fight::Takes {
                side: side(owner),
                at: at.into(),
            }),
            Event::WindUp { owner, at } => {
                let known = self.stones[0].max(self.stones[1]);
                let new = stones(tools).filter(|t| t.id > known).min_by_key(|t| t.id);
                if let Some(stone) = new {
                    self.stones[owner.index()] = stone.id;
                }
                if owner == Owner::Neighbour {
                    let seconds = new.map_or(Catapult::WIND_UP, |stone| stone.left);
                    tell(there.warns(BigTool::Catapult, seconds));
                }
                tell(Fight::Winding {
                    side: side(owner),
                    at: at.into(),
                });
            }
            Event::CatapultShot { owner, at } => {
                tell(Fight::Fires {
                    side: side(owner),
                    at: at.into(),
                });
                let id = self.stones[owner.index()];
                if let Some(stone) = stones(tools).find(|t| t.id == id) {
                    tell(Fight::ComesDown {
                        at: stone.at.into(),
                        seconds: stone.left,
                    });
                }
            }
            Event::CatapultLoaded { owner, at } => tell(Fight::Wound {
                side: side(owner),
                at: at.into(),
                ready: true,
            }),
            Event::MachineHit { at, .. } => tell(Fight::MachineHit { at: at.into() }),
            Event::MachineBroke { owner, at } => {
                // A catapult can break in the middle of a wind-up.
                if tools.catapult(owner).middle() == at {
                    tell(Fight::Wound {
                        side: side(owner),
                        at: at.into(),
                        ready: false,
                    });
                }
                tell(Fight::MachineBreaks { at: at.into() });
            }
            Event::PlaneCalled { owner, .. } => {
                if owner == Owner::Neighbour {
                    let seconds = tools.plane(owner).map_or(10.0, |plane| plane.lands_in());
                    tell(there.warns(BigTool::Plane, seconds));
                }
                // Heard from the caller, never from where the plane will come.
                let at = if owner == Owner::Neighbour {
                    there.at
                } else {
                    [0.0; 3]
                };
                tell(Fight::PhoneCall {
                    side: side(owner),
                    at,
                });
            }
            Event::PlaneDropped { owner, .. } => {
                if let Some(plane) = tools.plane(owner) {
                    tell(Fight::ComesDown {
                        at: plane.at.into(),
                        seconds: plane.lands_in(),
                    });
                }
            }
            Event::Hammered { at, .. } => tell(Fight::Hammer { at: at.into() }),
            Event::MachineFixed { at, .. }
            | Event::Nailed { at, .. }
            | Event::Propped { at, .. } => tell(Fight::Mended { at: at.into() }),
            // See `used`.
            Event::Used { .. } | Event::Blocked { .. } | Event::Sold { .. } => {}
            // The balloon itself has burst already. This says what it has hit.
            Event::Painted { who, at, .. } => {
                let pitch = match who {
                    Who::You => 1.0,
                    Who::Neighbour => there.who.voice(),
                    Who::Family(_) => 0.85,
                };
                tell(used::makes(Sound::Splutters, at, pitch));
            }
            Event::Splashed { at, .. } => tell(used::makes(Sound::PaintRuns, at, 1.0)),
            Event::Refused { owner, .. } => {
                if owner == Owner::You {
                    director.event(Heard::Ui(Ui::Denied));
                }
            }
        }
    }
}

/// Stones that are in a catapult or in the air. Asks both sides, because a weak shot lands at home.
fn stones(tools: &Tools) -> impl Iterator<Item = Threat> {
    Owner::BOTH
        .into_iter()
        .flat_map(|side| tools.threats(side))
        .filter(|threat| threat.item == Item::Catapult)
}

impl Neighbour {
    pub fn warns(self, tool: BigTool, seconds: f32) -> Fight {
        Fight::Warning {
            tool,
            at: self.at,
            voice: self.who.voice(),
            seconds,
        }
    }
}
