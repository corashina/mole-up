//! Tools that help their own side, or keep the other one busy.

use crate::common;

use common::{Fight, THEM, YOU};
use wars_tools::{Cooking, Item, Load, Moment, Readiness, Refusal, STEP, Tool, Use, Vec3};

/// You stand on your lawn with one of the tools in the hand and look over the fence.
fn with(item: Item, more: &[Item]) -> Fight {
    let mut fight = Fight::new(&[&[item], more].concat());
    fight.people[0].intent.tool = Tool::Item(item);
    fight.people[0].eye = Vec3::new(1.0, 1.6, 4.0);
    fight.run(STEP);
    fight
}

fn press_key(fight: &mut Fight) {
    fight.people[0].intent.act = true;
    fight.run(STEP);
    fight.people[0].intent.act = false;
    fight.run(STEP);
}

/// Puts the barbecue down and a sausage on it.
fn cooking() -> Fight {
    let mut fight = with(Item::Barbecue, &[]);
    fight.fire(YOU, STEP);
    assert_eq!(fight.tools.offer(YOU), Some(Use::Cook(Cooking::PutOn)));
    press_key(&mut fight);
    assert_eq!(fight.tools.offer(YOU), Some(Use::Cook(Cooking::TakeOff)));
    fight
}

#[test]
fn a_golden_sausage_makes_a_side_quick() {
    let mut fight = cooking();
    fight.run(3.0);
    press_key(&mut fight);
    assert_eq!(fight.refused, [Refusal::Raw], "it goes on cooking");
    while !fight.tools.cue(YOU).expect("it cooks").perfect {
        fight.run(STEP);
    }
    assert!((6.0..6.2).contains(&fight.seconds), "{}", fight.seconds);
    press_key(&mut fight);
    assert!(fight.tools.pace(YOU) > 1.25 && fight.tools.pace(THEM) == 1.0);
    assert!(matches!(
        fight.tools.readiness(YOU, Item::Barbecue),
        Readiness::Waiting(_)
    ));
    fight.run(20.1);
    assert_eq!(fight.tools.pace(YOU), 1.0);
}

#[test]
fn a_burnt_sausage_hides_whoever_stands_there() {
    let mut fight = cooking();
    fight.run(8.1);
    assert_eq!(fight.when(Moment::Spoils).len(), 1);
    assert!(fight.tools.hidden(YOU) && !fight.tools.hidden(THEM));
    assert_eq!(fight.tools.pace(YOU), 1.0);
    fight.run(10.0);
    assert!(!fight.tools.hidden(YOU));
}

#[test]
fn a_rock_knocks_the_barbecue_over_and_its_owner_sets_it_up() {
    let mut fight = cooking();
    let grill = fight.tools.lies(YOU, Item::Barbecue).expect("it stands");
    fight.tools.hit(Load::Rock, grill + Vec3::X * 0.5);
    fight.run(STEP * 2.0);
    assert_eq!(fight.tools.offer(YOU), Some(Use::Cook(Cooking::SetUp)));
    press_key(&mut fight);
    fight.run(15.0);
    assert_eq!(fight.tools.offer(YOU), Some(Use::Cook(Cooking::PutOn)));
}

/// Steers the car to a place until it is this close, or for half a minute.
fn drive_to(fight: &mut Fight, goal: Vec3, near: f32) {
    for _ in 0..1800 {
        let Some(car) = fight.tools.out(YOU, Item::RemoteCar) else {
            break;
        };
        let way = (goal - car).with_y(0.0);
        if way.length() < near {
            break;
        }
        let yaw = fight.part(wars_tools::Model::ToyCar).yaw;
        let aside = libm::remainderf(libm::atan2f(way.x, -way.z) - yaw, std::f32::consts::TAU);
        let forward = if aside.abs() < 0.8 { 1.0 } else { 0.4 };
        fight.people[0].intent.steer = [forward, (aside * 3.0).clamp(-1.0, 1.0)];
        fight.run(STEP);
    }
    fight.people[0].intent.steer = [0.0; 2];
}

/// Lets the car take the stone that is closest to the middle of the other lawn.
fn with_a_stone() -> Fight {
    let mut fight = with(Item::RemoteCar, &[Item::Catapult]);
    fight.run(2.0);
    fight.fire(YOU, STEP);
    assert!(fight.tools.drives(YOU));
    let stones = fight.tools.lying(THEM);
    let stone = stones
        .iter()
        .min_by(|a, b| a.at.x.abs().total_cmp(&b.at.x.abs()));
    let stone = stone.expect("stones lie there").at;
    let before = stones.len();
    drive_to(&mut fight, stone, 0.5);
    fight.run(STEP * 2.0);
    assert!(fight.tools.lying(THEM).len() < before);
    fight
}

#[test]
fn the_car_brings_their_stones_home() {
    let mut fight = with_a_stone();
    let before = fight.tools.lying(YOU).len();
    drive_to(&mut fight, Vec3::new(1.0, 0.0, 3.0), 0.5);
    assert!(fight.tools.out(YOU, Item::RemoteCar).is_none(), "it rests");
    assert!(fight.tools.lying(YOU).len() > before);
    assert_eq!(fight.tools.earned(YOU), 0);
    let ready = fight.tools.readiness(YOU, Item::RemoteCar);
    assert!(matches!(ready, Readiness::Waiting(_)));
}

#[test]
fn a_rock_beside_the_car_keeps_the_stones_there() {
    let mut fight = with_a_stone();
    let before = fight.tools.lying(THEM).len();
    let car = fight.tools.out(YOU, Item::RemoteCar).expect("it drives");
    assert_eq!(fight.tools.movers(THEM).len(), 1, "a rug can stop it too");
    fight.tools.hit(Load::Rock, car + Vec3::X * 0.5);
    fight.run(STEP * 2.0);
    assert!(fight.tools.out(YOU, Item::RemoteCar).is_none());
    assert!(fight.tools.lying(THEM).len() > before);
    assert!(!fight.tools.drives(YOU));
}

#[test]
fn the_car_sells_what_nobody_needs() {
    // You have full hands of planks.
    let mut fight = with(Item::RemoteCar, &[]);
    fight.fire(YOU, STEP);
    let pile = fight.tools.pile(THEM);
    drive_to(&mut fight, pile, 1.0);
    fight.run(STEP * 2.0);
    assert!(!fight.tools.has_pile(THEM));
    drive_to(&mut fight, Vec3::new(1.0, 0.0, 3.0), 0.5);
    assert_eq!(fight.tools.earned(YOU), 10);
    assert_eq!(fight.tools.lying(YOU).len(), 0);
}

/// Starts the music and clicks so many beats of it, each this late. Returns for how long the
/// neighbour danced.
fn party(beats: u32, late: f32) -> (Fight, f32) {
    let mut fight = with(Item::PartySpeaker, &[]);
    fight.people[1].eye = Vec3::new(0.0, 1.6, -4.0);
    fight.run(STEP);
    fight.fire(YOU, STEP);
    let (start, mut danced, mut clicked) = (fight.seconds, 0.0, 0);
    while fight.when(Moment::Ends).is_empty() && fight.when(Moment::Stopped).is_empty() {
        let due = (clicked + 3) as f32 * 0.6 + late;
        fight.people[0].intent.fire = clicked < beats && fight.seconds - start >= due;
        clicked += u32::from(fight.people[0].intent.fire);
        fight.run(STEP);
        assert_eq!(fight.tools.dances(THEM), fight.tools.tied(THEM));
        danced += if fight.tools.dances(THEM) { STEP } else { 0.0 };
        assert!(!fight.tools.dances(YOU));
    }
    (fight, danced)
}

#[test]
fn the_neighbour_dances_for_as_long_as_the_beat_goes_on() {
    let (fight, danced) = party(11, 0.05);
    assert!((7.5..8.2).contains(&danced), "{danced}");
    assert_eq!(fight.when(Moment::Works).len(), 11);
    assert_eq!(fight.when(Moment::Warns).len(), 13);
    assert_eq!(fight.when(Moment::Ends).len(), 1);

    // Two beats in a row without a good click end it.
    let (_, danced) = party(4, 0.05);
    assert!((4.0..5.2).contains(&danced), "{danced}");
    let (_, danced) = party(11, 0.25);
    assert!((2.0..3.0).contains(&danced), "{danced}");
}

#[test]
fn walls_keep_the_music_out() {
    let mut fight = with(Item::PartySpeaker, &[]);
    fight.people[1].eye = Vec3::new(0.0, 1.6, -11.0);
    fight.run(STEP);
    fight.fire(YOU, STEP);
    assert_eq!(fight.refused, [Refusal::NotHeard]);
}
