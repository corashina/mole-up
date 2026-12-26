//! The tools that came after the catapult and the plane. Each group has its own file. It says what
//! a tool sounds like at each moment, and what keeps sounding while something is there.

mod animals;
mod arms;
mod calls;
mod clouds;
mod defence;
mod garden;
mod house;
mod storm;
mod support;

use wars_audio::{BigTool, Director, Fight, Sound};
use wars_core::Owner;
use wars_sim::{STEP, Sim, Vector};
use wars_tools::{Event, Item, Moment, Part, Tools};

use crate::Neighbour;
pub use arms::moved;

/// Things that can sound without an end. Each side has its own of each.
#[derive(Clone, Copy, Debug)]
pub enum Hum {
    Laser,
    Sizzle,
    Crane,
    Beeps,
    Truck,
    Jet,
    Flood,
    Scooter,
    Sling,
    Mower,
    Pan,
    Hose,
    Splash,
    Blower,
    Ball,
    Vacuum,
    Washer,
    Magnet,
    Dog,
    Bees,
    Acid,
    Gas,
    Grill,
    Car,
    /// What falls from a cloud.
    Downpour,
    Wind,
    /// The other side of a wide wind.
    WindBehind,
}

const HUMS: usize = Hum::WindBehind as usize + 1;

impl Hum {
    fn id(self, owner: Owner) -> usize {
        self as usize * 2 + owner.index()
    }
}

/// Something that sounds on and on in this step.
#[derive(Clone, Copy, Debug)]
struct Running {
    id: usize,
    sound: Sound,
    at: Vector,
    pitch: f32,
    level: f32,
}

/// The last thing that a tool reported.
#[derive(Clone, Copy, Debug)]
struct Last {
    owner: Owner,
    item: Item,
    moment: Moment,
    since: f32,
}

/// What every group needs in one step.
pub struct Cx<'a> {
    pub sim: &'a Sim,
    pub tools: &'a Tools,
    pub there: Neighbour,
    pub director: &'a mut Director,
}

impl Cx<'_> {
    pub fn tell(&mut self, event: Fight) {
        self.director.event(event.into());
    }
}

#[derive(Debug, Default)]
pub struct Used {
    /// What sounded in the last step.
    before: Vec<usize>,
    now: Vec<Running>,
    last: Vec<Last>,
    /// Where things were in the last step, and how fast they went, by [`Hum`] and side.
    places: [[Option<(Vector, f32)>; 2]; HUMS],
    /// Seconds since the party speaker of each side began to play.
    songs: [f32; 2],
    /// How far a cyclone has turned, from 0 to 1.
    turn: f32,
    /// What the tools show. Kept only so that no step needs new memory.
    parts: Vec<Part>,
}

impl Used {
    pub fn step(
        &mut self,
        sim: &Sim,
        tools: Option<&Tools>,
        there: Neighbour,
        director: &mut Director,
    ) {
        self.now.clear();
        if let Some(tools) = tools {
            self.parts.clear();
            tools.show(&mut self.parts);
            self.listen(&mut Cx {
                sim,
                tools,
                there,
                director,
            });
        }
        for run in &self.now {
            let event = Fight::Runs {
                id: run.id as u32,
                sound: run.sound,
                at: run.at.into(),
                pitch: run.pitch,
                level: run.level,
            };
            director.event(event.into());
        }
        for &id in &self.before {
            if self.now.iter().all(|run| run.id != id) {
                director.event(Fight::Stops { id: id as u32 }.into());
            }
        }
        self.before.clear();
        self.before.extend(self.now.iter().map(|run| run.id));
    }

    fn listen(&mut self, cx: &mut Cx) {
        for last in &mut self.last {
            last.since += STEP;
        }
        for song in &mut self.songs {
            *song += STEP;
        }
        for event in cx.tools.events() {
            arms::shields(event, cx);
            if let Event::Used {
                owner,
                item,
                moment,
                at,
            } = *event
            {
                self.forget(owner, item);
                self.last.push(Last {
                    owner,
                    item,
                    moment,
                    since: 0.0,
                });
                arms::moment(owner, item, moment, at, cx);
                calls::moment(owner, item, moment, at, cx);
                defence::moment(item, moment, at, cx);
                garden::moment(owner, item, moment, at, cx);
                house::moment(owner, item, moment, at, cx);
                animals::moment(owner, item, moment, at, cx);
                storm::moment(owner, item, moment, at, cx);
                support::moment(self, owner, item, moment, at, cx);
                match (item, moment) {
                    (Item::Lawnmower, Moment::Fires) => self.starts(Hum::Mower, owner, at),
                    (Item::FryingPan, Moment::Fires) => self.starts(Hum::Pan, owner, at),
                    (Item::Washer, Moment::Fires) => self.starts(Hum::Washer, owner, at),
                    (Item::ButterflyNet, Moment::Fires) => {
                        animals::let_go(self, owner, at, &cx.tools.animals());
                    }
                    _ => {}
                }
            }
        }
        defence::blocks(cx);
        let there = cx.tools.animals();
        for owner in Owner::BOTH {
            arms::beam(self, owner, cx);
            calls::vehicles(self, owner, cx);
            calls::courier(self, owner, cx);
            garden::hums(self, owner, cx);
            house::hums(self, owner, cx);
            animals::hums(self, &there, owner);
            clouds::hums(self, owner, cx);
            support::hums(self, owner, cx);
        }
        storm::hums(self, cx);
    }

    fn run(&mut self, hum: Hum, owner: Owner, sound: Sound, at: Vector, pitch: f32) {
        self.now.push(Running {
            id: hum.id(owner),
            sound,
            at,
            pitch,
            level: 1.0,
        });
    }

    /// The last moment of a tool, and the seconds since then.
    fn last(&self, owner: Owner, item: Item) -> Option<(Moment, f32)> {
        let mut all = self.last.iter();
        let last = all.find(|l| (l.owner, l.item) == (owner, item))?;
        Some((last.moment, last.since))
    }

    /// The tool was put away, so its last moment is over.
    fn forget(&mut self, owner: Owner, item: Item) {
        self.last.retain(|l| (l.owner, l.item) != (owner, item));
    }

    /// Something begins to move here.
    fn starts(&mut self, hum: Hum, owner: Owner, at: Vector) {
        self.places[hum as usize][owner.index()] = Some((at, 0.0));
    }

    /// Where it was in the last step.
    fn place(&self, hum: Hum, owner: Owner) -> Option<Vector> {
        self.places[hum as usize][owner.index()].map(|(at, _)| at)
    }

    /// How fast something goes that is at `place` now, and how fast it went before, in metres per
    /// second. Call it once in each step, also when the thing is not there.
    fn speed(&mut self, hum: Hum, owner: Owner, place: Option<Vector>) -> (Hum, f32, f32) {
        let memory = &mut self.places[hum as usize][owner.index()];
        let (from, before) = memory.unzip();
        let speed = match (place, from) {
            (Some(to), Some(from)) => to.distance(from) / STEP,
            // It has just come, so it is on its way.
            _ => f32::INFINITY,
        };
        *memory = place.map(|at| (at, speed));
        (hum, speed, before.unwrap_or(0.0))
    }
}

/// The neighbour says that something is coming. The player says nothing.
fn shout(owner: Owner, seconds: f32, cx: &mut Cx) {
    if owner == Owner::Neighbour {
        cx.tell(cx.there.warns(BigTool::Other, seconds));
    }
}

pub fn makes(sound: Sound, at: Vector, pitch: f32) -> Fight {
    Fight::Makes {
        sound,
        at: at.into(),
        force: 1.0,
        pitch,
    }
}

fn announces(sound: Sound, at: Vector, seconds: f32) -> Fight {
    Fight::Announces {
        sound,
        at: at.into(),
        seconds,
    }
}

/// The far end of a part that is one metre long before it is stretched.
fn tip(part: &Part) -> Vector {
    // Such a part stands upright when its pitch is 0.
    let (over, up) = (-part.pitch).sin_cos();
    let (right, back) = part.yaw.sin_cos();
    part.at + Vector::new(right * over, up, -back * over) * part.stretch
}

/// The shield of this person whose middle is here.
pub fn shield_at(tools: &Tools, owner: Owner, at: Vector) -> Option<Item> {
    [Item::Mattress, Item::Mirror].into_iter().find(|item| {
        let body = tools.body(owner, *item);
        body.is_some_and(|body| body.middle().distance(at) < 0.01)
    })
}
