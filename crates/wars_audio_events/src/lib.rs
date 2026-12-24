//! Turns what the simulation, the tools and the neighbour report into sound.
//!
//! `wars_audio` knows nothing about physics and `wars_sim` knows nothing about sound; this crate
//! is the only place that knows both. Call [`SoundLink::step`] after every step of the fight, when
//! the simulation, the tools and the neighbour have all moved. Once per frame, hand [`ear`] and
//! [`SoundLink::scene`] to `GameAudio::update`.
//!
//! What it does not decide: who wins, and menu sounds. The game reports `Fight::Won`,
//! `Fight::Lost` and `Event::Ui` to the [`Director`] itself, because only it knows when they
//! happen.

mod blasts;
mod rubble;
mod steps;
mod tools;
mod used;

use wars_audio::{
    Director, Ear, Event as Heard, Fight, Line, Material, Missile, Person, Scene, Side, Sound,
};
use wars_core::{Air, Owner};
use wars_rival::Event as Did;
use wars_sim::{Event, MissileKind, STEP, Sim, Vector};
use wars_tools::{Item, Solid, Tools};

use rubble::{Falling, Hits};
use steps::Feet;
use tools::Sky;
use used::Used;

/// Parts of a house that let go together are a room from this share of the house on. Less is a
/// piece of wall, and more than [`HOUSE`] is most of the house.
const ROOM: f32 = 0.04;
const HOUSE: f32 = 0.4;
/// The neighbour complains about a hit at most once in this many seconds.
const COMPLAINS: f32 = 3.0;
/// The neighbour introduces themselves this many seconds after the start.
const GREETS: f32 = 1.2;
/// Softer hits, in joules, are a rock that rolls to a stop.
const ROLLS: f32 = 6.0;
/// Softer hits, in joules, are what is left of a potato that has burst already.
const SPLIT: f32 = 150.0;
/// Joules for the ear when a fallen piece breaks up into rubble.
const CRUMBLES: f32 = 40.0;

/// Weaker wind than this is not heard, so that a sunny, a foggy and a snowy day are quiet.
const BREEZE: f32 = 0.3;
/// The player looks for a roof above them once in so many steps.
const LOOKS_UP: u32 = 15;

/// Carries events from one fight to the [`Director`]. Make a new one for every fight.
#[derive(Debug)]
pub struct SoundLink {
    materials: Vec<Material>,
    hits: Hits,
    /// By [`Owner::index`].
    falling: [Falling; 2],
    feet: Feet,
    sky: Sky,
    used: Used,
    /// Seconds until the neighbour complains again.
    patience: f32,
    win_share: f32,
    /// Seconds until the neighbour has introduced themselves.
    greets: f32,
    /// Whether they say their own line when they dance next, instead of laughing.
    own_line: bool,
    /// Whether the player is under a roof, and the steps until they look up again.
    indoors: bool,
    looks_up: u32,
    /// Somebody has won.
    over: bool,
    /// Who the neighbour is.
    pub person: Person,
}

impl SoundLink {
    /// `win_share` is the destroyed share at which a house is lost, as in the rules of the levels.
    #[must_use]
    pub fn new(sim: &Sim, win_share: f32) -> Self {
        Self {
            materials: sim.materials().map(material).collect(),
            hits: Hits::default(),
            falling: Default::default(),
            feet: Feet::default(),
            sky: Sky::default(),
            used: Used::default(),
            patience: 0.0,
            win_share,
            greets: GREETS,
            own_line: false,
            indoors: false,
            looks_up: 0,
            over: false,
            person: Person::default(),
        }
    }

    /// The neighbour speaks up only after so many seconds, and laughs the next time they dance.
    pub fn greets_in(&mut self, seconds: f32) {
        self.greets = seconds;
        self.own_line = true;
    }

    /// Reports everything that happened in the last step. Call it after each step, also when one
    /// frame runs several, because the next step clears the events. `rival_feet` is where the
    /// neighbour stands. Leave the tools out as soon as somebody has won: they rest then, and what
    /// they report is old.
    pub fn step(
        &mut self,
        sim: &Sim,
        tools: Option<&Tools>,
        rival: &[Did],
        rival_feet: [f32; 3],
        director: &mut Director,
    ) {
        let there = Neighbour {
            at: [rival_feet[0], rival_feet[1] + 1.5, rival_feet[2]],
            who: self.person,
        };
        self.patience = (self.patience - STEP).max(0.0);
        if self.greets > 0.0 {
            self.greets -= STEP;
            if self.greets <= 0.0 {
                director.event(there.greets());
            }
        }
        self.over = tools.is_none();
        if self.looks_up == 0 {
            self.looks_up = LOOKS_UP;
            self.indoors = steps::indoors(sim, sim.person().eye());
        }
        self.looks_up -= 1;
        if let Some(step) = self.feet.step(sim) {
            director.event(step.into());
        }
        // The tools come first, so that a shout is heard before what it warns about.
        self.sky.step(tools, there, director);
        self.used.step(sim, tools, there, director);
        self.simulation(sim, tools, there, director);
        for event in rival {
            director.event(match *event {
                Did::Footstep { strength } => Heard::Fight(Fight::Step {
                    side: Side::Theirs,
                    ground: steps::ground(sim, rival_feet.into()),
                    at: rival_feet,
                    strength,
                }),
                Did::Startled => there.says(Line::Startled),
                Did::Hides => there.says(Line::Grumble),
                Did::Gloats => {
                    self.own_line = !self.own_line;
                    if self.own_line {
                        there.greets()
                    } else {
                        there.says(Line::Laugh)
                    }
                }
            });
        }
    }

    fn simulation(
        &mut self,
        sim: &Sim,
        tools: Option<&Tools>,
        there: Neighbour,
        director: &mut Director,
    ) {
        for owner in Owner::BOTH {
            self.falling[owner.index()].step(sim.damage_share(owner));
        }
        self.hits.start_step();
        for event in sim.events() {
            match *event {
                Event::Threw {
                    kind: MissileKind::Rock,
                    owner,
                    at,
                } => {
                    director.event(throw(owner, at));
                    if owner == Owner::Neighbour {
                        director.event(there.says(Line::Throw));
                    }
                }
                // The catapult and the plane are heard through the tools.
                Event::Threw { .. } => {}
                Event::Stopped { at, .. } => {
                    let far = |solid: &Solid| solid.at.distance_squared(at);
                    let solids = tools.into_iter().flat_map(Tools::solids);
                    let shields = solids.map(|(_, solid)| solid);
                    let hit = shields.min_by(|a, b| far(a).total_cmp(&far(b)));
                    director.event(Heard::Fight(match hit.map(|solid| solid.item) {
                        Some(Item::Mirror) => used::makes(Sound::MirrorMoves, at, 1.2),
                        Some(Item::Mattress) => Fight::Stopped { at: at.into() },
                        _ => Fight::MachineHit { at: at.into() },
                    }));
                }
                Event::Hit {
                    kind,
                    owner,
                    at,
                    energy,
                    material,
                    ..
                } => {
                    let least = if kind == MissileKind::Potato {
                        SPLIT
                    } else {
                        ROLLS
                    };
                    if energy < least {
                        continue;
                    }
                    director.event(Heard::Fight(Fight::Lands {
                        missile: missile(kind),
                        on: material.map(|m| self.material(m)),
                        at: at.into(),
                        energy,
                    }));
                    let their_wall = material.is_some() && Owner::of_side(at.z) == Owner::Neighbour;
                    if owner == Owner::You && their_wall && self.patience == 0.0 {
                        self.patience = COMPLAINS;
                        director.event(there.says(Line::Angry));
                    }
                }
                Event::KnockedOver { who, at } => {
                    director.event(Heard::Fight(Fight::KnockedOver {
                        side: side(who.side()),
                        at: at.into(),
                        voice: self.person.voice(),
                    }))
                }
                Event::Cracked {
                    at,
                    material,
                    count,
                } => director.event(Heard::Break {
                    material: self.material(material),
                    at: at.into(),
                    pieces: count,
                }),
                Event::Impact {
                    at,
                    material,
                    energy,
                } => {
                    let material = self.material(material);
                    self.hits.add(at, material, energy);
                }
                // A soft clatter.
                Event::Crumbled {
                    at,
                    material,
                    count,
                } => {
                    let material = self.material(material);
                    self.hits.add(at, material, CRUMBLES * count as f32);
                }
                Event::Cracking { room, at, .. } => {
                    director.event(Heard::Fight(Fight::RoomCracks {
                        side: side(sim.rooms()[room].owner),
                        at: at.into(),
                    }));
                }
                // What lets go in it is heard as falling.
                Event::RoomFell { .. } => {}
                Event::BlownBack { at, .. } => {
                    director.event(Heard::Fight(used::makes(Sound::Throw, at, 1.3)));
                }
                Event::Door { at, opens } => {
                    let sound = if opens {
                        Sound::DoorOpens
                    } else {
                        Sound::DoorShuts
                    };
                    director.event(Heard::Fight(used::makes(sound, at, 1.0)));
                }
                Event::Fell { at, owner, share } => self.fell(at, owner, share, there, director),
                Event::Exploded { at, .. } => {
                    director.event(Heard::Explosion { at: at.into() });
                }
                Event::Burst { kind, at, .. } => {
                    let sound = blasts::sound(kind);
                    director.event(Heard::Fight(used::makes(sound, at, 1.0)));
                }
            }
        }
        for hit in self.hits.hardest() {
            director.event(Heard::Impact {
                material: hit.material,
                at: hit.at.into(),
                energy: hit.energy,
            });
        }
    }

    fn fell(
        &mut self,
        at: Vector,
        owner: Owner,
        share: f32,
        there: Neighbour,
        director: &mut Director,
    ) {
        let Some(size) = self.falling[owner.index()].fell(share) else {
            return;
        };
        let at = at.into();
        if !(ROOM..HOUSE).contains(&size) {
            director.event(Heard::Collapse { at, size });
        } else {
            director.event(Heard::Fight(Fight::RoomFalls {
                side: side(owner),
                at,
                size,
            }));
        }
        if size >= ROOM && owner == Owner::Neighbour {
            director.event(there.says(Line::Despair));
        }
    }

    /// What the weather sounds like. Call it after each [`Self::step`], also when somebody has won:
    /// the weather falls silent then and leaves the end to the music. `thunder` tells whether one
    /// hears thunder far away now.
    pub fn weather(&mut self, air: Air, thunder: bool, director: &mut Director) {
        let heard = |strength: f32| if self.over { 0.0 } else { strength };
        director.event(Heard::Weather {
            rain: heard(air.rain),
            wind: heard(((air.wind - BREEZE) / (1.0 - BREEZE)).max(0.0)),
            indoors: self.indoors,
        });
        if thunder && !self.over {
            director.event(Heard::Thunder);
        }
    }

    /// The state of the fight for this frame.
    #[must_use]
    pub fn scene(&self, sim: &Sim) -> Scene {
        let strain = sim.strain();
        let lost = Owner::BOTH.map(|owner| sim.damage_share(owner) / self.win_share);
        let theirs = Owner::Neighbour.index();
        Scene {
            tension: lost[0].max(lost[1]),
            stress: strain.worst,
            weakest: strain.at.into(),
            collapsing: self.falling[theirs].is_falling() && lost[theirs] >= 1.0,
            menu: false,
        }
    }

    fn material(&self, index: usize) -> Material {
        self.materials.get(index).copied().unwrap_or(Material::Wood)
    }
}

/// Where the neighbour's head is, and how they sound.
#[derive(Clone, Copy, Debug)]
struct Neighbour {
    at: [f32; 3],
    who: Person,
}

impl Neighbour {
    fn says(self, line: Line) -> Heard {
        Heard::Fight(self.fight(line))
    }

    fn fight(self, line: Line) -> Fight {
        Fight::Says {
            line,
            at: self.at,
            voice: self.who.voice(),
        }
    }

    fn greets(self) -> Heard {
        Heard::Fight(Fight::Greets {
            who: self.who,
            at: self.at,
        })
    }
}

fn throw(owner: Owner, at: Vector) -> Heard {
    Heard::Fight(Fight::Throw {
        side: side(owner),
        at: at.into(),
    })
}

fn side(owner: Owner) -> Side {
    match owner {
        Owner::You => Side::Mine,
        Owner::Neighbour => Side::Theirs,
    }
}

fn missile(kind: MissileKind) -> Missile {
    match kind {
        MissileKind::Rock => Missile::Rock,
        MissileKind::Potato => Missile::Potato,
        MissileKind::Stone => Missile::Boulder,
        MissileKind::TennisBall => Missile::TennisBall,
        MissileKind::Furniture(_) => Missile::Furniture,
        MissileKind::Piano => Missile::Piano,
        MissileKind::Bathtub => Missile::Bathtub,
        // Both are clay.
        MissileKind::Gnome | MissileKind::FlowerPot => Missile::Gnome,
        MissileKind::BowlingBall => Missile::BowlingBall,
        MissileKind::FryingPan => Missile::FryingPan,
        MissileKind::Rocket => Missile::Firework,
        MissileKind::Shard => Missile::Shard,
        MissileKind::Mower => Missile::Furniture,
    }
}

/// Where the player listens from. `yaw` is the direction of the view in radians, as in
/// `wars_sim::Intent`.
#[must_use]
pub fn ear(eye: Vector, yaw: f32) -> Ear {
    Ear {
        at: eye.into(),
        right: [yaw.cos(), 0.0, yaw.sin()],
    }
}

/// The names come from the level files. A new one sounds like the most ordinary one until it
/// gets a sound of its own.
fn material(name: &str) -> Material {
    match name {
        "brick" => Material::Brick,
        "stone" => Material::Stone,
        "concrete" => Material::Concrete,
        "glass" => Material::Glass,
        "metal" => Material::Metal,
        "roof_tile" => Material::RoofTile,
        _ => Material::Wood,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_material_in_the_level_files_has_its_own_sound() {
        let campaign = wars_levels::campaign().unwrap();
        let sim = Sim::new([&campaign.houses[0]; 2], &campaign.rules);
        let link = SoundLink::new(&sim, campaign.rules.win_share);
        for (i, a) in link.materials.iter().enumerate() {
            assert!(!link.materials[..i].contains(a), "two sound like {a:?}");
        }
    }
}
