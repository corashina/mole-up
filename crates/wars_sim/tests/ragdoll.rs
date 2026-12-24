//! People who are thrown about by what happens in a fight.

use wars_sim::{Event, Intent, Missile, MissileKind, Owner, STEP, Sim, Vector, Who};

fn fight() -> Sim {
    let campaign = wars_levels::campaign().expect("levels load");
    Sim::new([&campaign.houses[1]; 2], &campaign.rules)
}

/// How a fall went.
struct Fall {
    top: f32,
    from: Vector,
    to: Vector,
}

/// Runs a fight until somebody is up again, and checks that they stay in their garden.
fn falls(sim: &mut Sim, who: Who, seconds: f32) -> Fall {
    let mut fall: Option<Fall> = None;
    let (low, high) = sim.soil().bounds();
    for _ in 0..(seconds / STEP) as usize {
        sim.step(&Intent::default());
        for event in sim.events() {
            if let Event::KnockedOver { who: one, at } = *event
                && one == who
            {
                assert!(fall.is_none(), "they fall once");
                fall = Some(Fall {
                    top: 0.0,
                    from: at,
                    to: at,
                });
            }
        }
        let Some(doll) = sim.doll(who) else {
            continue;
        };
        let (at, fall) = (doll.middle(), fall.as_mut().expect("somebody fell"));
        fall.top = fall.top.max(at.y);
        fall.to = sim.landed(who).expect("they lie").0;
        assert!(at.z * who.side().sign() > 0.1, "over the fence: {at}");
        assert!(at.x > low.x && at.x < high.x && at.z > low.z && at.z < high.z);
    }
    assert!(sim.doll(who).is_none(), "they are up again");
    fall.expect("somebody fell")
}

fn drops(sim: &mut Sim, kind: MissileKind, at: Vector) {
    sim.launch(Missile {
        kind,
        owner: Owner::You,
        at: at + Vector::Y * 12.0,
        velocity: Vector::ZERO,
    });
}

#[test]
fn a_piano_beside_somebody_sends_everybody_there_flying() {
    for who in [Who::Neighbour, Who::family(0), Who::family(1)] {
        let mut sim = fight();
        let feet = Vector::new(1.0, 0.0, 4.0 * who.side().sign());
        sim.stand_at(who, Some(feet), 0.4);
        drops(&mut sim, MissileKind::Piano, feet + Vector::X * 1.5);
        let fall = falls(&mut sim, who, 6.0);
        assert!(fall.top > 1.6, "{} m high", fall.top);
        let far = fall.from.distance(fall.to);
        assert!((1.5..9.0).contains(&far), "{far} m far");
        assert_eq!(fall.to.y, 0.0);
    }
}

#[test]
fn a_blast_throws_you_and_you_stay_inside_the_fence() {
    for (x, z) in [(1.0, 1.0), (-1.0, 0.6), (0.0, 1.5)] {
        let mut sim = fight();
        let feet = sim.person().feet;
        sim.shock(feet + Vector::new(x, 0.0, z), 3.0, 1.2);
        let fall = falls(&mut sim, Who::You, 4.0);
        assert!(fall.top > 1.5, "{} m high", fall.top);
        assert!(sim.person().feet.distance(fall.to) < 0.3);
        assert!((sim.person().eye().y - 1.6).abs() < 0.2, "they stand");
    }
}

#[test]
fn a_rock_topples_somebody_and_a_blast_far_away_does_nothing() {
    let mut sim = fight();
    let feet = Vector::new(1.0, 0.0, -4.0);
    sim.stand_at(Owner::Neighbour, Some(feet), 0.0);
    sim.shock(feet + Vector::X * 3.5, 3.0, 1.0);
    sim.step(&Intent::default());
    assert_eq!(sim.down(Owner::Neighbour), 0.0);
    sim.launch(Missile {
        kind: MissileKind::Rock,
        owner: Owner::You,
        at: feet + Vector::new(0.0, 1.2, 3.0),
        velocity: Vector::new(0.0, 0.5, -12.0),
    });
    let fall = falls(&mut sim, Who::Neighbour, 4.0);
    assert!(fall.top < 1.5, "{} m high", fall.top);
    let far = fall.from.distance(fall.to);
    assert!((0.3..3.0).contains(&far), "{far} m far");
}

#[test]
fn somebody_who_lies_can_be_thrown_again() {
    let mut sim = fight();
    let feet = Vector::new(0.0, 0.0, -4.0);
    sim.stand_at(Owner::Neighbour, Some(feet), 0.0);
    sim.knock_over(Owner::Neighbour, Vector::Y);
    for _ in 0..60 {
        sim.step(&Intent::default());
    }
    let low = sim.doll(Owner::Neighbour).expect("they lie").middle();
    assert!(low.y < 0.7, "{low}");
    sim.shock(low.with_y(0.0) + Vector::X, 3.0, 1.0);
    let mut top = 0.0_f32;
    for _ in 0..40 {
        sim.step(&Intent::default());
        top = top.max(sim.doll(Owner::Neighbour).expect("still").middle().y);
    }
    assert!(top > low.y + 0.6, "{top}");
    let left = sim.down(Owner::Neighbour);
    assert!(left < 3.0 - 98.0 * STEP, "it takes no longer: {left}");
}

/// Somebody lies right at a house while it comes down on them.
#[test]
fn a_house_falls_on_somebody_and_they_come_out() {
    let mut sim = fight();
    let feet = Vector::new(0.0, 0.0, -6.6);
    sim.stand_at(Owner::Neighbour, Some(feet), 0.0);
    for x in [-3.0, -1.0, 1.0, 3.0] {
        sim.explode(Vector::new(x, 0.3, -8.6), 1.3, 1.0);
    }
    let mut fastest = 0.0_f32;
    let mut last = None;
    for step in 0..(3.2 / STEP) as usize {
        sim.step(&Intent::default());
        let doll = sim.doll(Owner::Neighbour);
        let at = doll.map(|doll| doll.middle());
        if let (Some(last), Some(at), true) = (last, at, step > 40) {
            fastest = fastest.max(at.distance(last) / STEP);
        }
        last = at;
        if let Some(at) = at {
            assert!(at.y > -0.8 && at.y < 6.0 && at.z < 0.0, "{at}");
        }
    }
    println!("{fastest} m/s");
    assert!(fastest < 13.1);
}

#[test]
fn everybody_can_fly_at_once() {
    let mut sim = fight();
    let middle = Vector::new(0.0, 0.0, 5.0);
    for i in 0..Who::FAMILY {
        let aside = Vector::new(i as f32 - 1.0, 0.0, 0.8);
        sim.stand_at(Who::family(i), Some(middle + aside), 0.0);
    }
    sim.shock(middle, 3.0, 1.0);
    sim.step(&Intent::default());
    for i in 0..Who::FAMILY {
        assert!(sim.doll(Who::family(i)).is_some());
    }
    for _ in 0..(3.6 / STEP) as usize {
        sim.step(&Intent::default());
    }
    assert!(Who::ALL.into_iter().all(|who| sim.doll(who).is_none()));
}
