//! Plays with the tools on a lawn with two boxes for houses.

use std::f32::consts::PI;

use mole_core::{GRAVITY, Owner};
use mole_tools::{
    Aim, CALL_PRICE, Catapult, CatapultState, Event, Intent, Job, JobKind, Load, MOST_PLANKS,
    Order, Person, Refusal, STEP, ThreatKind, Tool, Tools, Use, Vec3, Weapon, World, Yard,
    aim::{self, aim},
};

/// Two boxes of 10 x 8 m, 6 m high and 16 m apart.
struct Lawn;

impl World for Lawn {
    fn ray(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let way = to - from;
        let mut first = f32::INFINITY;
        if from.y > 0.0 && to.y <= 0.0 {
            first = from.y / (from.y - to.y);
        }
        for side in [-1.0, 1.0] {
            let middle = Vec3::new(0.0, 3.0, 12.0 * side);
            let half = Vec3::new(5.0, 3.0, 4.0);
            let (mut enter, mut leave) = (0.0_f32, 1.0_f32);
            for i in 0..3 {
                let pair = [-1.0, 1.0].map(|s| (middle[i] + s * half[i] - from[i]) / way[i]);
                enter = enter.max(pair[0].min(pair[1]));
                leave = leave.min(pair[0].max(pair[1]));
            }
            if enter <= leave {
                first = first.min(enter);
            }
        }
        (first <= 1.0).then(|| from + way * first)
    }
}

const YARD: Yard = Yard {
    catapult: Vec3::new(-3.0, 0.0, 5.0),
    planks: Vec3::new(4.0, 0.0, 7.0),
};

/// A fight in which the neighbour stands still, unless a test moves them.
struct Fight {
    tools: Tools,
    people: [Person; 2],
    jobs: Vec<Job>,
    events: Vec<Event>,
    orders: Vec<Order>,
}

impl Fight {
    fn new() -> Self {
        let turned = |p: Vec3| Vec3::new(-p.x, p.y, -p.z);
        let theirs = Yard {
            catapult: turned(YARD.catapult),
            planks: turned(YARD.planks),
        };
        let person = |z| Person {
            eye: Vec3::new(0.0, 1.6, z),
            coins: 500,
            ..Person::default()
        };
        Self {
            tools: Tools::new([YARD, theirs], 7),
            people: [person(4.0), person(-4.0)],
            jobs: Vec::new(),
            events: Vec::new(),
            orders: Vec::new(),
        }
    }

    fn you(&mut self) -> &mut Person {
        &mut self.people[0]
    }

    fn want(&mut self) -> &mut Intent {
        &mut self.you().intent
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round().max(1.0) as u32 {
            self.tools.step(&self.people, &self.jobs, &Lawn);
            self.events.extend(self.tools.events());
            self.orders.extend(self.tools.orders());
        }
    }

    fn take_catapult(&mut self) {
        self.you().eye = YARD.catapult + Vec3::new(0.8, 1.6, 0.8);
        self.press();
        assert!(self.tools.on_catapult(Owner::You));
    }

    /// Presses the use key once.
    fn press(&mut self) {
        self.want().act = true;
        self.run(STEP);
        self.want().act = false;
        self.run(STEP);
    }

    fn shoot(&mut self, aim: Aim) {
        let want = self.want();
        (want.yaw, want.pitch, want.fire) = (aim.yaw, aim.pitch, true);
        self.run(aim.hold);
        self.want().fire = false;
        self.run(STEP);
    }

    fn refusals(&self) -> Vec<Refusal> {
        let why = |e: &Event| match e {
            Event::Refused { why, .. } => Some(*why),
            _ => None,
        };
        self.events.iter().filter_map(why).collect()
    }

    fn launched(&self, what: Load) -> Option<(Vec3, Vec3)> {
        self.orders.iter().find_map(|o| match o {
            Order::Launch {
                load, at, velocity, ..
            } if *load == what => Some((*at, *velocity)),
            _ => None,
        })
    }
}

#[test]
fn an_aimed_catapult_hits_roof_wall_and_garden() {
    let muzzle = Fight::new().tools.catapult(Owner::You).muzzle();
    for target in [
        Vec3::new(2.0, 6.0, -13.0),
        Vec3::new(0.0, 3.0, -8.0),
        Vec3::new(4.0, 0.0, -4.0),
        Vec3::new(-4.0, 6.0, -15.5),
    ] {
        let mut fight = Fight::new();
        fight.take_catapult();
        fight.shoot(aim(Weapon::Catapult, muzzle, target).expect("in reach"));
        let warned = fight.tools.threats(Owner::Neighbour).next().expect("warns");
        fight.run(Catapult::WIND_UP);
        let (from, velocity) = fight.launched(Load::Stone).expect("a stone flies");
        let landed = aim::landing(&Lawn, from, velocity);
        assert!(landed.at.distance(target) < 0.6, "{landed:?} at {target}");
        // The stone is thick, so its edge touches a little earlier.
        assert!(warned.at.distance(landed.at) < 0.6);
    }
}

#[test]
fn even_the_weakest_shot_clears_the_fence_and_warns_for_two_seconds() {
    let mut fight = Fight::new();
    fight.take_catapult();
    fight.shoot(Aim {
        yaw: 0.0,
        pitch: 0.0,
        hold: 0.0,
    });
    let threat = fight.tools.threats(Owner::Neighbour).next().expect("warns");
    assert_eq!(threat.kind, ThreatKind::Catapult);
    assert!(threat.left >= 2.0, "{threat:?}");
    assert_eq!(fight.tools.threats(Owner::You).count(), 0);
    fight.run(threat.left);
    assert_eq!(fight.tools.threats(Owner::Neighbour).count(), 0);
}

#[test]
fn full_power_reaches_the_far_side_of_the_other_roof() {
    let muzzle = Fight::new().tools.catapult(Owner::You).muzzle();
    assert!(aim(Weapon::Catapult, muzzle, Vec3::new(4.0, 8.0, -15.0)).is_some());
    assert!(aim(Weapon::Catapult, muzzle, Vec3::new(0.0, 0.0, -40.0)).is_none());
    assert!(aim(Weapon::Catapult, muzzle, Vec3::new(-3.0, 0.0, 3.0)).is_none());
}

#[test]
fn the_catapult_needs_eight_seconds_to_load() {
    let mut fight = Fight::new();
    fight.take_catapult();
    let aim = Aim {
        yaw: 0.3,
        pitch: 0.0,
        hold: 0.5,
    };
    fight.shoot(aim);
    fight.run(Catapult::WIND_UP);
    fight.shoot(aim);
    assert_eq!(fight.refusals(), [Refusal::Loading]);
    let wait = fight.tools.catapult(Owner::You).wait();
    assert!((0.9..1.0).contains(&wait), "{wait}");
    fight.run(Catapult::LOAD);
    assert_eq!(fight.tools.catapult(Owner::You).state, CatapultState::Ready);
    let stones = |f: &Fight| {
        let stone = |o: &&Order| {
            matches!(
                o,
                Order::Launch {
                    load: Load::Stone,
                    ..
                }
            )
        };
        f.orders.iter().filter(stone).count()
    };
    assert_eq!(stones(&fight), 1);
    fight.shoot(aim);
    fight.run(Catapult::WIND_UP);
    assert_eq!(stones(&fight), 2);
}

#[test]
fn walking_away_or_falling_over_lets_go_without_a_shot() {
    for fall in [false, true] {
        let mut fight = Fight::new();
        fight.take_catapult();
        fight.want().fire = true;
        fight.run(0.5);
        assert!(fight.tools.power(Owner::You).expect("fills") > 0.3);
        fight.you().down = fall;
        if !fall {
            fight.you().eye.x += 5.0;
        }
        fight.run(0.1);
        fight.want().fire = false;
        fight.run(2.0);
        assert!(!fight.tools.on_catapult(Owner::You));
        assert_eq!(fight.tools.catapult(Owner::You).power, 0.0);
        assert_eq!(fight.launched(Load::Stone), None);
    }
}

#[test]
fn a_broken_catapult_loses_its_shot_and_can_be_repaired() {
    let mut fight = Fight::new();
    fight.take_catapult();
    fight.shoot(Aim {
        yaw: 0.0,
        pitch: 0.0,
        hold: 0.5,
    });
    let place = YARD.catapult + Vec3::X * 0.5;
    fight.tools.hit(Load::Rock, place);
    assert!(
        fight.tools.on_catapult(Owner::You),
        "one rock is not enough"
    );
    fight.tools.hit(Load::Stone, place);
    assert_eq!(
        fight.tools.catapult(Owner::You).state,
        CatapultState::Broken
    );
    assert_eq!(fight.tools.threats(Owner::Neighbour).count(), 0);
    let neighbours = fight.tools.catapult(Owner::Neighbour);
    assert_eq!(neighbours.health, Catapult::HEALTH);
    fight.run(2.0);
    assert_eq!(fight.launched(Load::Stone), None);

    assert_eq!(fight.tools.jobs(Owner::You).count(), 1);
    fight.want().act = true;
    fight.run(3.9);
    assert!(fight.tools.work(Owner::You).expect("busy") > 0.9);
    fight.run(0.2);
    fight.want().act = false;
    fight.run(Catapult::LOAD);
    assert_eq!(fight.tools.catapult(Owner::You).state, CatapultState::Ready);
    assert_eq!(fight.tools.jobs(Owner::You).count(), 0);
}

#[test]
fn a_called_plane_comes_after_ten_seconds_and_hits_the_mark() {
    let mut fight = Fight::new();
    let roof = Vec3::new(1.0, 6.0, -8.5);
    // From further back, where the roof is in sight.
    fight.you().eye = Vec3::new(1.0, 9.0, 7.0);
    let eye = fight.people[0].eye;
    let look = aim(Weapon::Phone, eye, roof).expect("always");
    let want = fight.want();
    (want.tool, want.yaw, want.pitch) = (Tool::Phone, look.yaw, look.pitch);
    fight.run(STEP);
    assert!(fight.tools.can_mark(Owner::You));
    fight.want().fire = true;
    fight.run(STEP);
    let pay = Order::Pay {
        owner: Owner::You,
        coins: CALL_PRICE,
    };
    assert_eq!(fight.orders, [pay]);
    fight.want().fire = false;
    fight.run(4.0);
    assert_eq!(fight.tools.threats(Owner::Neighbour).count(), 0);
    fight.run(3.0);
    let threat = fight.tools.threats(Owner::Neighbour).next().expect("heard");
    assert_eq!(threat.kind, ThreatKind::Plane);
    assert!((4.0..5.0).contains(&threat.left), "{threat:?}");
    assert!(threat.at.distance(roof) < 0.1);
    fight.run(3.1);
    let (load, at) = fight
        .orders
        .iter()
        .find_map(|o| match o {
            Order::Launch { load, at, .. } => Some((*load, *at)),
            _ => None,
        })
        .expect("it drops something");
    assert!(matches!(load, Load::Piano | Load::Bathtub));
    let landing = aim::landing(&Lawn, at, Vec3::ZERO);
    assert!(landing.at.distance(roof) < 0.1);
    fight.run(5.0);
    assert!(fight.tools.plane(Owner::You).is_none());
}

#[test]
fn a_call_can_be_refused() {
    let mut fight = Fight::new();
    fight.want().tool = Tool::Phone;
    fight.want().pitch = 1.0;
    let call = |fight: &mut Fight| {
        fight.want().fire = true;
        fight.run(STEP);
        fight.want().fire = false;
        fight.run(STEP);
    };
    call(&mut fight);
    // The own house is behind.
    (fight.want().pitch, fight.want().yaw) = (0.0, PI);
    call(&mut fight);
    fight.want().yaw = 0.0;
    fight.you().coins = CALL_PRICE - 1;
    call(&mut fight);
    fight.you().coins = CALL_PRICE;
    call(&mut fight);
    call(&mut fight);
    assert_eq!(
        fight.refusals(),
        [
            Refusal::NothingToMark,
            Refusal::NothingToMark,
            Refusal::TooFewCoins,
            Refusal::PlaneOnItsWay
        ]
    );
    assert_eq!(fight.orders.len(), 1);
}

fn job(kind: JobKind, id: u32, at: Vec3) -> Job {
    Job {
        id,
        owner: Owner::You,
        kind,
        at,
        out: Vec3::NEG_Z,
    }
}

#[test]
fn planks_close_holes_until_none_are_left() {
    let mut fight = Fight::new();
    let hole = Vec3::new(0.0, 1.5, 8.0);
    fight.you().eye = Vec3::new(0.0, 1.6, 6.0);
    fight.want().yaw = PI;
    fight.want().act = true;
    for id in 0..5 {
        fight.jobs = vec![job(JobKind::Hole, id, hole)];
        fight.run(2.0);
    }
    let patched: Vec<u32> = fight
        .orders
        .iter()
        .filter_map(|o| match o {
            Order::Patch { job, .. } => Some(*job),
            _ => None,
        })
        .collect();
    assert_eq!(patched, [0, 1, 2]);
    assert_eq!(fight.tools.planks(Owner::You), 0);
    fight.want().act = false;
    fight.run(STEP);
    fight.press();
    assert_eq!(fight.refusals(), [Refusal::NoPlanks]);
    fight.you().eye = YARD.planks + Vec3::Y * 1.6;
    fight.jobs.clear();
    fight.press();
    assert_eq!(fight.tools.planks(Owner::You), MOST_PLANKS);
}

#[test]
fn taking_the_phone_lets_go_of_the_catapult() {
    let mut fight = Fight::new();
    fight.you().eye = YARD.catapult + Vec3::new(0.0, 1.6, 1.5);
    fight.press();
    assert!(fight.tools.on_catapult(Owner::You));
    let eye = fight.people[0].eye;
    let aim = aim(Weapon::Phone, eye, Vec3::new(0.0, 4.0, -8.0)).expect("in sight");
    (fight.want().yaw, fight.want().pitch) = (aim.yaw, aim.pitch);
    fight.want().tool = Tool::Phone;
    fight.run(STEP);
    assert!(!fight.tools.on_catapult(Owner::You));
    fight.want().fire = true;
    fight.run(STEP);
    assert!(fight.tools.plane(Owner::You).is_some());
}

#[test]
fn a_hole_behind_your_back_does_not_get_in_the_way() {
    let mut fight = Fight::new();
    fight.you().eye = YARD.catapult + Vec3::new(0.0, 1.6, 1.5);
    let hole = fight.people[0].eye + Vec3::Z;
    fight.jobs = vec![job(JobKind::Hole, 1, hole)];
    fight.run(STEP);
    assert_eq!(fight.tools.offer(Owner::You), Some(Use::TakeHold));
    fight.want().yaw = PI;
    fight.run(STEP);
    assert!(matches!(
        fight.tools.offer(Owner::You),
        Some(Use::Repair(_))
    ));
}

#[test]
fn a_cracking_room_comes_before_a_closer_hole() {
    let mut fight = Fight::new();
    let eye = fight.people[0].eye;
    fight.jobs = vec![
        job(JobKind::Hole, 1, eye + Vec3::Z),
        job(JobKind::Cracking, 1, eye + Vec3::Z * 3.0),
    ];
    fight.want().act = true;
    fight.run(0.5);
    assert!(matches!(
        fight.tools.offer(Owner::You),
        Some(Use::Repair(j)) if j.kind == JobKind::Cracking
    ));
    fight.run(0.9);
    assert_eq!(fight.orders, []);
    fight.run(0.2);
    let prop = Order::Prop {
        owner: Owner::You,
        job: 1,
    };
    assert_eq!(fight.orders, [prop]);
}

#[test]
fn letting_go_of_the_key_starts_a_repair_again() {
    let mut fight = Fight::new();
    fight.jobs = vec![job(JobKind::Hole, 1, Vec3::new(0.0, 1.5, 6.0))];
    for _ in 0..4 {
        fight.want().act = true;
        fight.run(1.5);
        fight.want().act = false;
        fight.run(STEP);
    }
    assert_eq!(fight.orders, []);
}

#[test]
fn a_closer_hole_does_not_interrupt_a_repair() {
    let mut fight = Fight::new();
    fight.want().yaw = PI;
    fight.want().act = true;
    let eye = fight.people[0].eye;
    fight.jobs = vec![job(JobKind::Hole, 1, eye + Vec3::Z * 2.0)];
    fight.run(1.0);
    fight.jobs.push(job(JobKind::Hole, 2, eye + Vec3::Z));
    fight.run(1.0);
    let patch = Order::Patch {
        owner: Owner::You,
        job: 1,
    };
    assert_eq!(fight.orders, [patch]);
}

#[test]
fn nobody_repairs_the_other_house() {
    let mut fight = Fight::new();
    let other = Job {
        owner: Owner::Neighbour,
        ..job(JobKind::Hole, 1, Vec3::new(0.0, 1.5, 3.0))
    };
    fight.jobs = vec![other];
    fight.want().act = true;
    fight.run(3.0);
    assert_eq!(fight.orders, []);
}

#[test]
fn rocks_fly_farther_the_longer_the_button_is_held() {
    let mut reach = Vec::new();
    for hold in [0.0, 0.4, 0.9, 3.0] {
        let mut fight = Fight::new();
        fight.shoot(Aim {
            yaw: 0.0,
            pitch: 0.7,
            hold,
        });
        let (_, velocity) = fight.launched(Load::Rock).expect("thrown");
        reach.push(velocity.length_squared() / GRAVITY);
    }
    assert!(reach[0] < reach[1] && reach[1] < reach[2], "{reach:?}");
    assert!((reach[2] - reach[3]).abs() < 0.01);
    assert!((20.0..24.0).contains(&reach[3]));
}

#[test]
fn an_aimed_rock_hits() {
    for target in [
        Vec3::new(3.0, 4.0, -8.0),
        Vec3::new(0.5, 1.0, -4.0),
        Vec3::new(-2.0, 0.0, -7.0),
    ] {
        let mut fight = Fight::new();
        let eye = fight.people[0].eye;
        fight.shoot(aim(Weapon::Rocks, eye, target).expect("in reach"));
        let (from, velocity) = fight.launched(Load::Rock).expect("thrown");
        // The closest that the flight comes to the target.
        let near = (0..400)
            .map(|i| i as f32 * 0.005)
            .map(|t| (from + velocity * t - Vec3::Y * GRAVITY * t * t / 2.0).distance(target));
        let near = near.fold(f32::INFINITY, f32::min);
        assert!(near < 0.3, "{near} m from {target}");
    }
}

#[test]
fn both_sides_play_by_the_same_rules() {
    let mut fight = Fight::new();
    let turned = |p: Vec3| Vec3::new(-p.x, p.y, -p.z);
    let eye = YARD.catapult + Vec3::new(0.8, 1.6, 0.8);
    (fight.people[0].eye, fight.people[1].eye) = (eye, turned(eye));
    for step in 0..200 {
        for (person, back) in fight.people.iter_mut().zip([0.0, PI]) {
            person.intent = Intent {
                yaw: back + 0.2,
                act: step == 0,
                fire: (10..60).contains(&step),
                ..Intent::default()
            };
        }
        fight.run(STEP);
    }
    let shots: Vec<(Vec3, Vec3)> = fight
        .orders
        .iter()
        .filter_map(|o| match o {
            Order::Launch { at, velocity, .. } => Some((*at, *velocity)),
            _ => None,
        })
        .collect();
    let [yours, theirs] = shots[..] else {
        panic!("{shots:?}")
    };
    assert!(turned(yours.0).distance(theirs.0) < 1e-4);
    assert!(turned(yours.1).distance(theirs.1) < 1e-4);
}
