//! Uses the tools on two real houses that really break.

use mole_core::Owner;
use mole_sim::{Event as Seen, Missile, MissileKind, Sim};
use mole_tools::{
    Aim, CALL_PRICE, Catapult, CatapultState, Event, Intent, Job, JobKind, Load, Order, Person,
    STEP, Tool, Tools, Vec3, Weapon, World, Yard, aim::aim,
};

struct Houses<'a>(&'a Sim);

impl World for Houses<'_> {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let way = to - from;
        let reach = way.length();
        (reach > 0.0)
            .then(|| self.0.look_at(from, way / reach, reach))?
            .map(|seen| seen.at)
    }
}

fn kind(load: Load) -> MissileKind {
    match load {
        Load::Rock => MissileKind::Rock,
        Load::Stone => MissileKind::Stone,
        Load::Piano => MissileKind::Piano,
        Load::Bathtub => MissileKind::Bathtub,
    }
}

fn load(kind: MissileKind) -> Load {
    match kind {
        MissileKind::Rock => Load::Rock,
        MissileKind::Stone => Load::Stone,
        MissileKind::Piano => Load::Piano,
        MissileKind::Bathtub => Load::Bathtub,
    }
}

const CATAPULT: Vec3 = Vec3::new(-4.0, 0.0, 4.5);

struct Fight {
    sim: Sim,
    tools: Tools,
    people: [Person; 2],
    jobs: Vec<Job>,
    steps: u32,
    hits: Vec<(Load, Vec3)>,
    events: Vec<Event>,
}

impl Fight {
    fn new() -> Self {
        let campaign = mole_levels::campaign().expect("levels load");
        let cottage = campaign.houses.iter().find(|h| h.id == "brick_cottage");
        let turned = |p: Vec3| Vec3::new(-p.x, p.y, -p.z);
        let planks = Vec3::new(5.0, 0.0, 6.0);
        let yard = |catapult, planks| Yard { catapult, planks };
        let person = |eye| Person {
            eye,
            coins: 1000,
            ..Person::default()
        };
        let eye = CATAPULT + Vec3::new(0.8, 1.6, 0.8);
        Self {
            sim: Sim::new([cottage.expect("is there"); 2], &campaign.rules),
            tools: Tools::new(
                [
                    yard(CATAPULT, planks),
                    yard(turned(CATAPULT), turned(planks)),
                ],
                3,
            ),
            people: [person(eye), person(turned(eye))],
            jobs: Vec::new(),
            steps: 0,
            hits: Vec::new(),
            events: Vec::new(),
        }
    }

    fn want(&mut self, who: Owner) -> &mut Intent {
        &mut self.people[who.index()].intent
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round().max(1.0) as u32 {
            if self.steps.is_multiple_of(15) {
                self.jobs = self
                    .sim
                    .holes()
                    .iter()
                    .map(|hole| Job {
                        id: hole.id as u32,
                        owner: hole.owner,
                        kind: JobKind::Hole,
                        at: hole.at,
                        out: hole.out,
                    })
                    .collect();
            }
            self.steps += 1;
            self.tools
                .step(&self.people, &self.jobs, &Houses(&self.sim));
            self.events.extend(self.tools.events());
            for order in self.tools.orders() {
                match *order {
                    Order::Launch {
                        load,
                        owner,
                        at,
                        velocity,
                    } => self.sim.launch(Missile {
                        kind: kind(load),
                        owner,
                        at,
                        velocity,
                    }),
                    Order::Patch { job, .. } => {
                        assert!(self.sim.patch(job as usize));
                        self.jobs.retain(|j| j.id != job);
                    }
                    Order::Prop { .. } | Order::Pay { .. } => {}
                }
            }
            self.sim.step(&mole_sim::Intent::default());
            for seen in self.sim.events() {
                if let Seen::Hit { kind, at, .. } = *seen {
                    self.tools.hit(load(kind), at);
                    self.hits.push((load(kind), at));
                }
            }
        }
    }

    /// Takes hold of the catapult if need be, and shoots at a place.
    fn shoot(&mut self, who: Owner, target: Vec3) {
        if !self.tools.on_catapult(who) {
            self.want(who).act = true;
            self.run(STEP);
            self.want(who).act = false;
        }
        let muzzle = self.tools.catapult(who).muzzle();
        let Aim { yaw, hold, .. } = aim(Weapon::Catapult, muzzle, target).expect("in reach");
        let want = self.want(who);
        (want.yaw, want.fire) = (yaw, true);
        self.run(hold);
        self.want(who).fire = false;
        self.run(STEP);
    }

    fn call(&mut self, target: Vec3) {
        // High up, so that the whole roof is in sight.
        let eye = Vec3::new(0.0, 14.0, 2.0);
        self.people[0].eye = eye;
        let Aim { yaw, pitch, .. } = aim(Weapon::Phone, eye, target).expect("always");
        *self.want(Owner::You) = Intent {
            yaw,
            pitch,
            tool: Tool::Phone,
            fire: true,
            ..Intent::default()
        };
        self.run(STEP);
        self.want(Owner::You).fire = false;
    }

    fn damage(&self) -> f32 {
        self.sim.damage_share(Owner::Neighbour)
    }
}

/// The middle of the neighbour's house, `up` metres above the lawn.
fn middle(sim: &Sim, up: f32) -> Vec3 {
    let theirs = sim.pieces().iter().filter(|p| p.owner == Owner::Neighbour);
    let (sum, n) = theirs.fold((Vec3::ZERO, 0.0), |(s, n), p| (s + p.centre(), n + 1.0));
    (sum / n).with_y(up)
}

#[test]
fn the_catapult_hits_where_its_warning_says_and_breaks_the_roof() {
    let mut fight = Fight::new();
    let target = middle(&fight.sim, 4.0);
    let mut last = 0.0;
    for shot in 0..4 {
        fight.shoot(Owner::You, target + Vec3::X * (shot as f32 - 1.5));
        let threat = fight.tools.threats(Owner::Neighbour).next().expect("warns");
        assert!(threat.left >= 2.0);
        fight.hits.clear();
        fight.run(threat.left + 0.2);
        let (load, at) = fight.hits[0];
        assert_eq!(load, Load::Stone);
        assert!(at.distance(threat.at) < 0.8, "{at} is not {}", threat.at);
        fight.run(Catapult::LOAD);
        last = fight.damage();
    }
    assert!(last > 0.0);
}

/// What the catapult and then the plane destroy with one hit at a place.
fn shot_and_called(across: f32) -> [f32; 2] {
    let mut shot = Fight::new();
    let target = middle(&shot.sim, 4.0) + Vec3::X * across;
    shot.shoot(Owner::You, target);
    shot.run(10.0);

    let mut called = Fight::new();
    called.call(target);
    assert!(matches!(called.tools.plane(Owner::You), Some(p) if p.owner == Owner::You));
    assert_eq!(CALL_PRICE, 100);
    called.run(6.0);
    assert_eq!(called.tools.threats(Owner::Neighbour).count(), 0);
    // It flies along the houses, so it comes to some places earlier.
    let heard = (0..15).find_map(|_| {
        called.run(0.1);
        called.tools.threats(Owner::Neighbour).next()
    });
    let threat = heard.expect("heard");
    called.run(threat.left + 0.2);
    let (load, at) = called.hits[0];
    assert!(matches!(load, Load::Piano | Load::Bathtub));
    assert!(at.distance(threat.at) < 1.0, "{at} is not {}", threat.at);
    called.run(4.0);
    [shot.damage(), called.damage()]
}

#[test]
fn the_plane_hits_harder_than_the_catapult() {
    // Over a room, over the hall and over another room, because one place can be harder.
    let all = [-3.0, 0.5, 3.0].map(shot_and_called);
    let sum = |tool: usize| all.iter().map(|hit| hit[tool]).sum::<f32>();
    assert!(sum(1) > 2.0 * sum(0), "{all:?}");
}

#[test]
fn a_stone_from_the_other_side_breaks_a_catapult() {
    let mut fight = Fight::new();
    for _ in 0..2 {
        fight.shoot(Owner::Neighbour, CATAPULT + Vec3::Y * 0.8);
        fight.run(12.0);
    }
    assert_eq!(
        fight.tools.catapult(Owner::You).state,
        CatapultState::Broken
    );
}

#[test]
fn a_person_nails_planks_over_a_real_hole() {
    let mut fight = Fight::new();
    // The neighbour stands in front of a wall piece, and rocks come from your side.
    let front = fight.sim.pieces().iter();
    let front = front
        .filter(|p| p.owner == Owner::Neighbour)
        .map(|p| p.centre());
    let front = front
        .filter(|c| (1.0..2.0).contains(&c.y) && c.x > 1.0)
        .max_by(|a, b| a.z.total_cmp(&b.z))
        .expect("a wall");
    for _ in 0..12 {
        fight.sim.launch(Missile {
            kind: MissileKind::Rock,
            owner: Owner::You,
            at: front + Vec3::Z * 3.0,
            velocity: Vec3::new(0.0, 1.0, -15.0),
        });
        fight.run(1.0);
        if fight.tools.jobs(Owner::Neighbour).next().is_some() {
            break;
        }
    }
    assert!(fight.tools.jobs(Owner::Neighbour).next().is_some());
    let person = &mut fight.people[1];
    person.eye = front + Vec3::Z * 1.5;
    person.intent.act = true;
    fight.run(6.5);
    let nailed = |e: &&Event| {
        matches!(
            e,
            Event::Nailed {
                owner: Owner::Neighbour,
                ..
            }
        )
    };
    assert!(fight.events.iter().filter(nailed).count() > 0);
    let pieces = 0..fight.sim.pieces().len();
    assert!(pieces.filter(|i| fight.sim.piece_patched(*i)).count() > 0);
}
