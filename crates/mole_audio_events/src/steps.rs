//! The player's own feet, and what is under anybody's feet.

use mole_audio::{Fight, Ground, Side};
use mole_sim::{STEP, Sim, Vector};

/// Metres between two footfalls.
const STRIDE: f32 = 1.35;
/// Speed at which a step is as loud as it gets, in metres per second.
const FULL_SPEED: f32 = 4.4;
/// Slower than this is standing.
const STANDS: f32 = 0.4;

/// Counts how far the player has walked.
#[derive(Debug, Default)]
pub struct Feet {
    walked: f32,
    /// Speed of the last fall, 0 on the ground.
    falling: f32,
}

impl Feet {
    /// The footfall of this step, if there is one.
    pub fn step(&mut self, sim: &Sim) -> Option<Fight> {
        let person = sim.person();
        let landed = person.grounded && self.falling > 1.5;
        self.falling = if person.grounded {
            0.0
        } else {
            (-person.velocity.y).max(0.0)
        };
        let speed = person.velocity.with_y(0.0).length();
        if speed < STANDS {
            // The first step after a stop comes soon.
            self.walked = STRIDE * 0.6;
        } else if person.grounded {
            self.walked += speed * STEP;
        }
        if !landed && self.walked < STRIDE {
            return None;
        }
        self.walked = 0.0;
        Some(Fight::Step {
            side: Side::Mine,
            ground: ground(sim, person.feet),
            at: person.feet.into(),
            strength: if landed { 1.0 } else { speed / FULL_SPEED },
        })
    }
}

/// What somebody stands on. Rubble in the garden counts as a floor too, because it sounds like one.
pub fn ground(sim: &Sim, feet: Vector) -> Ground {
    let below = sim.look_at(feet + Vector::Y * 0.2, Vector::NEG_Y, 0.5);
    if below.is_some_and(|seen| seen.owner.is_some()) {
        Ground::Floor
    } else {
        Ground::Lawn
    }
}

#[cfg(test)]
mod tests {
    use mole_core::Owner;

    use super::*;

    #[test]
    fn a_house_has_a_floor_and_the_garden_has_not() {
        let campaign = mole_levels::campaign().unwrap();
        for house in &campaign.houses {
            let sim = Sim::new([house; 2], &campaign.rules);
            assert_eq!(ground(&sim, sim.person().feet), Ground::Lawn);
            for owner in Owner::BOTH {
                let on_floor = sim
                    .pieces()
                    .iter()
                    .filter(|p| p.owner == owner)
                    .map(|p| p.centre())
                    .filter(|c| c.y.abs() < 0.3)
                    .filter(|c| ground(&sim, *c + Vector::Y * 0.1) == Ground::Floor)
                    .count();
                assert!(on_floor > 0, "{} has no floor", house.id);
            }
        }
    }
}
