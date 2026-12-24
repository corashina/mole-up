//! Your family in a fight: who has come along, what each of them does, and what they would do if
//! you called them now. There is no list of orders to choose from. The order depends on what you
//! look at when you call.

use wars_core::{Owner, Relative, Who};
use wars_render::Kind;
use wars_rival::{Character, Command, Rival, Scene, View as Seen, Yard as Ground};
use wars_sim::{Event, STEP, Sim, Vector};
use wars_tools::{Control, HOLD_REACH, Person, Tool, Tools, Way, World};

/// You can point at places this far away, in metres.
const REACH: f32 = 60.0;
/// How far beside the neighbour you can look and still mean them.
const NEAR_THEM: f32 = 0.9;
/// They look for something to attack this close to where you point.
const NEAR_PLACE: f32 = 3.5;
/// Middle of a body, above the feet.
const CHEST: Vector = Vector::new(0.0, 0.9, 0.0);
/// Between two of them at the start, in metres.
const APART: f32 = 2.4;

/// Somebody who comes along to a fight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Helper {
    pub who: Relative,
    /// Share of the usual pause between two things that they do.
    pub rest: f32,
}

struct Member {
    who: Relative,
    rival: Rival,
    /// One step ago.
    before: Seen,
    /// Seconds since they threw something.
    since_throw: f32,
}

/// What one of the family looks like.
pub(crate) fn body(who: Relative) -> Kind {
    match who {
        Relative::Grandpa => Kind::Grandpa,
        Relative::Son => Kind::Son,
    }
}

/// One of the family, for the picture.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub kind: Kind,
    pub seen: Seen,
    pub since_throw: f32,
}

/// One of the family, for the display.
#[derive(Clone, Copy, Debug)]
pub struct State {
    pub who: Relative,
    /// Knocked over.
    pub down: bool,
    pub command: Option<Command>,
    /// There is nothing to do about the command now.
    pub idle: bool,
}

pub struct Family {
    yard: Ground,
    seed: u64,
    members: Vec<Member>,
    /// Everything that they can attack: what still stands of the other house, and the machines.
    targets: Vec<Vector>,
}

impl Family {
    /// `yard` is your side of the plot. Nobody is there yet.
    pub(crate) fn new(yard: Ground, seed: u64) -> Self {
        Self {
            yard,
            seed,
            members: Vec::new(),
            targets: Vec::new(),
        }
    }

    /// Takes them along. Call it before the fight begins.
    pub(crate) fn invite(&mut self, helpers: &[Helper]) {
        for (number, helper) in helpers.iter().enumerate().take(Who::FAMILY) {
            let mut character = match helper.who {
                Relative::Grandpa => Character::grandpa(),
                Relative::Son => Character::son(),
            };
            character.rest.0 *= helper.rest;
            character.rest.1 *= helper.rest;
            let side = [-1.0, 1.0][number % 2];
            let yard = Ground {
                start: self.yard.start + Vector::X * side * APART,
                ..self.yard.clone()
            };
            let rival = Rival::helper(number, character, yard, self.seed + 1 + number as u64);
            self.members.push(Member {
                who: helper.who,
                before: rival.view(),
                rival,
                since_throw: f32::INFINITY,
            });
        }
    }

    /// Looks again at what stands on the other side. This takes some time, so not in every step.
    pub(crate) fn look(&mut self, sim: &Sim, tools: &Tools) {
        if self.members.is_empty() {
            return;
        }
        let them = Owner::Neighbour;
        let pieces = sim.pieces().iter().enumerate();
        self.targets.clear();
        self.targets.extend(
            pieces
                .filter(|(_, piece)| piece.owner == them && piece.centre().y > 0.3)
                .filter(|(number, _)| sim.piece_stands(*number))
                .map(|(number, _)| sim.piece_pose(number).translation),
        );
        self.targets.extend(tools.machines(them));
    }

    /// Moves them on by one step. `scene` is the fight as they see it, without the targets.
    pub(crate) fn step(&mut self, you: Vector, scene: &Scene, world: &impl World) -> Vec<Person> {
        let targets = &self.targets;
        let scene = Scene { targets, ..*scene };
        let feet: Vec<_> = self.members.iter().map(|one| one.rival.view().at).collect();
        let members = self.members.iter_mut().enumerate();
        let people = members.map(|(number, one)| {
            one.before = one.rival.view();
            one.since_throw += STEP;
            let others = feet.iter().enumerate();
            let others = others.filter(|(other, _)| *other != number);
            one.rival.mind(others.map(|(_, at)| *at).chain([you]));
            one.rival.step(&scene, world)
        });
        people.collect()
    }

    /// Follows what the tools did in this step.
    pub(crate) fn heard(&mut self, events: &[wars_tools::Event]) {
        for event in events {
            if let wars_tools::Event::Threw {
                who: Who::Family(number),
                ..
            } = event
                && let Some(member) = self.members.get_mut(usize::from(*number))
            {
                member.since_throw = 0.0;
            }
        }
    }

    /// Knocks over whoever something of the neighbour's flew or fell on. The simulation does not
    /// know the family yet. This goes away once it does.
    pub(crate) fn hits(&mut self, sim: &Sim, reach: impl Fn(wars_sim::MissileKind) -> f32) {
        let theirs = |owner: Owner| owner == Owner::Neighbour;
        for member in &mut self.members {
            let chest = member.rival.view().at + CHEST;
            let flies = sim.flying().iter().any(|one| {
                one.lies.is_none()
                    && theirs(one.missile.owner)
                    && one.missile.at.distance(chest) < 0.6
            });
            let lands = sim.events().iter().any(|event| {
                matches!(*event, Event::Hit { kind, owner, at, .. }
                    if theirs(owner) && at.distance(chest) < reach(kind))
            });
            if flies || lands {
                member.rival.knock_over();
            }
        }
    }

    #[must_use]
    pub fn has(&self, who: Relative) -> bool {
        self.members.iter().any(|one| one.who == who)
    }

    /// Calls one of them. Returns false if they are not here.
    pub(crate) fn ask(&mut self, who: Relative, command: Command) -> bool {
        let member = self.members.iter_mut().find(|one| one.who == who);
        member.map(|one| one.rival.ask(command)).is_some()
    }

    /// What you would ask for if you called now. `them` are the feet of the neighbour. Nothing if
    /// you look at the sky, or at a lawn with nothing on it.
    pub(crate) fn order(
        &self,
        sim: &Sim,
        tools: &Tools,
        them: Vector,
        look: Vector,
        tool: Tool,
    ) -> Option<Command> {
        let you = Owner::You;
        let eye = sim.person().eye();
        let seen = sim.look_at(eye, look, REACH);
        let far = seen.as_ref().map_or(REACH, |seen| seen.at.distance(eye));
        // Nothing hides it, and you look at it or just beside it.
        let means = |at: Vector| {
            let along = (at - eye).dot(look);
            (0.0..far + 1.0).contains(&along) && at.distance(eye + look * along) < NEAR_THEM
        };
        // What you hold and aim yourself is a tool too.
        let held = tools.holds(you).filter(|item| item.way() != Way::Shield);
        let tool = held.map_or(tool, Tool::Item);
        if !tool.marks() {
            if means(them + CHEST) {
                return Some(Command::Pester);
            }
            if let Some(at) = tools.machines(Owner::Neighbour).find(|at| means(*at)) {
                return Some(Command::Attack { tool, at });
            }
        }
        let seen = seen?;
        if Owner::of_side(seen.at.z) != you {
            if tool.marks() {
                return Some(Command::Attack { tool, at: seen.at });
            }
            let far = |at: &Vector| at.distance(seen.at);
            let targets = self.targets.iter().copied();
            let at = targets.min_by(|a, b| far(a).total_cmp(&far(b)))?;
            return (far(&at) < NEAR_PLACE).then_some(Command::Attack { tool, at });
        }
        let machines = || {
            let mut items = tools.kit(you).items();
            items.any(|item| item.way() == Way::Machine && item.control() != Control::Aimed)
        };
        let planks = tools.pile(you).distance(seen.at) < HOLD_REACH / 2.0;
        if seen.owner.is_some() || planks || !machines() {
            Some(Command::Repair)
        } else {
            Some(Command::Machines)
        }
    }

    /// Everybody who is here.
    pub fn states(&self) -> impl Iterator<Item = State> {
        self.members.iter().map(|one| State {
            who: one.who,
            down: one.rival.view().doing == wars_rival::Doing::Down,
            command: one.rival.command(),
            idle: one.rival.is_idle(),
        })
    }

    /// The same for the picture, `blend` of the way from the step before to the last one.
    pub fn shown(&self, blend: f32) -> impl Iterator<Item = Shown> {
        self.members.iter().map(move |one| {
            let now = one.rival.view();
            Shown {
                kind: body(one.who),
                seen: Seen {
                    at: one.before.at.lerp(now.at, blend),
                    ..now
                },
                since_throw: one.since_throw,
            }
        })
    }
}
