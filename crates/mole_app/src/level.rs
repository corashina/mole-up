//! One house while it is played: the simulation and everything that acts in it. It decides when the
//! level is won. It knows nothing about the browser.
//!
//! Each part has its own file and its own turn in [`Level::step`].

use mole_gear::Kit;
use mole_gear::kit::UseError;
use mole_levels::{House, Rules};
use mole_sim::{Sim, Vector};

use crate::{Dust, Gear, Guards, Intent, Residents};

pub struct Level {
    sim: Sim,
    guards: Guards,
    residents: Residents,
    dust: Dust,
    gear: Gear,
    win_share: f32,
    won: bool,
}

impl Level {
    /// `sim` must be new. `kit` is what the mole carries. `seed` decides what guards and residents do by chance.
    #[must_use]
    pub fn new(mut sim: Sim, house: &House, rules: &Rules, kit: Kit, seed: u64) -> Self {
        let mut guards = Guards::new(house, &sim, seed);
        guards.set_paws(kit.paw_noise());
        Self {
            guards,
            residents: Residents::new(house, rules, &sim, seed),
            dust: Dust::new(&sim),
            gear: Gear::new(kit, house, &mut sim, rules.tunnel_radius),
            win_share: rules.win_share,
            won: false,
            sim,
        }
    }

    /// Moves the level on by one step of the simulation. Returns whether this step won it.
    pub fn step(&mut self, intent: &Intent) -> bool {
        self.sim.step(&intent.for_sim());
        self.dust.step(&self.sim, intent);
        self.guards.step(&mut self.sim);
        self.dust.guards(self.guards.events());
        self.gear.step(&mut self.sim, &mut self.guards);
        // Everybody leaves the house while a fuse burns.
        let fuses: Vec<[f32; 3]> = self.gear.charges().map(|charge| charge.position).collect();
        self.residents.step(&self.sim, &fuses);
        let wins = !self.won && self.sim.damage_share() >= self.win_share;
        self.won |= wins;
        wins
    }

    /// Sends out a pulse of the sonar.
    ///
    /// # Errors
    /// If there is no sonar or it is not ready yet.
    pub fn ping(&mut self) -> Result<(), UseError> {
        self.gear.ping(&self.sim, &self.guards)
    }

    /// Leaves a charge where the mole is, and lights the fuse.
    ///
    /// # Errors
    /// If there are no explosives or none are left.
    pub fn plant_charge(&mut self) -> Result<(), UseError> {
        self.gear.plant_charge(&self.sim)
    }

    /// Soil chunks to draw again, at most `limit` of them.
    pub fn take_changed_chunks(&mut self, limit: usize) -> Vec<usize> {
        self.sim.take_changed_chunks(limit)
    }

    pub fn dust(&self) -> &Dust {
        &self.dust
    }

    pub fn dust_mut(&mut self) -> &mut Dust {
        &mut self.dust
    }

    #[must_use]
    pub fn into_sim(self) -> Sim {
        self.sim
    }

    #[must_use]
    pub fn gear(&self) -> &Gear {
        &self.gear
    }

    pub fn gear_mut(&mut self) -> &mut Gear {
        &mut self.gear
    }

    #[must_use]
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    #[must_use]
    pub fn guards(&self) -> &Guards {
        &self.guards
    }

    #[must_use]
    pub fn residents(&self) -> &Residents {
        &self.residents
    }

    #[must_use]
    pub fn won(&self) -> bool {
        self.won
    }

    #[must_use]
    pub fn mole_position(&self) -> Vector {
        self.sim.mole().position
    }
}

#[cfg(test)]
mod tests {
    use mole_levels::campaign;
    use mole_render::{Burst, Soil};
    use mole_sim::STEP;

    use super::*;
    use crate::dust::Cloud;
    use crate::gear::kit_with;

    fn shed() -> Level {
        let campaign = campaign().expect("the levels load");
        let (house, rules) = (&campaign.houses[0], &campaign.rules);
        Level::new(
            Sim::new(house, rules),
            house,
            rules,
            kit_with(house, &[]),
            1,
        )
    }

    /// Heads for a point like a player would: look at it and dig. Returns how often it won.
    fn dig_towards(level: &mut Level, target: [f32; 3], seconds: f32) -> usize {
        let mut wins = 0;
        for _ in 0..(seconds / STEP) as usize {
            let way = Vector::from_array(target) - level.sim.mole().eye();
            if way.length() < 0.5 {
                break;
            }
            wins += usize::from(level.step(&Intent {
                forward: 1.0,
                dig: true,
                yaw: way.x.atan2(-way.z),
                pitch: way.y.atan2(way.x.hypot(way.z)),
                ..Intent::default()
            }));
        }
        wins
    }

    #[test]
    fn digging_throws_up_the_soil_it_happens_in() {
        let mut level = shed();
        dig_towards(&mut level, [-5.0, -3.0, 5.0], 4.0);
        let dust: Vec<Cloud> = level.dust_mut().take().collect();
        let in_soil = |soil| dust.iter().any(|cloud| cloud.0 == Burst::Dig(soil));
        assert!(in_soil(Soil::Topsoil), "the shed starts in topsoil");
        assert!(in_soil(Soil::Clay), "clay starts at 1.5 m");
        assert_eq!(level.dust_mut().take().count(), 0, "each cloud comes once");
    }

    #[test]
    fn the_level_is_won_once() {
        let mut level = shed();
        let mut wins = dig_towards(&mut level, [-3.5, -1.2, 5.0], 5.0);
        assert!(!level.won());
        for [x, z] in [
            [-2.4, 1.9],
            [0.0, 1.9],
            [2.4, 1.9],
            [2.4, -1.9],
            [0.0, -1.9],
            [-2.4, -1.9],
        ] {
            wins += dig_towards(&mut level, [x, -1.0, z], 4.0);
        }
        wins += (0..600).filter(|_| level.step(&Intent::default())).count();
        assert!(level.won());
        assert_eq!(wins, 1);
        let crashed = level
            .dust_mut()
            .take()
            .any(|cloud| matches!(cloud.0, Burst::Crash(_)));
        assert!(crashed, "a falling house raises dust");
    }

    #[test]
    fn a_cut_cable_goes_on_sparking_until_the_power_is_back() {
        let campaign = campaign().expect("the levels load");
        let (house, rules) = (&campaign.houses[3], &campaign.rules);
        let kit = kit_with(house, &[]);
        let mut level = Level::new(Sim::new(house, rules), house, rules, kit, 1);
        let (_, at) = level
            .sim
            .nearest_utility(mole_sim::UtilityKind::PowerCable, Vector::ZERO)
            .expect("the bungalow has a cable");
        let sparks = |level: &mut Level, seconds: usize| {
            (0..seconds * 60).for_each(|_| _ = level.step(&Intent::default()));
            let clouds = level.dust_mut().take();
            clouds.filter(|cloud| cloud.0 == Burst::Sparks).count()
        };
        assert_eq!(sparks(&mut level, 1), 0);
        level.sim.explode(at, 0.3, 0.0);
        assert!((3..20).contains(&sparks(&mut level, 2)));
        sparks(&mut level, 34);
        assert_eq!(sparks(&mut level, 1), 0);
    }
}
