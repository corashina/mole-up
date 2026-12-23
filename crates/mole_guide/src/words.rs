//! Every word of the hints and of the lines for sounds.
//!
//! Short, plain, and true: a test compares them with the numbers of the game where it can.

use mole_ui::GameAction::{Back, Dig, Forward, Left, Right, Surface, Up};
use mole_ui::guide::Word::{self, Key, Say};

use crate::Lesson;

/// Title and text of a card.
pub fn of(lesson: Lesson) -> (&'static str, &'static [Word]) {
    match lesson {
        Lesson::Walk => (
            "Good morning, mole",
            &[
                Say("Move the mouse to look around. Walk with"),
                Key(Forward),
                Key(Left),
                Key(Back),
                Key(Right),
            ],
        ),
        Lesson::Dive => (
            "Into the ground",
            &[
                Say("Look down at the lawn. Then hold"),
                Key(Dig),
                Say("and"),
                Key(Forward),
                Say("to dig."),
            ],
        ),
        Lesson::Climb => (
            "Too deep",
            &[
                Say("The house stands on the soil above you. Go to a wall and hold"),
                Key(Up),
                Say("to climb."),
            ],
        ),
        Lesson::Approach => (
            "Get under the house",
            &[Say("Dig towards the house. The arrow points at its edge.")],
        ),
        Lesson::Undermine => (
            "Take the ground away",
            &[Say(
                "Dig out the soil right under the walls. The arrow points at the next spot.",
            )],
        ),
        Lesson::Creaks => (
            "Hear that creak?",
            &[Say(
                "The house is losing its hold. Keep digging along the same side.",
            )],
        ),
        Lesson::Watch => (
            "Here it comes",
            &[
                Say("Press"),
                Key(Surface),
                Say("to run out of the ground. Then watch it fall."),
            ],
        ),
        Lesson::Rest => (
            "Some of it still stands",
            &[Say(
                "More has to come down. The arrow points at soil that still carries the rest.",
            )],
        ),
        Lesson::Lost => (
            "Lost your way?",
            &[Say(
                "The arrow points at the nearest soil that still holds the house up.",
            )],
        ),
        Lesson::Homeowner => (
            "New here: the homeowner",
            &[Say(
                "They hear you dig and come with a broom. It does not reach 2 m down.",
            )],
        ),
        Lesson::Dog => (
            "New here: the dog",
            &[Say(
                "It smells you and digs after you. Go deeper than 2 m, or keep moving.",
            )],
        ),
        Lesson::Gardener => (
            "New here: the gardener",
            &[Say(
                "They pour water into the ground and bury traps. Leave wet tunnels at once.",
            )],
        ),
        Lesson::PestController => (
            "New here: the pest controller",
            &[Say(
                "Their scanner only finds moles that move. Get away from the smoke.",
            )],
        ),
        Lesson::Seen => (
            "They see you",
            &[Say("The lawn is no place for a mole. Dig in, quickly.")],
        ),
        Lesson::Heard => (
            "Somebody heard you",
            &[Say(
                "Stop digging for a moment. When it is quiet, they calm down.",
            )],
        ),
        Lesson::Strike => (
            "Move!",
            &[Say(
                "A raised broom comes down one second later. Get away or go deeper.",
            )],
        ),
        Lesson::Hit => (
            "Ouch",
            &[Say(
                "Three hits and you are thrown out. For three seconds nobody can hit you: use them.",
            )],
        ),
        Lesson::Clay => (
            "This is clay",
            &[Say("It is slower to dig than topsoil, and louder.")],
        ),
        Lesson::Sand => (
            "This is sand",
            &[Say(
                "It is quick and quiet to dig, but it slides back into your tunnel.",
            )],
        ),
        Lesson::Mud => (
            "This is mud",
            &[Say("Water made it soft. Nothing is quicker to dig.")],
        ),
        Lesson::Gravel => (
            "This is gravel",
            &[Say("It is loud, and too hard for a mole's first claws.")],
        ),
        Lesson::Rock => (
            "This is rock",
            &[Say("Only the best claws get through. It is very loud.")],
        ),
        Lesson::Pipe => (
            "A water pipe",
            &[Say(
                "Dig straight at it to burst it. Wet soil turns to mud, and mud holds up less.",
            )],
        ),
        Lesson::Cable => (
            "A power cable",
            &[Say(
                "Dig straight at it to cut it. In the dark, guards see less and scanners stop.",
            )],
        ),
    }
}

/// Whether a card only tells something. The others ask for something and stay until it is done.
pub fn is_news(lesson: Lesson) -> bool {
    !matches!(
        lesson,
        Lesson::Walk
            | Lesson::Dive
            | Lesson::Climb
            | Lesson::Approach
            | Lesson::Undermine
            | Lesson::Rest
            | Lesson::Lost
            | Lesson::Watch
            | Lesson::Seen
    )
}

/// Enough to read a card twice while doing something else.
pub fn reading_seconds(lesson: Lesson) -> f32 {
    let (title, words) = of(lesson);
    let count = |text: &str| text.split_whitespace().count();
    let words: usize = words
        .iter()
        .map(|word| match word {
            Say(text) => count(text),
            Key(_) => 1,
        })
        .sum();
    2.0 + 0.35 * (count(title) + words) as f32
}

#[cfg(test)]
mod tests {
    use mole_guards::{
        GuardKind, GuardPlan, GuardSpawn, Happening, Mole, Noise, NoiseKind, OpenGround, Squad,
        Vec3,
    };

    use super::*;

    #[test]
    fn cards_are_short() {
        for lesson in Lesson::ALL {
            let seconds = reading_seconds(lesson);
            assert!(seconds < 9.5, "{lesson:?} takes {seconds} s to read");
        }
    }

    #[test]
    fn what_the_cards_say_about_soils_is_true() {
        let rules = mole_levels::campaign().expect("the levels load").rules;
        let soil = |name: &str| rules.soils[name].clone();
        let (top, clay, sand) = (soil("topsoil"), soil("clay"), soil("sand"));
        assert!(clay.seconds_per_m3 > top.seconds_per_m3 && clay.noise > top.noise);
        assert!(sand.seconds_per_m3 < top.seconds_per_m3 && sand.noise < top.noise);
        let quickest = rules.soils.values().map(|s| s.seconds_per_m3);
        assert_eq!(soil("mud").seconds_per_m3, quickest.fold(1.0, f32::min));
        assert!(soil("gravel").hardness > 1 && soil("gravel").noise > 1.0);
        let hardest = rules.soils.values().map(|s| s.hardness).max();
        assert_eq!(Some(soil("rock").hardness), hardest);
        assert!(sand.caves_in_after.is_some());
        assert_eq!(top.flooded.as_deref(), Some("mud"));
        let dark = &rules.utilities[&mole_levels::UtilityKind::PowerCable];
        assert!(dark.guard_sight < 1.0 && dark.scanner_off);
    }

    /// Hits on a mole that stays where it is for a minute and keeps digging.
    fn hits(guard: GuardKind, depth: f32) -> usize {
        let mut squad = Squad::new(GuardPlan {
            garden: (Vec3::new(-12.0, 0.0, -12.0), Vec3::new(12.0, 0.0, 12.0)),
            walls: Vec::new(),
            guards: vec![GuardSpawn::new(guard, Vec3::new(5.0, 0.0, 0.0))],
            hearing: 1.0,
            seed: 1,
        });
        let mole = Mole {
            at: Vec3::new(0.0, -depth, 0.0),
            surfaced: false,
        };
        (0..60 * 60)
            .map(|step| {
                if step % 10 == 0 {
                    squad.report_noise(Noise::new(NoiseKind::Dig, mole.at));
                }
                let events = squad.update(1.0 / 60.0, mole, &OpenGround);
                let hit =
                    |e: &&mole_guards::GuardEvent| matches!(e.what, Happening::MoleHit { .. });
                events.iter().filter(hit).count()
            })
            .sum()
    }

    #[test]
    fn the_depths_on_the_cards_are_out_of_reach() {
        for (guard, safe) in [(GuardKind::Homeowner, 2.0), (GuardKind::Dog, 2.1)] {
            assert!(hits(guard, 0.6) > 0, "{guard:?} never hits a shallow mole");
            assert_eq!(hits(guard, safe), 0, "{guard:?} hits a deep mole");
        }
    }
}
