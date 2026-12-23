//! Plays parts of a fight with real houses and tools, and checks what the player would hear.

use mole_audio::{Command, Director, Sound, Voice};
use mole_audio_events::{SoundLink, ear};
use mole_core::Owner;
use mole_rival::Event as Did;
use mole_sim::{Missile, MissileKind, STEP, Sim, Vector};
use mole_tools::{Aim, Intent, Load, Order, Person, Tool, Tools, Weapon, World, Yard, aim::aim};

const CATAPULT: Vector = Vector::new(-4.0, 0.0, 4.5);
const LANDINGS: [Sound; 7] = [
    Sound::WoodHit,
    Sound::Brick,
    Sound::Stone,
    Sound::Concrete,
    Sound::Glass,
    Sound::Metal,
    Sound::RoofTile,
];

struct Houses<'a>(&'a Sim);

impl World for Houses<'_> {
    fn ray(&self, from: Vector, to: Vector) -> Option<Vector> {
        let way = to - from;
        let reach = way.length();
        (reach > 0.0)
            .then(|| self.0.look_at(from, way / reach, reach))?
            .map(|seen| seen.at)
    }
}

struct Fight {
    sim: Sim,
    tools: Tools,
    people: [Person; 2],
    link: SoundLink,
    director: Director,
    walk: mole_sim::Intent,
    did: Vec<Did>,
    steps: u32,
    plays: Vec<(f64, Sound, Voice)>,
    /// Each time a loop starts or is stopped, and which one.
    loops: Vec<(f64, Option<Sound>)>,
    rumble: f32,
    collapsing: bool,
}

impl Fight {
    fn new(house: usize) -> Self {
        let campaign = mole_levels::campaign().unwrap();
        let sim = Sim::new([&campaign.houses[house]; 2], &campaign.rules);
        let turned = |p: Vector| Vector::new(-p.x, p.y, -p.z);
        let yards = Owner::BOTH.map(|owner| Yard {
            catapult: CATAPULT * owner.sign(),
            planks: (CATAPULT + Vector::X * 9.0) * owner.sign(),
            ..Yard::new(owner)
        });
        let person = |eye| Person {
            eye,
            coins: 1000,
            ..Person::default()
        };
        let eye = CATAPULT + Vector::new(0.8, 1.6, 0.8);
        Self {
            link: SoundLink::new(&sim, campaign.rules.win_share),
            sim,
            tools: Tools::new(yards, 3),
            people: [person(eye), person(turned(eye))],
            director: Director::new(1),
            walk: mole_sim::Intent::default(),
            did: Vec::new(),
            steps: 0,
            plays: Vec::new(),
            loops: Vec::new(),
            rumble: 0.0,
            collapsing: false,
        }
    }

    fn now(&self) -> f64 {
        f64::from(self.steps) * f64::from(STEP)
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round().max(1.0) as u32 {
            self.step();
        }
    }

    fn step(&mut self) {
        self.steps += 1;
        self.tools.step(&self.people, &[], &Houses(&self.sim));
        for order in self.tools.orders() {
            if let Order::Launch {
                load,
                owner,
                at,
                velocity,
            } = *order
            {
                let kind = match load {
                    Load::Rock => MissileKind::Rock,
                    Load::Stone => MissileKind::Stone,
                    Load::Piano => MissileKind::Piano,
                    Load::Bathtub => MissileKind::Bathtub,
                    Load::Potato => MissileKind::Potato,
                    Load::TennisBall => MissileKind::TennisBall,
                    Load::Furniture(parcel) => MissileKind::Furniture(parcel),
                };
                self.sim.launch(Missile {
                    kind,
                    owner,
                    at,
                    velocity,
                });
            }
        }
        self.sim.step(&self.walk);
        let feet = self.people[1].eye.with_y(0.0);
        self.link.step(
            &self.sim,
            &self.tools,
            &self.did,
            feet.into(),
            &mut self.director,
        );
        self.did.clear();
        let scene = self.link.scene(&self.sim);
        self.collapsing |= scene.collapsing;
        let ear = ear(self.sim.person().eye(), 0.0);
        let (now, mut commands) = (self.now(), Vec::new());
        self.director.update(now, STEP, &ear, &scene, &mut commands);
        for command in commands {
            match command {
                Command::Play {
                    sound,
                    start,
                    voice,
                    ..
                } => self.plays.push((start, sound, voice)),
                Command::Loop {
                    sound: Sound::Rumble,
                    voice,
                    ..
                } => self.rumble = voice.gain,
                Command::Loop { sound, .. } => self.loops.push((now, Some(sound))),
                Command::LoopStop { .. } => {
                    self.rumble = 0.0;
                    self.loops.push((now, None));
                }
                _ => {}
            }
        }
    }

    fn first(&self, wanted: Sound) -> Option<f64> {
        self.plays
            .iter()
            .find(|(_, s, _)| *s == wanted)
            .map(|p| p.0)
    }

    fn count(&self, wanted: &[Sound], from: f64, to: f64) -> usize {
        self.plays
            .iter()
            .filter(|(t, s, _)| (from..to).contains(t) && wanted.contains(s))
            .count()
    }

    fn shoot(&mut self, who: Owner, target: Vector) {
        self.people[who.index()].intent.act = true;
        self.run(STEP);
        let muzzle = self.tools.catapult(who).muzzle();
        let Aim { yaw, hold, .. } = aim(Weapon::Catapult, muzzle, target).expect("in reach");
        self.people[who.index()].intent = Intent {
            yaw,
            fire: true,
            ..Intent::default()
        };
        self.run(hold);
        self.people[who.index()].intent.fire = false;
        self.run(STEP);
    }

    fn call(&mut self, who: Owner, target: Vector) {
        let eye = Vector::new(0.0, 14.0, 2.0 * who.sign());
        let Aim { yaw, pitch, .. } = aim(Weapon::Phone, eye, target).expect("always");
        let caller = &mut self.people[who.index()];
        caller.eye = eye;
        caller.intent = Intent {
            yaw,
            pitch,
            tool: Tool::PLANE,
            fire: true,
            ..Intent::default()
        };
        self.run(STEP);
        self.people[who.index()].intent.fire = false;
    }
}

/// The middle of a house, `up` metres above the lawn.
fn middle(sim: &Sim, owner: Owner, up: f32) -> Vector {
    let all = sim.pieces().iter().filter(|p| p.owner == owner);
    let (sum, n) = all.fold((Vector::ZERO, 0.0), |(s, n), p| (s + p.centre(), n + 1.0));
    (sum / n).with_y(up)
}

#[test]
fn in_a_quiet_garden_only_the_neighbour_says_hello() {
    let mut fight = Fight::new(0);
    fight.link.person = mole_audio::Person::Farmer;
    fight.run(5.0);
    let heard: Vec<Sound> = fight.plays.iter().map(|p| p.1).collect();
    assert_eq!(heard, [Sound::OfFarmer]);
    assert_eq!(fight.rumble, 0.0);
}

#[test]
fn feet_are_heard_on_the_lawn_as_long_as_they_walk() {
    let mut fight = Fight::new(0);
    fight.walk.right = 1.0;
    fight.run(2.0);
    let steps = fight.count(&[Sound::StepGrass, Sound::StepFloor], 0.0, 9.0);
    assert!((3..=8).contains(&steps), "{steps} steps in 2 seconds");
    fight.walk.right = 0.0;
    fight.run(0.5);
    let before = fight.plays.len();
    fight.run(1.0);
    assert_eq!(fight.plays.len(), before);
}

#[test]
fn a_rock_is_thrown_then_hits_the_wall_and_the_neighbour_complains() {
    let mut fight = Fight::new(0);
    let target = middle(&fight.sim, Owner::Neighbour, 1.2);
    let from = Vector::new(target.x, 1.6, 2.0);
    let way = (target - from).normalize();
    fight.sim.launch(Missile {
        kind: MissileKind::Rock,
        owner: Owner::You,
        at: from,
        velocity: way * 18.0 + Vector::Y * 2.0,
    });
    fight.run(2.0);
    let (thrown, angry) = (
        fight.first(Sound::Throw),
        fight.first(Sound::NeighbourAngry),
    );
    let hit = fight.first(Sound::RockWall).or(fight.first(Sound::Glass));
    assert!(thrown.is_some() && thrown < hit && hit < angry);
    assert_eq!(fight.count(&[Sound::NeighbourAngry], 0.0, 9.0), 1);
}

#[test]
fn the_neighbours_catapult_is_a_shout_a_shot_a_whistle_and_a_bang() {
    let mut fight = Fight::new(0);
    let target = middle(&fight.sim, Owner::You, 1.0);
    fight.shoot(Owner::Neighbour, target);
    let threat = fight.tools.threats(Owner::You).next().expect("on its way");
    let lands = fight.now() + f64::from(threat.left);
    fight.run(threat.left + 0.5);
    let shout = fight.first(Sound::NeighbourCatapult).expect("a shout");
    let shot = fight.first(Sound::CatapultFire).expect("a shot");
    let whistle = fight.first(Sound::Whistle).expect("a whistle");
    let bang = fight.first(Sound::Boulder).expect("a bang");
    assert!(shout < shot && shot <= whistle && whistle < bang);
    assert!(bang - shout >= 2.0, "{} s of warning", bang - shout);
    assert!((bang - lands).abs() < 0.2, "{bang} is not {lands}");
    // The winch turns until the shot, and never longer.
    let winch = |l: &&(f64, Option<Sound>)| l.1 == Some(Sound::Winch);
    assert!(fight.loops.iter().find(winch).is_some_and(|l| l.0 < shot));
    assert!(fight.loops.iter().any(|l| l.1.is_none()));
}

#[test]
fn my_own_catapult_does_not_make_the_neighbour_shout() {
    let mut fight = Fight::new(0);
    let target = middle(&fight.sim, Owner::Neighbour, 1.0);
    fight.shoot(Owner::You, target);
    fight.run(5.0);
    assert!(fight.first(Sound::CatapultFire).is_some());
    assert!(fight.first(Sound::Boulder).is_some());
    assert_eq!(fight.first(Sound::NeighbourCatapult), None);
    assert!(fight.first(Sound::CatapultReady).is_none());
    fight.run(6.0);
    assert!(fight.first(Sound::CatapultReady).is_some());
}

#[test]
fn a_plane_is_announced_comes_drops_and_leaves() {
    let mut fight = Fight::new(0);
    let target = middle(&fight.sim, Owner::You, 3.0);
    fight.call(Owner::Neighbour, target);
    let call = fight.now();
    fight.run(20.0);
    assert_eq!(
        fight.count(&[Sound::NeighbourPlane], call - 0.1, call + 0.1),
        1
    );
    let whistle = fight.first(Sound::Whistle).expect("a whistle");
    let bang = fight
        .first(Sound::Piano)
        .or(fight.first(Sound::Bathtub))
        .expect("a landing");
    assert!(whistle < bang);
    let plane = |l: &&(f64, Option<Sound>)| l.1 == Some(Sound::Plane);
    let heard = fight.loops.iter().find(plane).expect("a plane").0;
    assert!(bang - heard >= 4.0, "heard {} s before", bang - heard);
    let last = fight.loops.iter().rfind(plane).unwrap().0;
    assert!(fight.loops.iter().any(|l| l.0 > last && l.1.is_none()));
    // Pressing the button again while it flies does nothing, and says so.
    assert_eq!(fight.first(Sound::UiDenied), None);
    fight.call(Owner::You, middle(&fight.sim, Owner::Neighbour, 3.0));
    fight.run(0.2);
    fight.call(Owner::You, middle(&fight.sim, Owner::Neighbour, 3.0));
    assert!(fight.first(Sound::UiDenied).is_some());
}

#[test]
fn the_neighbour_is_heard_at_every_mood() {
    for (did, wanted) in [
        (Did::Startled, Sound::NeighbourStartled),
        (Did::Hides, Sound::NeighbourGrumble),
        (Did::Gloats, Sound::OfPensioner),
        (Did::Footstep { strength: 1.0 }, Sound::StepGrass),
    ] {
        let mut fight = Fight::new(0);
        fight.did.push(did);
        fight.run(0.1);
        assert!(fight.first(wanted).is_some(), "{did:?}");
    }
    // Every second dance comes with a laugh instead of their own line.
    let mut fight = Fight::new(0);
    for _ in 0..2 {
        fight.did.push(Did::Gloats);
        fight.run(4.0);
    }
    assert!(fight.first(Sound::NeighbourLaugh).is_some());
}

#[test]
fn a_house_that_loses_its_ground_creaks_falls_and_goes_quiet() {
    let mut fight = Fight::new(0);
    let mut feet: Vec<Vector> = fight.sim.footings(Owner::Neighbour).collect();
    feet.sort_by(|a, b| b.x.total_cmp(&a.x));
    let (east, west) = (feet[0].x, feet[feet.len() - 1].x);
    fight.run(1.0);
    let mut fell = None;
    // The last rooms creak for four seconds after the last footing has gone, and then they fall.
    for step in 0..35 * 60 {
        let reach = west - 0.1 + (step as f32 * STEP * 0.6).min(east - west + 0.2);
        while feet.last().is_some_and(|f| f.x <= reach) {
            let at = feet.pop().unwrap() - Vector::Y * 0.7;
            for _ in 0..3 {
                fight.sim.dig_at(at, 1.0);
            }
        }
        fight.step();
        if fell.is_none() && fight.count(&[Sound::RoomFalls, Sound::CollapseBig], 0.0, 99.0) > 0 {
            fell = Some(fight.now());
        }
    }
    let (fell, end) = (fell.expect("it has to fall"), fight.now());
    let creaks = [
        Sound::CreakSoft,
        Sound::CreakLoud,
        Sound::CreakUrgent,
        Sound::Groan,
    ];
    assert!(fight.count(&creaks, 0.0, fell) >= 1, "no warning");
    assert!(fight.collapsing, "the last house deserves its music");
    assert!(fight.first(Sound::NeighbourDespair).is_some());
    let falls = fight.count(
        &[Sound::CollapseBig, Sound::CollapseSmall, Sound::RoomFalls],
        0.0,
        end,
    );
    assert!(falls < 14, "{falls} crashes for one house");
    let landings = fight.count(&LANDINGS, fell, fell + 8.0);
    assert!((15..260).contains(&landings), "{landings} landings");
    let quiet = (1..=8)
        .map(|back| end - f64::from(back))
        .filter(|&t| fight.count(&LANDINGS, t, t + 1.0) == 0)
        .count();
    assert!(quiet >= 5, "only {quiet} of the last 8 seconds are quiet");
    assert!(fight.rumble < 0.1, "still rumbling at {}", fight.rumble);
}
