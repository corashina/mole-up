//! People take things out of their house, carry them and feed them to their machines.

mod common;

use common::{Fight, Houses, THEM, YOU};
use wars_sim::MissileKind;
use wars_tools::{Cargo, Event, Item, Person, Readiness, Refusal, STEP, Tool, Use, Vec3, World};

/// Puts a person in front of the fridge in their house, and lets them look at it.
fn before_fridge(fight: &mut Fight, who: wars_core::Owner) {
    let fridge = fight.sim.furniture_pose(who.index()).translation;
    let person = &mut fight.people[who.index()];
    person.eye = (fridge + Vec3::new(1.6, 0.0, 0.0)).with_y(1.8);
    person.intent.lifts = true;
    fight.look(who, fridge);
    fight.run(STEP);
}

fn press(fight: &mut Fight, who: wars_core::Owner) {
    fight.people[who.index()].intent.act = true;
    fight.run(STEP);
    fight.people[who.index()].intent.act = false;
    fight.run(STEP);
}

fn stand_at(fight: &mut Fight, who: wars_core::Owner, at: Vec3) {
    let person = &mut fight.people[who.index()];
    person.eye = at + Vec3::new(0.0, Person::EYES, 1.6 * who.sign());
    fight.run(STEP);
}

#[test]
fn both_sides_take_carry_and_put_down() {
    for who in [YOU, THEM] {
        let mut fight = Fight::new(&[]);
        before_fridge(&mut fight, who);
        assert!(matches!(fight.tools.offer(who), Some(Use::Take(_))));
        press(&mut fight, who);
        let haul = *fight.tools.hauls(who).expect("it is in the arms");
        assert_eq!(haul.cargo.kilograms(), 90.0);
        assert!((0.5..0.8).contains(&fight.tools.pace(who)));
        assert_eq!(fight.tools.offer(who), Some(Use::PutDown));

        // It goes along, and lies across the arms.
        let garden = Vec3::new(1.0, 0.0, 4.0) * who.sign();
        stand_at(&mut fight, who, garden);
        let haul = *fight.tools.hauls(who).expect("it is in the arms");
        let eye = fight.people[who.index()].eye;
        assert!((0.5..1.5).contains(&haul.at.with_y(0.0).distance(eye.with_y(0.0))));
        let there = fight.sim.furniture_pose(who.index()).translation;
        assert!(there.distance(haul.at) < 0.01);

        press(&mut fight, who);
        assert!(fight.tools.hauls(who).is_none());
        assert_eq!(fight.tools.pace(who), 1.0);
        fight.run(1.5);
        let lies = fight.sim.furniture_pose(who.index()).translation;
        assert!(lies.y < 0.6 && lies.distance(haul.at) < 1.5, "{lies}");
        // And back again from the lawn.
        fight.look(who, lies);
        press(&mut fight, who);
        assert!(fight.tools.hauls(who).is_some());
    }
}

#[test]
fn only_those_who_want_it_take_things() {
    let mut fight = Fight::new(&[]);
    before_fridge(&mut fight, YOU);
    fight.people[0].intent.lifts = false;
    press(&mut fight, YOU);
    assert!(fight.tools.hauls(YOU).is_none());
    let fridge = fight.sim.furniture_pose(0).translation;
    let person = fight.people[0];
    let seen = Houses::of(&fight.sim).ahead(person.eye, person.intent.look(), 2.4);
    assert!(seen.is_some_and(|(_, at)| at.distance(fridge) < 0.01));
}

#[test]
fn full_arms_throw_once_and_nothing_else() {
    let mut fight = Fight::new(&[]);
    before_fridge(&mut fight, YOU);
    press(&mut fight, YOU);
    stand_at(&mut fight, YOU, Vec3::new(1.0, 0.0, 5.0));
    fight.people[0].intent.yaw = 0.0;
    fight.people[0].intent.pitch = 0.3;
    fight.run(STEP);
    let from = fight.sim.furniture_pose(0).translation;
    // The button stays down for longer than a rock needs.
    fight.fire(YOU, 1.0);
    assert_eq!(fight.launched, 1, "no rock comes after it");
    fight.run(2.0);
    let there = fight.sim.furniture_pose(0).translation;
    assert!(
        (1.0..5.0).contains(&(from.z - there.z)),
        "{from} to {there}"
    );
    fight.fire(YOU, 0.5);
    assert_eq!(fight.launched, 2, "now it is a rock");
}

#[test]
fn whoever_falls_over_drops_it() {
    let mut fight = Fight::new(&[]);
    before_fridge(&mut fight, YOU);
    press(&mut fight, YOU);
    fight.sim.knock_over(YOU, Vec3::ZERO);
    fight.run(1.0);
    assert!(fight.tools.hauls(YOU).is_none());
    assert!(fight.sim.furniture_usable(0));
}

/// Takes the fridge and puts it into a machine.
fn feed(fight: &mut Fight, item: Item) {
    before_fridge(fight, YOU);
    press(fight, YOU);
    let at = match fight.tools.body(YOU, item) {
        Some(body) => body.at,
        None => fight.tools.catapult(YOU).at,
    };
    stand_at(fight, YOU, at);
}

#[test]
fn the_catapult_shoots_a_fridge_before_its_stones() {
    let mut fight = Fight::new(&[Item::Catapult]);
    let wall = Vec3::new(0.0, 5.0, -10.0);
    fight.tools.fix_target(THEM, Some(wall));
    feed(&mut fight, Item::Catapult);
    assert_eq!(fight.tools.offer(YOU), Some(Use::Put(Item::Catapult)));
    press(&mut fight, YOU);
    assert!(fight.tools.hauls(YOU).is_none());
    assert_eq!(fight.tools.ammo(YOU, Item::Catapult), Some([1, 4]));
    fight.run(6.0);
    let kinds: Vec<_> = fight.hits.iter().map(|hit| hit.0).collect();
    let fridge = |kind: &MissileKind| matches!(kind, MissileKind::Furniture(_));
    assert!(kinds.iter().any(fridge), "{kinds:?}");
    assert!(fight.sim.damage_share(THEM) > 0.004);
    let rests = fight.sim.furniture_pose(0).translation;
    assert!(rests.z < -4.0, "{rests}");
    assert_eq!(fight.tools.ammo(YOU, Item::Catapult), Some([0, 4]));
}

#[test]
fn a_broken_machine_drops_what_lay_in_it() {
    for item in [Item::Catapult, Item::Slingshot] {
        let mut fight = Fight::new(&[item]);
        feed(&mut fight, item);
        press(&mut fight, YOU);
        assert_eq!(fight.tools.waiting(YOU, item).count(), 1, "{item:?}");
        let at = fight.sim.furniture_pose(0).translation;
        assert!(at.y > 0.8, "{item:?} holds it at {at}");
        let middle = match fight.tools.body(YOU, item) {
            Some(body) => body.middle(),
            None => fight.tools.catapult(YOU).middle(),
        };
        while fight.tools.readiness(YOU, item) != Readiness::Broken {
            fight.tools.hit(wars_tools::Load::Stone, middle);
        }
        fight.run(1.5);
        assert_eq!(fight.tools.waiting(YOU, item).count(), 0);
        let at = fight.sim.furniture_pose(0).translation;
        assert!(at.y < 0.7, "{item:?} dropped it at {at}");
        assert!(fight.sim.furniture_usable(0));
    }
}

#[test]
fn a_fridge_is_too_big_for_the_cannon() {
    let mut fight = Fight::new(&[Item::Cannon]);
    feed(&mut fight, Item::Cannon);
    assert_eq!(fight.tools.offer(YOU), Some(Use::PutDown));
    press(&mut fight, YOU);
    assert_eq!(fight.refused, [Refusal::TooBig(Item::Cannon)]);
    assert!(fight.tools.hauls(YOU).is_none());
}

#[test]
fn the_cannon_shoots_small_things() {
    let mut fight = Fight::at(0, &[Item::Cannon]);
    let small = (0..fight.sim.furniture().len()).find(|&i| {
        let (parcel, at) = fight.sim.parcel(i).expect("it is whole");
        at.z > 0.0 && Item::Cannon.takes(parcel) && parcel.kilograms > 10
    });
    let small = small.expect("there is a small thing");
    let at = fight.sim.furniture_pose(small).translation;
    fight
        .tools
        .fix_target(THEM, Some(Vec3::new(0.0, 2.0, -8.0)));
    fight.people[0].intent.lifts = true;
    // From any side that is free.
    for turn in 0..12 {
        let (sin, cos) = (turn as f32 * 0.52).sin_cos();
        fight.people[0].eye = at + Vec3::new(sin * 1.2, 0.5, cos * 1.2);
        fight.look(YOU, at);
        fight.run(STEP);
        let offer = fight.tools.offer(YOU);
        if matches!(offer, Some(Use::Take(one)) if usize::from(one.object) == small) {
            break;
        }
    }
    press(&mut fight, YOU);
    let haul = fight.tools.hauls(YOU).expect("it is in the arms");
    let Cargo::Thing(thing) = haul.cargo else {
        panic!("it is a thing");
    };
    assert_eq!(usize::from(thing.object), small);
    let machine = fight.tools.body(YOU, Item::Cannon).expect("it is there").at;
    stand_at(&mut fight, YOU, machine);
    press(&mut fight, YOU);
    fight.run(4.0);
    assert_eq!(fight.launched, 1, "one thing is one shot");
    let kinds: Vec<_> = fight.hits.iter().map(|hit| hit.0).collect();
    assert!(kinds.contains(&MissileKind::Furniture(thing)), "{kinds:?}");
}

#[test]
fn full_arms_do_not_use_tools() {
    let mut fight = Fight::new(&[Item::Gnomes]);
    before_fridge(&mut fight, YOU);
    fight.people[0].intent.tool = Tool::Item(Item::Gnomes);
    press(&mut fight, YOU);
    assert!(fight.tools.hauls(YOU).is_some());
    fight.fire(YOU, 0.5);
    let gnomes = |event: &Event| matches!(event, Event::Used { .. });
    assert!(!fight.tools.events().iter().any(gnomes));
    assert_eq!(fight.launched, 1, "only the fridge flies");
}

/// Prints what one shot of the catapult does to three houses, with a stone and with things:
/// `cargo test --release -p wars_tools --test carry balance -- --ignored --nocapture`
#[test]
#[ignore = "prints the balance"]
fn balance() {
    let names = [
        "a stone",
        "television",
        "armchair",
        "sofa",
        "fridge",
        "bathtub",
        "kitchen counter",
    ];
    std::thread::scope(|scope| {
        for name in names {
            scope.spawn(move || {
                let mut shares = [0.0; 3];
                let mut broken = 0;
                for (share, level) in shares.iter_mut().zip([0, 3, 7]) {
                    for x in [-3.0, -1.0, 1.0, 3.0] {
                        let mut fight = Fight::at(level, &[Item::Catapult]);
                        fight.tools.fix_target(THEM, Some(Vec3::new(x, 5.0, -10.0)));
                        let thing = fight.sim.furniture().position(|one| one.name == name);
                        if let Some(thing) = thing {
                            fight.serve(thing);
                        } else {
                            fight.tools.make_ready(YOU, Item::Catapult);
                        }
                        fight.run(12.0);
                        *share += fight.sim.damage_share(THEM) / 4.0;
                        broken += usize::from(thing.is_some_and(|i| fight.sim.furniture_broken(i)));
                    }
                }
                let [shed, bungalow, farm] = shares.map(|share| share * 100.0);
                println!("{name:16} shed {shed:.2}%  bungalow {bungalow:.2}%  farmhouse {farm:.2}%  broke {broken} of 12");
            });
        }
    });
}
