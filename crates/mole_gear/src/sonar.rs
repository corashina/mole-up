//! Sonar: a wave spreads out from the mole and echoes off what it passes.

use crate::balance::SonarLevel;
use crate::geometry::{Position, distance};
use std::collections::HashSet;

/// How fast the wave spreads. Slow enough to watch, faster than any guard.
pub const WAVE_SPEED_M_S: f32 = 20.0;
/// How long an echo stays on screen.
pub const ECHO_LIFETIME_S: f32 = 6.0;

/// What a ping can find.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EchoKind {
    /// A water or gas pipe.
    Pipe,
    /// An electric cable.
    Cable,
    /// Part of the house's foundation.
    Foundation,
    /// Any guard.
    Guard,
}

/// Something in the world the wave can hit. Split long pipes and walls into
/// pieces of a metre or so.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SonarTarget {
    /// Unique among targets of the same kind.
    pub id: u32,
    /// What it is.
    pub kind: EchoKind,
    /// Where it is now.
    pub position: Position,
}

/// An echo on the display. It stays where the wave hit, even if a guard moves on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Echo {
    /// Which target answered.
    pub id: u32,
    /// What it is.
    pub kind: EchoKind,
    /// Where it was when the wave reached it.
    pub position: Position,
    /// Time since then.
    pub age_s: f32,
}

impl Echo {
    /// 1 when fresh, falling to 0 as it disappears.
    pub fn strength(&self) -> f32 {
        (1.0 - self.age_s / ECHO_LIFETIME_S).clamp(0.0, 1.0)
    }
}

/// The spreading wave.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wave {
    /// Where the ping was made.
    pub origin: Position,
    /// How far it has spread.
    pub radius_m: f32,
}

/// The sonar during one attempt at a house.
#[derive(Debug, Clone)]
pub struct Sonar {
    level: SonarLevel,
    cooldown_left_s: f32,
    wave: Option<Wave>,
    wave_age_s: f32,
    answered: HashSet<(EchoKind, u32)>,
    echoes: Vec<Echo>,
}

impl Sonar {
    pub(crate) fn new(level: SonarLevel) -> Self {
        Self {
            level,
            cooldown_left_s: 0.0,
            wave: None,
            wave_age_s: 0.0,
            answered: HashSet::new(),
            echoes: Vec::new(),
        }
    }

    /// Stats of the owned level.
    pub fn level(&self) -> &SonarLevel {
        &self.level
    }

    /// Seconds until the next ping is allowed.
    pub fn cooldown_left_s(&self) -> f32 {
        self.cooldown_left_s
    }

    /// The wave, while it is still spreading.
    pub fn wave(&self) -> Option<Wave> {
        self.wave
    }

    /// Everything on the display.
    pub fn echoes(&self) -> &[Echo] {
        &self.echoes
    }

    /// Starts a ping. Returns false while cooling down.
    pub(crate) fn ping(&mut self, origin: Position) -> bool {
        if self.cooldown_left_s > 0.0 {
            return false;
        }
        self.cooldown_left_s = self.level.cooldown_s;
        self.answered.clear();
        self.wave_age_s = 0.0;
        self.wave = Some(Wave {
            origin,
            radius_m: 0.0,
        });
        true
    }

    pub(crate) fn update(&mut self, dt: f32, targets: &[SonarTarget]) {
        self.cooldown_left_s = (self.cooldown_left_s - dt).max(0.0);
        for echo in &mut self.echoes {
            echo.age_s += dt;
        }
        self.echoes.retain(|echo| echo.age_s < ECHO_LIFETIME_S);

        let Some(mut wave) = self.wave else { return };
        wave.radius_m = (wave.radius_m + WAVE_SPEED_M_S * dt).min(self.level.range_m);
        for target in targets {
            if target.kind == EchoKind::Guard && !self.level.shows_guards {
                continue;
            }
            // Asking "inside the wave and not answered yet" rather than "crossed
            // by the wave this step" still catches a guard walking into it.
            let reached = distance(wave.origin, target.position) <= wave.radius_m;
            if reached && self.answered.insert((target.kind, target.id)) {
                self.echoes.push(Echo {
                    id: target.id,
                    kind: target.kind,
                    position: target.position,
                    age_s: 0.0,
                });
            }
        }
        // An echo older than this ping gives way once the same thing answers again.
        self.wave_age_s += dt;
        let (age, answered) = (self.wave_age_s, &self.answered);
        self.echoes
            .retain(|echo| echo.age_s < age || !answered.contains(&(echo.kind, echo.id)));
        self.wave = (wave.radius_m < self.level.range_m).then_some(wave);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balance::GearBalance;

    fn sonar(level: usize) -> Sonar {
        Sonar::new(GearBalance::placeholder().sonar[level - 1].clone())
    }

    fn target(id: u32, kind: EchoKind, x: f32) -> SonarTarget {
        SonarTarget {
            id,
            kind,
            position: [x, 0.0, 0.0],
        }
    }

    fn run(sonar: &mut Sonar, seconds: f32, targets: &[SonarTarget]) {
        for _ in 0..(seconds * 60.0).round() as u32 {
            sonar.update(1.0 / 60.0, targets);
        }
    }

    #[test]
    fn near_things_answer_before_far_things() {
        let targets = [
            target(1, EchoKind::Pipe, 2.0),
            target(2, EchoKind::Foundation, 7.0),
        ];
        let mut sonar = sonar(1);
        sonar.ping([0.0; 3]);
        run(&mut sonar, 0.2, &targets);
        let ids: Vec<_> = sonar.echoes().iter().map(|e| e.id).collect();
        assert_eq!(ids, [1]);
    }

    #[test]
    fn out_of_range_things_never_answer() {
        let mut sonar = sonar(1);
        sonar.ping([0.0; 3]);
        run(&mut sonar, 2.0, &[target(1, EchoKind::Pipe, 8.5)]);
        assert!(sonar.echoes().is_empty());
    }

    #[test]
    fn first_level_does_not_show_guards() {
        let mut sonar = sonar(1);
        sonar.ping([0.0; 3]);
        run(&mut sonar, 2.0, &[target(1, EchoKind::Guard, 3.0)]);
        assert!(sonar.echoes().is_empty());
    }

    #[test]
    fn guard_echo_stays_where_the_wave_hit_it() {
        let mut sonar = sonar(2);
        sonar.ping([0.0; 3]);
        run(&mut sonar, 0.3, &[target(1, EchoKind::Guard, 3.0)]);
        run(&mut sonar, 0.2, &[target(1, EchoKind::Guard, 9.0)]);
        assert_eq!(sonar.echoes()[0].position, [3.0, 0.0, 0.0]);
    }

    #[test]
    fn guard_walking_into_the_wave_is_still_found() {
        let mut sonar = sonar(2);
        sonar.ping([0.0; 3]);
        // 3.01 m away while the wave stands at 3 m, then inside it a step later.
        sonar.update(0.15, &[target(1, EchoKind::Guard, 3.01)]);
        sonar.update(0.01, &[target(1, EchoKind::Guard, 2.9)]);
        assert_eq!(sonar.echoes().len(), 1);
    }

    #[test]
    fn second_ping_refreshes_an_echo_instead_of_doubling_it() {
        let mut sonar = sonar(3);
        sonar.ping([0.0; 3]);
        run(&mut sonar, 5.1, &[target(1, EchoKind::Pipe, 2.0)]);
        sonar.ping([0.0; 3]);
        run(&mut sonar, 0.5, &[target(1, EchoKind::Pipe, 2.0)]);
        assert_eq!(sonar.echoes().len(), 1);
        assert!(sonar.echoes()[0].age_s < 0.5);
    }

    #[test]
    fn guard_and_pipe_may_share_an_id() {
        let mut sonar = sonar(2);
        sonar.ping([0.0; 3]);
        let targets = [
            target(1, EchoKind::Pipe, 2.0),
            target(1, EchoKind::Guard, 2.0),
        ];
        run(&mut sonar, 0.5, &targets);
        assert_eq!(sonar.echoes().len(), 2);
    }

    #[test]
    fn target_without_a_real_position_is_ignored() {
        let mut sonar = sonar(1);
        sonar.ping([0.0; 3]);
        run(&mut sonar, 1.0, &[target(1, EchoKind::Pipe, f32::NAN)]);
        assert!(sonar.echoes().is_empty());
    }

    #[test]
    fn second_ping_waits_for_the_cooldown() {
        let mut sonar = sonar(1);
        assert!(sonar.ping([0.0; 3]));
        run(&mut sonar, 7.9, &[]);
        assert!(!sonar.ping([0.0; 3]));
        run(&mut sonar, 0.2, &[]);
        assert!(sonar.ping([0.0; 3]));
    }

    #[test]
    fn echoes_fade_away() {
        let mut sonar = sonar(1);
        sonar.ping([0.0; 3]);
        run(&mut sonar, 7.0, &[target(1, EchoKind::Pipe, 2.0)]);
        assert!(sonar.echoes().is_empty());
    }
}
