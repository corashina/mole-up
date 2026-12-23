//! Lets the guards hear and see the simulation, and turns what they do into digging, dust and
//! people to draw. It knows nothing about the browser.

use std::cell::Cell;
use std::f32::consts::TAU;

use mole_art::characters::{Action as Pose, Kind};
use mole_guards::{
    Action, GuardEvent, GuardKind, GuardPlan, GuardSpawn, GuardView, Happening, Mole, Mood, Noise,
    NoiseKind, Squad, Vec3, World,
};
use mole_levels::House;
use mole_render::{Cloud, CloudKind, Person, Trap};
use mole_sim::{Claws, Event, STEP, Sim, Vector};

/// The dog's paws. They open a hole at once, because the guards already decide how fast it digs.
const DOG_CLAWS: Claws = Claws {
    speed: 1000.0,
    hardness: 3,
    radius: 0.5,
};
/// The mole makes one step sound for this many metres on the lawn.
const STRIDE: f32 = 0.55;
/// A fall of a smaller share of the house does not make the guards look up.
const LOUD_FALL: f32 = 0.03;
/// In a tunnel only a run to an open hole is faster than this, in metres per second.
const RUNNING: f32 = 4.0;
/// Guards hear that run this far away, in metres. It is as loud as digging.
const RUN_HEARD: f32 = 9.0;
/// Below this speed a guard stands, in metres per second.
const STANDING: f32 = 0.3;
/// Steps for which an answer about the tunnels stays good, because a search takes long.
const TUNNEL_STEPS: u32 = 15;
/// Water and smoke let in at solid ground find a tunnel this near, in metres.
const SEEP: f32 = 1.0;
/// Rubble that moved this far and lies lower than this is in the way of the guards, in metres.
const MOVED: f32 = 1.0;
const IN_THE_WAY: f32 = 1.5;

pub struct Guards {
    squad: Squad,
    events: Vec<GuardEvent>,
    seen: Vec<Seen>,
    /// The soils that scrape loudly.
    hard: Vec<bool>,
    /// How far digging each soil is heard, where 1 is usual.
    loudness: Vec<f32>,
    /// How far the noise of the paws carries, where 1 is without quiet paws.
    paws: f32,
    walked: f32,
    /// How much of the house had come down when the guards last looked where the rubble lies.
    rubble: f32,
    steps: u32,
    tunnels: Cell<Option<Answer>>,
}

/// How a guard was drawn in the last two steps.
struct Seen {
    id: usize,
    before: Vec3,
    now: Vec3,
    turned_before: f32,
    turned: f32,
    kind: Kind,
    /// How it looks while it acts: the warning first, then the blow.
    acting: Pose,
    pose: Pose,
    seconds: f32,
}

#[derive(Clone, Copy)]
struct Answer {
    from: Vec3,
    connected: bool,
    step: u32,
}

/// What the guards may ask about the level.
struct Ground<'a> {
    sim: &'a Sim,
    step: u32,
    tunnels: &'a Cell<Option<Answer>>,
}

impl World for Ground<'_> {
    fn line_of_sight(&self, from: Vec3, to: Vec3) -> bool {
        self.sim.line_of_sight(vector(from), vector(to))
    }

    fn tunnels_connect(&self, from: Vec3, to: Vec3) -> bool {
        if let Some(answer) = self.tunnels.get()
            && answer.from == from
            && self.step.wrapping_sub(answer.step) < TUNNEL_STEPS
        {
            return answer.connected;
        }
        let soil = self.sim.soil();
        let connected = nearest_tunnel(self.sim, vector(from))
            .is_some_and(|start| soil.tunnels_connect(start, vector(to)));
        self.tunnels.set(Some(Answer {
            from,
            connected,
            step: self.step,
        }));
        connected
    }
}

fn nearest_tunnel(sim: &Sim, at: Vector) -> Option<Vector> {
    let steps = [0.0, -0.5, 0.5, -1.0, 1.0];
    let around = steps.into_iter().flat_map(|x| {
        steps
            .into_iter()
            .flat_map(move |y| steps.map(|z| Vector::new(x, y, z) * SEEP))
    });
    around
        .filter(|way| way.length() <= SEEP)
        .map(|way| at + way)
        .filter(|p| p.y < 0.0 && sim.soil().sample(*p) <= 0.0)
        .min_by(|a, b| (*a - at).length().total_cmp(&(*b - at).length()))
}

impl Guards {
    #[must_use]
    pub fn new(house: &House, sim: &Sim, seed: u64) -> Self {
        let lawn = |[x, z]: [f32; 2]| Vec3::new(x, 0.0, z);
        let [width, length] = house.ground.plot;
        let corner = Vec3::new(width / 2.0, 0.0, length / 2.0);
        let squad = Squad::new(GuardPlan {
            garden: (corner * -1.0, corner),
            walls: house
                .blocked()
                .into_iter()
                .map(|[west, north, east, south]| (lawn([west, north]), lawn([east, south])))
                .collect(),
            guards: house
                .guards
                .iter()
                .map(|guard| {
                    GuardSpawn::new(kind(guard.kind), lawn(guard.spawn))
                        .patrolling(guard.patrol.iter().copied().map(lawn))
                        .joining_at(guard.joins_at)
                })
                .collect(),
            hearing: house.hearing,
            seed,
        });
        let kinds = sim.soil().kinds();
        Self {
            squad,
            events: Vec::new(),
            seen: Vec::new(),
            hard: kinds.iter().map(|kind| kind.noise > 0.9).collect(),
            loudness: kinds.iter().map(|kind| kind.noise.min(1.5)).collect(),
            paws: 1.0,
            walked: 0.0,
            rubble: 0.0,
            steps: 0,
            tunnels: Cell::new(None),
        }
    }

    /// Sets how far the noise of the paws carries, where 1 is without quiet paws.
    pub fn set_paws(&mut self, paws: f32) {
        self.paws = paws;
    }

    /// Tells the guards about a noise of the equipment. They react in the next step.
    pub fn hear(&mut self, noise: &mole_gear::noise::Noise) {
        let kind = match noise.kind {
            mole_gear::NoiseKind::Footstep => NoiseKind::Footstep,
            mole_gear::NoiseKind::Dig => NoiseKind::Dig,
            mole_gear::NoiseKind::HardDig => NoiseKind::HardDig,
            mole_gear::NoiseKind::Sonar => NoiseKind::Sonar,
            mole_gear::NoiseKind::Explosion => NoiseKind::Explosion,
        };
        let at = point(Vector::from_array(noise.position));
        self.squad
            .report_noise(Noise::new(kind, at).with_radius(noise.radius_m));
    }

    /// Moves the guards on after a step of the simulation. The dog may dig in it.
    pub fn step(&mut self, sim: &mut Sim) {
        self.steps = self.steps.wrapping_add(1);
        self.listen(sim);
        self.squad.set_house_damage(sim.damage_share());
        self.squad.set_visibility(sim.guard_sight());
        self.squad.set_scanner_works(!sim.scanner_off());
        if self.rubble != sim.damage_share() && sim.moving_bodies() == 0 {
            self.rubble = sim.damage_share();
            self.walk_around_rubble(sim);
        }
        let mole = Mole {
            at: point(sim.mole().position),
            surfaced: sim.mole().eye().y > 0.0,
        };
        let ground = Ground {
            sim,
            step: self.steps,
            tunnels: &self.tunnels,
        };
        self.events.clear();
        self.events
            .extend_from_slice(self.squad.update(STEP, mole, &ground));
        for event in &self.events {
            if let Happening::Burrowed { depth } = event.what {
                burrow(sim, vector(event.at), depth);
            }
        }
        self.watch();
    }

    fn walk_around_rubble(&mut self, sim: &Sim) {
        let half = Vec3::new(0.25, 0.0, 0.25);
        for (i, piece) in sim.pieces().iter().enumerate() {
            let at = sim.piece_pose(i).translation;
            let moved = (at - piece.slab.pose.translation).length() > MOVED;
            if moved && at.y > 0.0 && at.y < IN_THE_WAY {
                let at = point(at);
                self.squad.nav_mut().set_blocked(at - half, at + half, true);
            }
        }
    }

    /// Tells the guards about every noise of the last step.
    fn listen(&mut self, sim: &Sim) {
        for event in sim.events() {
            let noise = match *event {
                Event::Dug { at, soil, .. } | Event::TooHard { at, soil } => {
                    let kind = if self.hard[soil] {
                        NoiseKind::HardDig
                    } else {
                        NoiseKind::Dig
                    };
                    let noise = Noise::new(kind, point(at));
                    noise.with_radius(noise.radius * self.loudness[soil] * self.paws)
                }
                Event::Fell { at, share } if share >= LOUD_FALL => {
                    Noise::new(NoiseKind::Collapse, point(at))
                }
                Event::UtilityBroke { at, utility, .. } => {
                    let effect = &sim.utilities()[utility].effect;
                    let lawn = point(at).on_ground();
                    self.squad
                        .send_away(kind(effect.distracts), lawn, effect.seconds);
                    continue;
                }
                _ => continue,
            };
            self.squad.report_noise(noise);
        }
        let mole = sim.mole();
        let speed = mole.velocity.length();
        // Crawling is quiet. Running is not, so the guards can meet the mole at its hole.
        let runs = mole.burrowed && speed > RUNNING;
        if runs || (mole.grounded && !mole.burrowed) {
            self.walked += speed * STEP;
        }
        if self.walked >= STRIDE {
            self.walked = 0.0;
            let noise = Noise::new(NoiseKind::Footstep, point(mole.position));
            let radius = if runs { RUN_HEARD } else { noise.radius };
            self.squad
                .report_noise(noise.with_radius(radius * self.paws));
        }
    }

    /// Remembers how each guard stands now, to draw the movement between two steps.
    fn watch(&mut self) {
        for guard in self.squad.guards() {
            let turned = guard.facing.x.atan2(guard.facing.z);
            let known = self.seen.iter_mut().find(|seen| seen.id == guard.id);
            let Some(seen) = known else {
                self.seen.push(Seen {
                    id: guard.id,
                    before: guard.at,
                    now: guard.at,
                    turned_before: turned,
                    turned,
                    kind: look(guard.kind),
                    acting: Pose::WindUp,
                    pose: pose(&guard, Pose::WindUp, 0.0),
                    seconds: 0.0,
                });
                continue;
            };
            seen.before = seen.now;
            seen.now = guard.at;
            seen.turned_before = seen.turned;
            seen.turned = turned;
            for event in self.events.iter().filter(|e| e.guard == guard.id) {
                seen.acting = match event.what {
                    Happening::WindingUp { .. } => Pose::WindUp,
                    Happening::Acted {
                        action: Action::Whack | Action::Pounce,
                        ..
                    } => Pose::Strike,
                    Happening::Acted { .. } => Pose::Work,
                    _ => continue,
                };
            }
            let pose = pose(&guard, seen.acting, seen.before.distance(seen.now) / STEP);
            seen.seconds = if pose == seen.pose {
                seen.seconds + STEP
            } else {
                0.0
            };
            seen.pose = pose;
        }
    }

    /// What the guards did in the last step.
    #[must_use]
    pub fn events(&self) -> &[GuardEvent] {
        &self.events
    }

    #[must_use]
    pub fn squad(&self) -> &Squad {
        &self.squad
    }

    /// The guards to draw, `blend` of the way from the step before to the last one.
    pub fn people(&self, blend: f32) -> impl Iterator<Item = Person> + '_ {
        self.seen.iter().map(move |seen| {
            let at = seen.before.lerp(seen.now, blend);
            // The short way round, so that nobody spins when the angle passes half a turn.
            let turn = (seen.turned - seen.turned_before + TAU * 1.5).rem_euclid(TAU) - TAU / 2.0;
            Person {
                kind: seen.kind,
                action: seen.pose,
                seconds: seen.seconds + blend * STEP,
                position: [at.x, at.y, at.z],
                yaw: seen.turned_before + turn * blend,
            }
        })
    }

    /// The traps to draw.
    pub fn traps(&self) -> impl Iterator<Item = Trap> + '_ {
        self.squad.traps().iter().map(|trap| Trap {
            position: [trap.at.x, trap.at.y, trap.at.z],
            armed: 1.0 - trap.arming.min(1.0),
        })
    }

    /// The gardener's water and the smoke to draw. They thin out in their last second.
    pub fn clouds(&self) -> impl Iterator<Item = Cloud> + '_ {
        self.squad.clouds().iter().map(|cloud| Cloud {
            kind: match cloud.kind {
                mole_guards::CloudKind::Water => CloudKind::Water,
                mole_guards::CloudKind::Smoke => CloudKind::Smoke,
            },
            position: [cloud.at.x, cloud.at.y, cloud.at.z],
            radius: cloud.radius,
            strength: cloud.remaining.clamp(0.0, 1.0),
        })
    }
}

/// Opens the ground below a point on the lawn.
fn burrow(sim: &mut Sim, lawn: Vector, depth: f32) {
    let mut down = 0.0;
    while down < depth {
        sim.dig_at(lawn - Vector::Y * down, &DOG_CLAWS);
        down += DOG_CLAWS.radius;
    }
}

fn pose(guard: &GuardView, acting: Pose, speed: f32) -> Pose {
    match guard.acting {
        _ if guard.dazed => Pose::Panic,
        Some(_) => acting,
        None if speed > STANDING => Pose::Walk,
        None if guard.mood > Mood::Calm => Pose::Alert,
        None => Pose::Idle,
    }
}

fn kind(kind: mole_levels::GuardKind) -> GuardKind {
    match kind {
        mole_levels::GuardKind::Homeowner => GuardKind::Homeowner,
        mole_levels::GuardKind::Dog => GuardKind::Dog,
        mole_levels::GuardKind::Gardener => GuardKind::Gardener,
        mole_levels::GuardKind::PestController => GuardKind::PestController,
    }
}

fn look(kind: GuardKind) -> Kind {
    match kind {
        GuardKind::Homeowner => Kind::Homeowner,
        GuardKind::Dog => Kind::Dog,
        GuardKind::Gardener => Kind::Gardener,
        GuardKind::PestController => Kind::PestController,
    }
}

fn point(at: Vector) -> Vec3 {
    Vec3::new(at.x, at.y, at.z)
}

fn vector(at: Vec3) -> Vector {
    Vector::new(at.x, at.y, at.z)
}

#[cfg(test)]
mod tests {
    use mole_levels::campaign;
    use mole_sim::{Intent, UtilityKind};

    use super::*;

    fn play(number: usize) -> (Sim, Guards) {
        let campaign = campaign().expect("the levels load");
        let house = &campaign.houses[number];
        let sim = Sim::new(house, &campaign.rules);
        let guards = Guards::new(house, &sim, 1);
        (sim, guards)
    }

    #[test]
    fn nobody_guards_the_shed() {
        let (mut sim, mut guards) = play(0);
        guards.step(&mut sim);
        assert_eq!(guards.people(1.0).count(), 0);
        assert_eq!(guards.squad().hits_left(), 3);
    }

    #[test]
    fn the_homeowner_catches_a_mole_that_takes_its_time() {
        let (mut sim, mut guards) = play(1);
        let mut warnings = 0;
        let mut poses = Vec::new();
        for step in 0..60 * 90 {
            // Slowly round in a circle, a little below the lawn.
            sim.step(&Intent {
                forward: 0.3,
                dig: true,
                yaw: 2.4 + step as f32 * 0.003,
                pitch: if sim.mole().position.y > -0.8 {
                    -0.6
                } else {
                    0.0
                },
                ..Intent::default()
            });
            guards.step(&mut sim);
            let warns = |e: &&GuardEvent| matches!(e.what, Happening::WindingUp { .. });
            warnings += guards.events().iter().filter(warns).count();
            poses.extend(guards.people(1.0).map(|p| p.action));
            if guards.squad().hits_left() == 0 {
                break;
            }
        }
        assert!(warnings >= 3, "only {warnings} warnings");
        assert_eq!(guards.squad().hits_left(), 0);
        poses.dedup();
        assert!(poses.contains(&Pose::Walk));
        let blows = poses.windows(2).filter(|p| p[1] == Pose::Strike);
        assert!(blows.clone().count() >= 3);
        assert!(blows.into_iter().all(|p| p[0] == Pose::WindUp));
    }

    #[test]
    fn a_guard_moves_evenly_between_two_steps() {
        let (mut sim, mut guards) = play(1);
        let mut last: Option<[f32; 3]> = None;
        for _ in 0..600 {
            sim.step(&Intent::default());
            guards.step(&mut sim);
            for blend in [0.0, 0.5, 1.0] {
                let person = guards.people(blend).next().expect("the homeowner is there");
                let [x, _, z] = person.position;
                if let Some([old_x, _, old_z]) = last {
                    let speed = (x - old_x).hypot(z - old_z) / (STEP * 0.5);
                    assert!(speed < 4.0, "jumped at {speed} m/s");
                }
                last = Some(person.position);
            }
        }
    }

    #[test]
    fn the_dog_opens_the_lawn_and_water_finds_the_hole() {
        let (mut sim, _) = play(3);
        let lawn = Vector::new(-9.0, 0.0, 9.0);
        let below = lawn - Vector::Y * 0.8;
        assert_eq!(nearest_tunnel(&sim, below), None);
        burrow(&mut sim, lawn, 1.0);
        assert!(sim.soil().sample(below) <= 0.0);
        let beside = below + Vector::X * 0.9;
        assert!(nearest_tunnel(&sim, beside).is_some());
    }

    #[test]
    fn a_burst_pipe_draws_the_gardener_to_it() {
        let (mut sim, mut guards) = play(5);
        let (pipe, at) = sim
            .nearest_utility(UtilityKind::WaterPipe, Vector::ZERO)
            .expect("the villa has a pipe");
        let gardener = |guards: &Guards| {
            let mut all = guards.squad().guards();
            all.find(|g| g.kind == GuardKind::Gardener).map(|g| g.at)
        };
        sim.explode(at, 0.3, 0.0);
        let mut nearest = f32::INFINITY;
        for _ in 0..60 * 20 {
            sim.step(&Intent::default());
            guards.step(&mut sim);
            if let Some(gardener) = gardener(&guards) {
                nearest = nearest.min(gardener.ground_distance(point(at)));
            }
        }
        assert!(sim.utilities()[pipe].broken_at.is_some());
        assert!(nearest < 3.0, "the gardener stayed {nearest} m away");
    }
}
