//! Plays the first three houses like someone who has never seen the game and believes every card.
//! Whoever does that has to win, because that is what the cards are for.

use std::f32::consts::{PI, TAU};

use mole_app::career::plot;
use mole_app::{Controls, Intent, Playing};
use mole_gear::equipment::Loadout;
use mole_gear::{GearBalance, Kit};
use mole_guide::{Lesson, Lessons};
use mole_levels::{EQUIPMENT_JSON, House};
use mole_sim::{MOLE_RADIUS, STEP, Sim, Utility, UtilityKind};
use mole_ui::GameAction;
use mole_ui::guide::{Height, Tip};

/// Houses that a newcomer has to finish without help from anybody.
const HOUSES: usize = 3;
/// Seconds after which a newcomer has given up.
const PATIENCE: f32 = 180.0;
/// Times that a newcomer tries a house again before giving up.
const TRIES: usize = 3;
/// Seconds before a new card is read.
const REACTION: f32 = 1.0;
/// Radians that a hand on a mouse turns the view in a second.
const HAND: f32 = 4.0;

struct Played {
    seconds: f32,
    won: bool,
    cards: Vec<Lesson>,
}

/// What the mole carries before it has bought anything.
fn first_kit(house: &House) -> Kit {
    let balance = GearBalance::from_json(EQUIPMENT_JSON).expect("the equipment loads");
    Kit::new(&balance, &Loadout::default(), plot(house))
}

/// `seed` makes each newcomer start in a slightly different direction and meet guards with other luck.
fn play(number: usize, lessons: &mut Lessons, seed: u64, reads: bool) -> Played {
    let campaign = mole_levels::campaign().expect("the levels load");
    let house = &campaign.houses[number];
    let mut playing = Playing::new(
        Sim::new(house, &campaign.rules),
        house,
        &campaign.rules,
        first_kit(house),
        seed,
        lessons.clone(),
    );
    let [x, z] = house.start;
    let mut intent = Intent {
        yaw: (-x).atan2(z) + ((seed % 4) as f32 - 1.5) * 0.35,
        ..Intent::default()
    };
    let mut controls = Controls::default();
    let mut played = Played {
        seconds: 0.0,
        won: false,
        cards: Vec::new(),
    };
    let mut card = None;
    let mut card_seconds = 0.0;
    while played.seconds < PATIENCE && !played.won && playing.situation().hits_left > 0 {
        press(&mut controls, &intent);
        playing.step(&mut controls, None);
        played.won = playing.level.won();
        played.seconds += STEP;
        card_seconds += STEP;
        if let Some(learnt) = playing.guide.take_learnt() {
            *lessons = learnt.clone();
        }
        if playing.guide.lesson() != card {
            card = playing.guide.lesson();
            card_seconds = 0.0;
            played.cards.extend(card);
        }
        // A run out of the ground turns the view by itself.
        let view = controls.intent();
        intent = Intent {
            yaw: view.yaw,
            pitch: view.pitch,
            ..intent
        };
        intent = match (card, playing.help(intent.yaw).tip) {
            (Some(card), Some(tip)) if reads => {
                if card_seconds < REACTION || tip.done {
                    intent
                } else {
                    let on_lawn = playing.level.mole_position().y > MOLE_RADIUS * 0.8;
                    obey(card, &tip, intent, on_lawn, card_seconds)
                }
            }
            _ => go_on(&playing, intent),
        };
    }
    played
}

/// Does with the keys and the mouse what a newcomer wants.
fn press(controls: &mut Controls, wanted: &Intent) {
    let now = controls.intent();
    controls.turn([wanted.yaw - now.yaw, wanted.pitch - now.pitch]);
    controls.read(|action| match action {
        GameAction::Forward => wanted.forward > 0.0,
        GameAction::Dig => wanted.dig,
        GameAction::Up => wanted.climb,
        GameAction::Surface => wanted.surface,
        _ => false,
    });
}

/// Turns from one angle towards another, the short way round.
fn turn(from: f32, to: f32) -> f32 {
    let way = (to - from + PI).rem_euclid(TAU) - PI;
    from + way.clamp(-HAND * STEP, HAND * STEP)
}

fn obey(lesson: Lesson, tip: &Tip, intent: Intent, on_lawn: bool, seconds: f32) -> Intent {
    let still = Intent {
        yaw: intent.yaw,
        pitch: intent.pitch,
        ..Intent::default()
    };
    let dig = |pitch| Intent {
        forward: 1.0,
        dig: true,
        pitch: turn(intent.pitch, pitch),
        ..still
    };
    match (lesson, tip.way) {
        (Lesson::Walk, _) => Intent {
            forward: 1.0,
            yaw: intent.yaw + 0.4 * STEP,
            ..still
        },
        (Lesson::Dive | Lesson::Seen, _) => dig(-0.9),
        (Lesson::Strike | Lesson::Hit, _) => dig(-0.5),
        (Lesson::Heard, _) => still,
        (Lesson::Watch, _) if on_lawn => still,
        // They press the key, and again after a while if they are still down there.
        (Lesson::Watch, _) => Intent {
            surface: seconds % 4.0 < 1.2,
            ..still
        },
        (Lesson::Climb, Some(_)) => Intent {
            climb: true,
            ..dig(0.0)
        },
        (_, Some(way)) => Intent {
            yaw: turn(intent.yaw, intent.yaw + f32::from(way.degrees).to_radians()),
            ..dig(match way.height {
                Height::Below => -0.7,
                Height::Level => 0.0,
                Height::Above => 0.7,
                Height::StraightUp => 1.3,
                Height::StraightDown => -1.3,
            })
        },
        // It only tells something, so they go on with what they were doing.
        _ => intent,
    }
}

/// Without a card they dig in and head for the house for as long as they see it. In the ground they
/// can't see it, so they just dig on.
fn go_on(playing: &Playing, intent: Intent) -> Intent {
    let mole = playing.level.mole_position();
    let on_lawn = mole.y > -0.3;
    let house = (-mole.x).atan2(mole.z);
    Intent {
        forward: 1.0,
        dig: true,
        yaw: turn(intent.yaw, if on_lawn { house } else { intent.yaw }),
        pitch: turn(intent.pitch, if on_lawn { -0.7 } else { 0.0 }),
        ..Intent::default()
    }
}

/// Plays all houses in a row, and tells which one was too hard.
fn play_all(seed: u64) -> Result<(), String> {
    let mut lessons = Lessons::default();
    for house in 1..=HOUSES {
        let mut tries = Vec::new();
        // Being thrown out once or twice is part of the game.
        while tries.len() < TRIES {
            let luck = seed + 4 * tries.len() as u64;
            let played = play(house - 1, &mut lessons, luck, true);
            let won = played.won;
            tries.push(format!("{:.0} s, {:?}", played.seconds, played.cards));
            if won {
                break;
            }
            if tries.len() == TRIES {
                return Err(format!(
                    "newcomer {seed} gave up at house {house}: {tries:#?}"
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn a_newcomer_who_believes_the_cards_wins_the_first_three_houses() {
    let gave_up: Vec<String> = std::thread::scope(|scope| {
        let players: Vec<_> = (1..=4)
            .map(|seed| scope.spawn(move || play_all(seed)))
            .collect();
        let played = players.into_iter().map(|p| p.join().expect("no panic"));
        played.filter_map(Result::err).collect()
    });
    assert!(gave_up.is_empty(), "{}", gave_up.join("\n"));
}

/// Or the test above would show nothing.
#[test]
fn a_newcomer_without_cards_gets_lost_at_the_first_house() {
    let shed = play(0, &mut Lessons::default(), 1, false);
    assert!(!shed.won, "won after {:.0} s", shed.seconds);
}

/// Digs straight at the nearest pipe or cable, and returns every card on the way.
fn dig_at(number: usize, kind: UtilityKind) -> Vec<Lesson> {
    let campaign = mole_levels::campaign().expect("the levels load");
    let house = &campaign.houses[number];
    let mut lessons = Lessons::default();
    // They have brought down a house before, and know the guards.
    for known in [
        Lesson::Walk,
        Lesson::Dive,
        Lesson::Approach,
        Lesson::Undermine,
        Lesson::Homeowner,
        Lesson::Dog,
    ] {
        lessons.learn(known);
    }
    let mut playing = Playing::new(
        Sim::new(house, &campaign.rules),
        house,
        &campaign.rules,
        first_kit(house),
        1,
        lessons,
    );
    let mut controls = Controls::default();
    let mut cards = Vec::new();
    for _ in 0..(40.0 / STEP) as usize {
        let sim = playing.level.sim();
        let eye = sim.mole().eye();
        if let Some((_, at)) = sim.nearest_utility(kind, eye) {
            let to = at - eye;
            let wanted = Intent {
                forward: 1.0,
                dig: true,
                yaw: to.x.atan2(-to.z),
                pitch: to.y.atan2(to.x.hypot(to.z)),
                ..Intent::default()
            };
            press(&mut controls, &wanted);
        } else {
            press(&mut controls, &Intent::default());
        }
        playing.step(&mut controls, None);
        if cards.last().copied() != playing.guide.lesson() {
            cards.extend(playing.guide.lesson());
        }
    }
    let broken = |u: &Utility| u.kind == kind && u.broken_at.is_some();
    assert!(playing.level.sim().utilities().iter().any(broken));
    cards
}

#[test]
fn a_pipe_and_a_cable_are_introduced_before_the_mole_hits_them() {
    for (house, kind, card) in [
        (2, UtilityKind::WaterPipe, Lesson::Pipe),
        (3, UtilityKind::PowerCable, Lesson::Cable),
    ] {
        let cards = dig_at(house, kind);
        assert!(cards.contains(&card), "{cards:?}");
    }
}
