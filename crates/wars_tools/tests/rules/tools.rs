//! Plays with the tools on a lawn with two boxes for houses.

use std::f32::consts::PI;

use wars_core::{GRAVITY, Owner};
use wars_tools::{
    Aim, CALL_PRICE, Catapult, CatapultState, Event, Intent, Item, Job, JobKind, Kit, Load,
    MOST_CARRIED, MOST_PLANKS, Order, Person, Readiness, Refusal, STEP, Supply, Tool, Tools, Vec3,
    Weapon, World, Yard,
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

const YOU: Owner = Owner::You;
const CATAPULT: Vec3 = Vec3::new(-3.0, 0.0, 5.0);
const PLANKS: Vec3 = Vec3::new(4.0, 0.0, 7.0);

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
        Self::with(Kit::default(), |_| {})
    }

    fn with(kit: Kit, change: impl Fn(&mut Yard)) -> Self {
        let yards = Owner::BOTH.map(|owner| {
            let mut yard = Yard {
                catapult: CATAPULT * owner.sign(),
                planks: PLANKS * owner.sign(),
                ..Yard::new(owner)
            };
            change(&mut yard);
            yard
        });
        let person = |z| Person {
            eye: Vec3::new(0.0, 1.6, z),
            coins: 500,
            ..Person::default()
        };
        Self {
            tools: Tools::with_kits(yards, [kit; 2], 7),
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

    /// Your catapult has stones, and shoots them at a place.
    fn load_catapult(&mut self, target: Vec3) {
        self.tools.make_ready(Owner::You, Item::Catapult);
        self.tools.fix_target(Owner::Neighbour, Some(target));
    }

    /// Runs until the catapult creaks.
    fn creaks(&mut self) {
        let you = Owner::You;
        for _ in 0..7200 {
            self.run(STEP);
            if matches!(
                self.tools.catapult(you).state,
                CatapultState::WindingUp { .. }
            ) {
                return;
            }
        }
        panic!("it does not shoot");
    }

    /// How many stones have left.
    fn stones(&self) -> usize {
        let stone = |o: &&Order| matches!(o, Order::Launch { load, .. } if *load == Load::Stone);
        self.orders.iter().filter(stone).count()
    }

    /// Lets you walk to a place in a straight line.
    fn walk(&mut self, to: Vec3) {
        let to = to.with_y(1.6);
        while self.people[0].eye.distance(to) > 0.05 {
            let way = to - self.people[0].eye;
            self.you().eye += way.clamp_length_max(4.0 * STEP);
            self.run(STEP);
        }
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
fn the_catapult_shoots_all_over_the_other_house_until_it_is_empty() {
    let mut fight = Fight::new();
    assert_eq!(fight.tools.readiness(YOU, Item::Catapult), Readiness::Empty);
    fight.run(20.0);
    assert_eq!(fight.stones(), 0, "nobody has loaded it");
    let mut places = Vec::new();
    for _ in 0..5 {
        fight.tools.make_ready(YOU, Item::Catapult);
        for _ in 0..Item::Catapult.most_loads() {
            fight.creaks();
            let threat = fight.tools.threats(Owner::Neighbour).next();
            places.push(threat.expect("warns").at);
            fight.run(Catapult::WIND_UP + 0.1);
        }
    }
    assert_eq!(fight.stones(), 20);
    fight.run(Catapult::LOAD + 5.0);
    assert_eq!(fight.stones(), 20);
    assert_eq!(fight.tools.readiness(YOU, Item::Catapult), Readiness::Empty);
    let on_house = |at: &&Vec3| at.x.abs() <= 5.3 && (-16.3..=-7.7).contains(&at.z);
    assert_eq!(places.iter().filter(on_house).count(), 20, "{places:?}");
    let left = places.iter().filter(|at| at.x < 0.0).count();
    let high = places.iter().filter(|at| at.y > 4.0).count();
    assert!((5..=15).contains(&left), "{left} of 20 on the left");
    assert!((5..=18).contains(&high), "{high} of 20 high up");
}

#[test]
fn nobody_carries_more_than_their_arms_can_hold_and_the_garden_fills_again() {
    let mut fight = Fight::new();
    fight.run(1.0);
    for _ in 0..12 {
        let next = fight.tools.lying(YOU).first().map(|one| one.at);
        if let Some(at) = next {
            fight.walk(at);
        }
        fight.run(5.0);
    }
    assert_eq!(fight.tools.carries(YOU, Supply::Stones), MOST_CARRIED);
    assert_eq!(fight.tools.lying(YOU).len(), Supply::Stones.lies());
    // Whoever falls over keeps them.
    fight.you().down = true;
    fight.run(3.0);
    fight.you().down = false;
    assert_eq!(fight.tools.carries(YOU, Supply::Stones), MOST_CARRIED);
}

#[test]
fn a_shield_beside_the_catapult_does_not_keep_stones_out() {
    let mut fight = Fight::with(Kit::new([Item::Catapult, Item::Mattress]), |yard| {
        yard.shields[0] = yard.catapult + Vec3::X;
    });
    while fight.tools.carries(YOU, Supply::Stones) == 0 {
        fight.run(1.0);
        let next = fight.tools.lying(YOU).first().map(|one| one.at);
        fight.walk(next.expect("stones turn up"));
    }
    fight.walk(CATAPULT + Vec3::X);
    fight.press();
    assert_eq!(fight.tools.carries(YOU, Supply::Stones), 0);
    // With empty arms the key takes the shield again.
    fight.press();
    assert_eq!(fight.tools.holds(YOU), Some(Item::Mattress));
}

#[test]
fn a_broken_catapult_loses_its_shot_and_goes_on_after_a_repair() {
    let mut fight = Fight::new();
    fight.load_catapult(Vec3::new(0.0, 3.0, -8.0));
    fight.creaks();
    let place = CATAPULT + Vec3::X * 0.5;
    fight.tools.hit(Load::Rock, place);
    let state = fight.tools.catapult(YOU).state;
    assert_ne!(state, CatapultState::Broken, "one rock is not enough");
    fight.tools.hit(Load::Stone, place);
    let state = fight.tools.catapult(YOU).state;
    assert_eq!(state, CatapultState::Broken);
    assert_eq!(fight.tools.threats(Owner::Neighbour).count(), 0);
    let neighbours = fight.tools.catapult(Owner::Neighbour);
    assert_eq!(neighbours.health, Catapult::HEALTH);
    fight.run(2.0);
    assert_eq!(fight.launched(Load::Stone), None);

    assert_eq!(fight.tools.jobs(YOU).count(), 1);
    fight.you().eye = CATAPULT + Vec3::new(0.8, 1.6, 0.8);
    fight.want().act = true;
    fight.run(3.9);
    assert!(fight.tools.work(YOU).expect("busy") > 0.9);
    fight.run(0.2);
    fight.want().act = false;
    assert_eq!(fight.tools.jobs(YOU).count(), 0);
    // The other stones are still in it.
    fight.run(Catapult::LOAD + Catapult::WIND_UP + 1.0);
    assert_eq!(fight.stones(), 1);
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
    (want.tool, want.yaw, want.pitch) = (Tool::PLANE, look.yaw, look.pitch);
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
    assert_eq!(threat.item, Item::Plane);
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

/// Calls a plane for the neighbour's roof.
fn call_a_plane(fight: &mut Fight) {
    let look = aim(
        Weapon::Phone,
        fight.people[0].eye,
        Vec3::new(1.0, 6.0, -8.5),
    )
    .expect("always");
    let want = fight.want();
    (want.tool, want.yaw, want.pitch) = (Tool::PLANE, look.yaw, look.pitch);
    fight.run(STEP);
    fight.want().fire = true;
    fight.run(STEP);
    fight.want().fire = false;
}

/// Nobody sees a plane that is farther away, in metres.
const OUT_OF_SIGHT: f32 = 300.0;

#[test]
fn a_plane_comes_out_of_the_distance_and_goes_back_into_it() {
    let mut fight = Fight::new();
    fight.you().eye.y = 9.0;
    call_a_plane(&mut fight);
    let place = |fight: &Fight| fight.tools.planes().next().map(|one| one.position(1.0));
    let first = place(&fight).expect("it is on its way");
    let (mut before, mut steps) = (first, 0);
    while let Some(now) = {
        fight.run(STEP);
        place(&fight)
    } {
        let way = now.distance(before);
        assert!((0.2..2.0).contains(&way), "{way} m in step {steps}");
        assert!(now.z < before.z, "it never turns back");
        (before, steps) = (now, steps + 1);
        assert!(steps < 2000, "it never leaves");
    }
    let eye = fight.people[0].eye;
    for end in [first, before] {
        assert!(end.distance(eye) > OUT_OF_SIGHT, "it pops up at {end}");
    }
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
    fight.you().eye = PLANKS + Vec3::Y * 1.6;
    fight.jobs.clear();
    fight.press();
    assert_eq!(fight.tools.planks(Owner::You), MOST_PLANKS);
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
fn both_sides_play_by_the_same_rules() {
    let mut fight = Fight::new();
    let turned = |p: Vec3| Vec3::new(-p.x, p.y, -p.z);
    let target = Vec3::new(1.0, 4.0, -9.0);
    for (who, place) in [(YOU, target), (Owner::Neighbour, turned(target))] {
        fight.tools.make_ready(who, Item::Catapult);
        fight.tools.fix_target(who.other(), Some(place));
    }
    fight.run(8.0);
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
