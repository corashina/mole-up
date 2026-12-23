//! How the mole handles: it joins `mole_feel` to a level and to the controls.

use mole_feel::{Cue, Escape, Feel};
use mole_levels::House;
use mole_render::{Burst, Soil};
use mole_sim::Sim;

use crate::{Controls, Intent, Level, career};

pub struct Handling {
    feel: Feel,
    /// The run to an open hole, while it lasts.
    escape: Option<Escape>,
    /// Half the size of the house along x and z.
    house: [f32; 2],
    /// Whether the surface key was down in the last step.
    surface: bool,
    /// Where the last step left the view. When it differs now, the player has moved the mouse.
    view: Option<[f32; 2]>,
    hits_left: u32,
}

impl Handling {
    #[must_use]
    pub fn new(house: &House, level: &Level) -> Self {
        let [[west, north], _, [east, south], _] = career::outline(house);
        Self {
            feel: Feel::default(),
            escape: None,
            house: [east.max(-west), south.max(-north)],
            surface: false,
            view: None,
            hits_left: level.guards().squad().hits_left(),
        }
    }

    /// What the mole does in the next step. During a run to a hole that is not up to the player.
    pub fn steer(&mut self, sim: &Sim, controls: &mut Controls) -> Intent {
        let intent = controls.intent();
        let player = intent.for_sim();
        if intent.surface && !self.surface {
            self.escape = Escape::new(sim, &player, self.house);
        }
        self.surface = intent.surface;
        let turned = self
            .view
            .is_some_and(|view| view != [intent.yaw, intent.pitch]);
        let lead = self
            .escape
            .as_mut()
            .and_then(|escape| escape.step(sim, &player, turned));
        let led = if let Some(lead) = lead {
            controls.turn(lead.turn);
            Intent {
                forward: lead.intent.forward,
                right: lead.intent.right,
                yaw: lead.intent.yaw,
                pitch: lead.intent.pitch,
                dig: lead.intent.dig,
                climb: lead.intent.up,
                through: lead.intent.through,
                ..intent
            }
        } else {
            self.escape = None;
            intent
        };
        let after = controls.intent();
        self.view = Some([after.yaw, after.pitch]);
        led
    }

    /// Follows the step that the level has just taken with this `intent`.
    pub fn step(&mut self, level: &mut Level, intent: &Intent) {
        let hits_left = level.guards().squad().hits_left();
        if hits_left < self.hits_left {
            self.feel.hit();
            self.escape = None;
        }
        self.hits_left = hits_left;
        let up = [0.0, 1.0, 0.0];
        let down = [0.0, -1.0, 0.0];
        // During a run the mole does not go where the player looks.
        let [yaw, pitch] = self.view.unwrap_or([intent.yaw, intent.pitch]);
        let seen = Intent {
            yaw,
            pitch,
            ..*intent
        };
        let cloud = match self.feel.step(level.sim(), &seen.for_sim()) {
            Some(Cue::BurstOut(at)) => (Burst::Dig(Soil::Topsoil), at.to_array(), up),
            Some(Cue::Trickle(at)) => (Burst::Trickle, at.to_array(), down),
            None => return,
        };
        level.dust_mut().raise(cloud);
    }

    pub fn feel_mut(&mut self) -> &mut Feel {
        &mut self.feel
    }

    #[must_use]
    pub fn feel(&self) -> &Feel {
        &self.feel
    }
}

#[cfg(test)]
mod tests {
    use mole_levels::campaign;
    use mole_ui::GameAction;

    use super::*;
    use crate::gear::kit_with;

    /// Plays with these keys held for some steps.
    fn hold(
        (level, handling, controls): &mut (Level, Handling, Controls),
        steps: usize,
        keys: &[GameAction],
    ) {
        for _ in 0..steps {
            controls.read(|action| keys.contains(&action));
            let intent = handling.steer(level.sim(), controls);
            level.step(&intent);
            handling.step(level, &intent);
        }
    }

    fn below_the_lawn() -> (Level, Handling, Controls) {
        let campaign = campaign().expect("the levels load");
        let house = &campaign.houses[0];
        let level = Level::new(
            Sim::new(house, &campaign.rules),
            house,
            &campaign.rules,
            kit_with(house, &[]),
            1,
        );
        let handling = Handling::new(house, &level);
        let mut game = (level, handling, Controls::default());
        game.2.turn([0.6, -0.8]);
        hold(&mut game, 120, &[GameAction::Forward, GameAction::Dig]);
        assert!(game.0.mole_position().y < -2.0);
        game
    }

    #[test]
    fn one_press_of_the_surface_key_ends_on_the_lawn_with_a_view_of_the_house() {
        let mut game = below_the_lawn();
        hold(&mut game, 1, &[GameAction::Surface]);
        hold(&mut game, 240, &[]);
        let at = game.0.mole_position();
        assert!(at.y > 0.2, "{at}");
        let look = game.2.intent().for_sim().look();
        assert!(look.x * -at.x + look.z * -at.z > 0.9 * at.x.hypot(at.z));
    }

    #[test]
    fn a_new_key_stops_the_run_and_a_held_surface_key_does_not_start_it_again() {
        let mut game = below_the_lawn();
        hold(&mut game, 10, &[GameAction::Surface]);
        hold(&mut game, 60, &[GameAction::Surface, GameAction::Back]);
        assert!(game.0.mole_position().y < -0.5);
    }
}
