//! The equipment as the game uses it: buy, pack, play.

use mole_gear::equipment::Loadout;
use mole_gear::kit::{Surroundings, UseError};
use mole_gear::map::{Plot, WeakPoint};
use mole_gear::{DigRate, Equipment, GearBalance, GearEvent, Kit, NoiseKind};

const NOWHERE: Surroundings<'static> = Surroundings {
    mole: [0.0; 3],
    sonar_targets: &[],
    weak_points: &[],
};

fn kit(owned: &[(Equipment, u8)]) -> Kit {
    let mut loadout = Loadout::default();
    for &(equipment, level) in owned {
        loadout.set_level(equipment, level);
    }
    let plot = Plot {
        min: [-10.0, -10.0],
        max: [10.0, 10.0],
    };
    Kit::new(&GearBalance::placeholder(), &loadout, plot)
}

fn noises(kit: &mut Kit) -> Vec<(NoiseKind, f32)> {
    kit.drain_events()
        .filter_map(|event| match event {
            GearEvent::Noise(noise) => Some((noise.kind, noise.radius_m)),
            GearEvent::Blast(_) => None,
        })
        .collect()
}

#[test]
fn new_mole_has_only_claws() {
    let kit = kit(&[]);
    assert!(kit.sonar().is_none() && kit.map().is_none());
    assert!(kit.vibration_sensor().is_none() && kit.explosives().is_none());
    assert_eq!(kit.dig_rate(1), DigRate::Speed(1.0));
}

#[test]
fn hard_soil_names_the_claws_it_needs() {
    assert_eq!(
        kit(&[]).dig_rate(3),
        DigRate::TooHard {
            needed_level: Some(3)
        }
    );
}

#[test]
fn soil_beyond_every_claw_says_so() {
    assert_eq!(
        kit(&[]).dig_rate(200),
        DigRate::TooHard { needed_level: None }
    );
}

#[test]
fn quiet_paws_shrink_digging_but_not_other_noise() {
    let mut kit = kit(&[(Equipment::QuietPaws, 2)]);
    kit.make_noise(NoiseKind::Dig, [0.0; 3], 10.0);
    kit.make_noise(NoiseKind::Explosion, [0.0; 3], 10.0);
    assert_eq!(
        noises(&mut kit),
        [(NoiseKind::Dig, 6.0), (NoiseKind::Explosion, 10.0)]
    );
}

#[test]
fn ping_makes_noise_once() {
    let mut kit = kit(&[(Equipment::Sonar, 1)]);
    assert_eq!(kit.ping([0.0; 3]), Ok(()));
    assert_eq!(kit.ping([0.0; 3]), Err(UseError::CoolingDown(8.0)));
    assert_eq!(noises(&mut kit), [(NoiseKind::Sonar, 14.0)]);
}

#[test]
fn devices_not_owned_do_nothing() {
    let mut kit = kit(&[]);
    assert_eq!(kit.ping([0.0; 3]), Err(UseError::NotOwned));
    assert_eq!(kit.plant_charge([0.0; 3]), Err(UseError::NotOwned));
    assert_eq!(kit.drain_events().count(), 0);
}

#[test]
fn charge_goes_off_once_when_the_fuse_ends() {
    let mut kit = kit(&[(Equipment::Explosives, 1)]);
    kit.plant_charge([1.0, -2.0, 0.0]).unwrap();
    for _ in 0..15 {
        kit.update(0.25, NOWHERE);
    }
    assert_eq!(kit.drain_events().count(), 0, "went off early");
    for _ in 0..8 {
        kit.update(0.25, NOWHERE);
    }
    let blasts = kit
        .drain_events()
        .filter(|event| matches!(event, GearEvent::Blast(b) if b.position == [1.0, -2.0, 0.0]))
        .count();
    assert_eq!(blasts, 1);
}

#[test]
fn charges_run_out() {
    let mut kit = kit(&[(Equipment::Explosives, 1)]);
    kit.plant_charge([0.0; 3]).unwrap();
    assert_eq!(kit.plant_charge([0.0; 3]), Err(UseError::NoCharges));
}

#[test]
fn bad_time_steps_are_harmless() {
    let mut kit = kit(&[(Equipment::Explosives, 1)]);
    kit.plant_charge([0.0; 3]).unwrap();
    for dt in [f32::NAN, -5.0, f32::INFINITY] {
        kit.update(dt, NOWHERE);
    }
    assert_eq!(kit.explosives().unwrap().planted()[0].fuse_left_s, 3.75);
}

#[test]
fn broken_positions_use_nothing_up_and_reach_nobody() {
    let mut kit = kit(&[
        (Equipment::Sonar, 1),
        (Equipment::Explosives, 1),
        (Equipment::Map, 1),
    ]);
    let broken = [f32::NAN, 0.0, 0.0];
    assert_eq!(kit.ping(broken), Err(UseError::BadPosition));
    assert_eq!(kit.plant_charge(broken), Err(UseError::BadPosition));
    kit.make_noise(NoiseKind::Dig, broken, 5.0);
    kit.make_noise(NoiseKind::Dig, [0.0; 3], f32::INFINITY);
    kit.dug([0.0, f32::NAN, 0.0], 1.0);
    kit.dug([0.0; 3], f32::INFINITY);
    assert_eq!(kit.drain_events().count(), 0);
    assert_eq!(kit.map().unwrap().revision(), 0);
    assert_eq!(kit.ping([0.0; 3]), Ok(()));
    assert_eq!(kit.plant_charge([0.0; 3]), Ok(()));
}

#[test]
fn one_broken_frame_does_not_reveal_the_whole_house() {
    let mut kit = kit(&[(Equipment::Map, 1)]);
    let weak_points = [WeakPoint {
        id: 1,
        position: [900.0, 0.0, 0.0],
        strain: 0.0,
    }];
    let around = |mole| Surroundings {
        mole,
        weak_points: &weak_points,
        ..NOWHERE
    };
    kit.update(0.016, around([f32::NAN, 0.0, 0.0]));
    kit.update(0.016, around([0.0; 3]));
    assert!(kit.map().unwrap().marks().is_empty());
}
