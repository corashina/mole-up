//! Connects what the mole carries to the house: the claws dig in the simulation, the map learns from
//! it, the sensor feels the guards, the guards hear the sonar, and charges go off. It knows nothing about the
//! browser. The rules of each item are in `mole_gear`.

use mole_audio::{Event as Heard, LoopSound, SonarTarget as Answer};
use mole_gear::geometry::{Position, distance};
use mole_gear::kit::{Surroundings, UseError};
use mole_gear::map::WeakPoint;
use mole_gear::sonar::{EchoKind, SonarTarget};
use mole_gear::vibration::{Footstep, GuardKind};
use mole_gear::{DigRate, GearEvent, Kit};
use mole_guards::{GuardView, Happening};
use mole_levels::{House, PartKind, UtilityKind};
use mole_render::{Charge, Sonar};
use mole_sim::{Claws, Event, STEP, Sim, Vector};
use mole_ui::Hint;

use crate::Guards;

/// Steps between two looks at the soil under the footings. The map needs no more.
const LOOK_STEPS: u32 = 15;
/// Soil this far below a footing carries most of its load, in metres.
const BELOW: f32 = 0.3;
/// A footing that lies this far from its place holds nothing up any more, in metres.
const FALLEN: f32 = 0.3;
/// Long footings are cut into sections of at most this many metres, each with a mark of its own.
const SECTION: f32 = 2.0;
/// The sonar sees a pipe or a cable as points this far apart, in metres.
const SPACING: f32 = 1.0;
/// The warning about hard soil stays this long after the claws last slipped, in seconds.
const WARNING: f32 = 1.5;

pub struct Gear {
    kit: Kit,
    /// How far the claws reach round the mole, in metres.
    reach: f32,
    /// The pieces of each section of footing, by their numbers in the simulation.
    footings: Vec<Vec<usize>>,
    weak_points: Vec<WeakPoint>,
    /// Points of the pipes and cables, each with its number in the simulation.
    utilities: Vec<(usize, SonarTarget)>,
    /// What the sonar can find in this step.
    targets: Vec<SonarTarget>,
    sounds: Vec<Heard>,
    /// Charges planted and gone off so far. All fuses are equally long, so the first one planted
    /// is the first to go off, and these numbers tell their sounds apart.
    planted: u32,
    exploded: u32,
    too_hard: Option<Hint>,
    warning_left: f32,
    steps: u32,
}

impl Gear {
    /// Puts the claws of the kit on the mole.
    pub fn new(kit: Kit, house: &House, sim: &mut Sim, tunnel_radius: f32) -> Self {
        let claws = kit.claws();
        let reach = tunnel_radius * claws.tunnel_width;
        sim.set_claws(Claws {
            speed: claws.dig_speed,
            hardness: claws.max_hardness.into(),
            radius: reach,
        });
        let mut gear = Self {
            kit,
            reach,
            footings: sections(sim),
            weak_points: Vec::new(),
            utilities: utilities(house),
            targets: Vec::new(),
            sounds: Vec::new(),
            planted: 0,
            exploded: 0,
            too_hard: None,
            warning_left: 0.0,
            steps: 0,
        };
        gear.look_at_footings(sim);
        gear
    }

    /// Follows a step of the simulation and of the guards.
    pub fn step(&mut self, sim: &mut Sim, guards: &mut Guards) {
        self.steps = self.steps.wrapping_add(1);
        self.warning_left -= STEP;
        for event in sim.events() {
            match *event {
                Event::Dug { at, .. } => self.kit.dug(at.to_array(), self.reach),
                Event::Exploded { at, radius, .. } => self.kit.dug(at.to_array(), radius),
                Event::TooHard { soil, .. } => self.warn_about(sim.soil().kinds()[soil].hardness),
                _ => {}
            }
        }
        if self.steps.is_multiple_of(LOOK_STEPS) {
            self.look_at_footings(sim);
        }

        let mole = sim.mole().position.to_array();
        for event in guards.events() {
            if let Happening::Footstep { strength } = event.what {
                let step = Footstep {
                    position: [event.at.x, event.at.y, event.at.z],
                    strength,
                    guard: kind(event.kind),
                };
                self.kit.feel_footstep(mole, step);
            }
        }

        if self.kit.sonar().is_some_and(|sonar| sonar.wave().is_some()) {
            self.find_targets(sim, guards);
        }
        self.kit.update(
            STEP,
            Surroundings {
                mole,
                sonar_targets: &self.targets,
                weak_points: &self.weak_points,
            },
        );
        for event in self.kit.drain_events() {
            match event {
                GearEvent::Noise(noise) => guards.hear(&noise),
                GearEvent::Blast(blast) => {
                    let at = Vector::from_array(blast.position);
                    sim.explode(at, blast.radius_m, blast.power);
                    self.sounds.push(Heard::LoopOff { id: self.exploded });
                    self.exploded += 1;
                }
            }
        }
    }

    /// Sends out a pulse from the mole.
    ///
    /// # Errors
    /// If there is no sonar or it is not ready yet.
    pub fn ping(&mut self, sim: &Sim, guards: &Guards) -> Result<(), UseError> {
        let mole = sim.mole().position.to_array();
        self.kit.ping(mole)?;
        self.find_targets(sim, guards);
        self.sounds.push(Heard::SonarPing);
        let answers: Vec<_> = self.answers(mole).collect();
        self.sounds.extend(answers);
        Ok(())
    }

    /// Leaves a charge where the mole is, and lights the fuse.
    ///
    /// # Errors
    /// If there are no explosives or none are left.
    pub fn plant_charge(&mut self, sim: &Sim) -> Result<(), UseError> {
        let at = sim.mole().position.to_array();
        self.kit.plant_charge(at)?;
        self.sounds.push(Heard::LoopOn {
            id: self.planted,
            sound: LoopSound::Fuse,
            at,
        });
        self.planted += 1;
        Ok(())
    }

    /// The nearest thing of each kind answers. The sound itself waits for the way there and back.
    fn answers(&self, mole: Position) -> impl Iterator<Item = Heard> + '_ {
        let level = self.kit.sonar().map(mole_gear::sonar::Sonar::level);
        let (range, guards) = level.map_or((0.0, false), |l| (l.range_m, l.shows_guards));
        [Answer::Foundation, Answer::Pipe, Answer::Guard]
            .into_iter()
            .filter(move |&answer| guards || answer != Answer::Guard)
            .filter_map(move |answer| {
                self.targets
                    .iter()
                    .filter(|target| sounds_like(target.kind) == answer)
                    .map(|target| (distance(mole, target.position), target.position))
                    .filter(|(away, _)| *away <= range)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, at)| Heard::SonarEcho { target: answer, at })
            })
    }

    fn find_targets(&mut self, sim: &Sim, guards: &Guards) {
        self.targets.clear();
        self.targets
            .extend(self.weak_points.iter().map(|point| SonarTarget {
                id: point.id,
                kind: EchoKind::Foundation,
                position: point.position,
            }));
        let whole = |utility: usize| sim.utilities()[utility].broken_at.is_none();
        let utilities = self.utilities.iter().filter(|(number, _)| whole(*number));
        self.targets.extend(utilities.map(|(_, target)| target));
        let guard = |guard: GuardView| SonarTarget {
            id: guard.id as u32,
            kind: EchoKind::Guard,
            position: [guard.at.x, guard.at.y, guard.at.z],
        };
        self.targets.extend(guards.squad().guards().map(guard));
    }

    /// Lists the footings that still stand on soil, and how much of that soil is gone.
    fn look_at_footings(&mut self, sim: &Sim) {
        self.weak_points.clear();
        for (id, section) in (0..).zip(&self.footings) {
            let mut middle = Vector::ZERO;
            let (mut held, mut cracks) = (0.0, 0.0_f32);
            let mut standing = 0.0;
            for &number in section {
                let share = soil_left(sim, number);
                if share > 0.0 {
                    middle += sim.pieces()[number].slab.pose.translation;
                    standing += 1.0;
                    held += share;
                    cracks = cracks.max(sim.piece_cracks(number));
                }
            }
            if standing > 0.0 {
                self.weak_points.push(WeakPoint {
                    id,
                    position: (middle / standing).to_array(),
                    strain: cracks.max(1.0 - held / section.len() as f32),
                });
            }
        }
    }

    fn warn_about(&mut self, hardness: u32) {
        let hardness = u8::try_from(hardness).unwrap_or(u8::MAX);
        if let DigRate::TooHard { needed_level } = self.kit.dig_rate(hardness) {
            self.too_hard = Some(Hint::SoilTooHard { needed_level });
            self.warning_left = WARNING;
        }
    }

    #[must_use]
    pub fn kit(&self) -> &Kit {
        &self.kit
    }

    /// What the player should know now.
    #[must_use]
    pub fn hint(&self) -> Option<Hint> {
        self.too_hard.filter(|_| self.warning_left > 0.0)
    }

    /// The pulse to draw.
    #[must_use]
    pub fn pulse(&self) -> Option<Sonar> {
        self.kit.sonar()?.wave().map(|wave| Sonar {
            from: wave.origin,
            radius: wave.radius_m,
        })
    }

    /// The planted charges to draw.
    pub fn charges(&self) -> impl Iterator<Item = Charge> + '_ {
        self.kit.explosives().into_iter().flat_map(|explosives| {
            let fuse = explosives.level().fuse_s;
            explosives.planted().iter().map(move |charge| Charge {
                position: charge.position,
                fuse: charge.fuse_left_s / fuse,
            })
        })
    }

    /// Hands over the sounds since the last call.
    pub fn take_sounds(&mut self) -> impl Iterator<Item = Heard> + '_ {
        self.sounds.drain(..)
    }
}

/// Groups the pieces of each footing that lie close together.
fn sections(sim: &Sim) -> Vec<Vec<usize>> {
    let mut sections: Vec<Vec<usize>> = Vec::new();
    let pieces = sim.pieces();
    for (number, piece) in pieces.iter().enumerate() {
        if piece.kind != PartKind::Footing || piece.feet.is_empty() {
            continue;
        }
        let near = sections.iter_mut().find(|section| {
            let first = &pieces[section[0]];
            let away = piece.slab.pose.translation - first.slab.pose.translation;
            first.part == piece.part && away.length() < SECTION
        });
        match near {
            Some(section) => section.push(number),
            None => sections.push(vec![number]),
        }
    }
    sections
}

/// Share of the soil under a footing that is still there. None once it has fallen.
fn soil_left(sim: &Sim, number: usize) -> f32 {
    let piece = &sim.pieces()[number];
    let moved = sim.piece_pose(number).translation - piece.slab.pose.translation;
    if moved.length() > FALLEN {
        return 0.0;
    }
    let stands = |foot: &&Vector| sim.soil().sample(**foot - Vector::Y * BELOW) >= 0.0;
    piece.feet.iter().filter(stands).count() as f32 / piece.feet.len() as f32
}

/// Points along every pipe and cable of the house, each with the number of its pipe or cable.
fn utilities(house: &House) -> Vec<(usize, SonarTarget)> {
    let mut targets = Vec::new();
    for (number, utility) in house.utilities.iter().enumerate() {
        let kind = match utility.kind {
            UtilityKind::WaterPipe => EchoKind::Pipe,
            UtilityKind::PowerCable => EchoKind::Cable,
        };
        for ends in utility.path.windows(2) {
            let [from, to] = [ends[0], ends[1]].map(Vector::from_array);
            let parts = ((to - from).length() / SPACING).ceil().max(1.0);
            for part in 0..parts as u32 {
                let target = SonarTarget {
                    id: targets.len() as u32,
                    kind,
                    position: from.lerp(to, (part as f32 + 0.5) / parts).to_array(),
                };
                targets.push((number, target));
            }
        }
    }
    targets
}

fn sounds_like(kind: EchoKind) -> Answer {
    match kind {
        EchoKind::Foundation => Answer::Foundation,
        EchoKind::Pipe | EchoKind::Cable => Answer::Pipe,
        EchoKind::Guard => Answer::Guard,
    }
}

fn kind(kind: mole_guards::GuardKind) -> GuardKind {
    match kind {
        mole_guards::GuardKind::Homeowner => GuardKind::Homeowner,
        mole_guards::GuardKind::Dog => GuardKind::Dog,
        mole_guards::GuardKind::Gardener => GuardKind::Gardener,
        mole_guards::GuardKind::PestController => GuardKind::PestController,
    }
}

/// A kit with these levels of equipment and the starting claws, for the tests of a level.
#[cfg(test)]
pub fn kit_with(house: &House, owned: &[(mole_gear::Equipment, u8)]) -> Kit {
    let balance = mole_gear::GearBalance::from_json(mole_levels::EQUIPMENT_JSON)
        .expect("the equipment loads");
    let mut loadout = mole_gear::equipment::Loadout::default();
    for &(equipment, level) in owned {
        loadout.set_level(equipment, level);
    }
    Kit::new(&balance, &loadout, crate::career::plot(house))
}

#[cfg(test)]
mod tests {
    use mole_gear::Equipment;
    use mole_levels::campaign;
    use mole_sim::SimBuilder;

    use super::*;
    use crate::{Intent, Level};

    fn play(number: usize, owned: &[(Equipment, u8)]) -> Level {
        let campaign = campaign().expect("the levels load");
        let house = &campaign.houses[number];
        Level::new(
            Sim::new(house, &campaign.rules),
            house,
            &campaign.rules,
            kit_with(house, owned),
            1,
        )
    }

    fn dig_towards(level: &mut Level, target: [f32; 3], seconds: f32) {
        for _ in 0..(seconds / STEP) as usize {
            let way = Vector::from_array(target) - level.sim().mole().eye();
            if way.length() < 0.5 {
                break;
            }
            level.step(&Intent {
                forward: 1.0,
                dig: true,
                yaw: way.x.atan2(-way.z),
                pitch: way.y.atan2(way.x.hypot(way.z)),
                ..Intent::default()
            });
        }
    }

    fn wait(level: &mut Level, seconds: f32) {
        for _ in 0..(seconds / STEP) as usize {
            level.step(&Intent::default());
        }
    }

    fn sounds(level: &mut Level) -> Vec<Heard> {
        level.gear_mut().take_sounds().collect()
    }

    /// Volume that these claws remove in two seconds, in cubic metres.
    fn dug_with(claws: u8) -> f32 {
        let mut level = play(0, &[(Equipment::Claws, claws)]);
        let mut dug = 0.0;
        for _ in 0..120 {
            level.step(&Intent {
                forward: 1.0,
                dig: true,
                pitch: -0.5,
                ..Intent::default()
            });
            for event in level.sim().events() {
                if let Event::Dug { volume, .. } = event {
                    dug += volume;
                }
            }
        }
        dug
    }

    #[test]
    fn better_claws_dig_wider() {
        let dug: Vec<f32> = (1..=4).map(dug_with).collect();
        assert!(dug.is_sorted_by(|a, b| a * 1.05 < *b), "{dug:?}");
    }

    #[test]
    fn soil_that_is_too_hard_says_which_claws_it_needs() {
        let campaign = campaign().expect("the levels load");
        let hard = campaign.houses.iter().position(|h| h.claws_needed == 3);
        let number = hard.expect("a house needs level 3 claws");
        let deep = |level: &mut Level| {
            let [x, z] = campaign.houses[number].start;
            dig_towards(level, [x, -8.0, z], 6.0);
            level.gear().hint()
        };
        let needed = Hint::SoilTooHard {
            needed_level: Some(3),
        };
        let mut level = play(number, &[]);
        assert_eq!(deep(&mut level), Some(needed));
        wait(&mut level, 2.0);
        assert_eq!(level.gear().hint(), None, "the warning goes away");
        assert_ne!(
            deep(&mut play(number, &[(Equipment::Claws, 3)])),
            Some(needed)
        );
    }

    #[test]
    fn the_map_shows_the_tunnel_and_forgets_a_footing_without_soil() {
        let mut level = play(0, &[(Equipment::Map, 1)]);
        let corner_is_marked = |level: &Level| {
            let marks = level.gear().kit().map().expect("owned").marks();
            marks
                .iter()
                .any(|mark| mark.position[0] < -2.0 && mark.position[2] > 1.0)
        };
        assert!(!corner_is_marked(&level), "it is too far away");
        dig_towards(&mut level, [-3.5, -1.2, 5.0], 5.0);
        assert!(corner_is_marked(&level));
        let map = level.gear().kit().map().expect("owned");
        assert!(map.revision() > 5, "the tunnel is on the map");
        dig_towards(&mut level, [-2.4, -1.0, 1.9], 4.0);
        dig_towards(&mut level, [0.0, -1.0, 1.9], 4.0);
        wait(&mut level, 0.5);
        assert!(!corner_is_marked(&level));
    }

    #[test]
    fn the_sensor_feels_the_homeowner_walk() {
        let mut level = play(1, &[(Equipment::VibrationSensor, 2)]);
        let mut felt = 0;
        for _ in 0..60 * 30 {
            level.step(&Intent::default());
            let mole = level.mole_position().to_array();
            let sensor = level.gear().kit().vibration_sensor().expect("owned");
            felt += sensor
                .tremors(mole, 0.0)
                .filter(|t| t.guard == Some(GuardKind::Homeowner) && t.bearing.is_some())
                .count();
        }
        assert!(felt > 0);
    }

    /// How worried the guards are, added up while the mole digs up to the house and stays there.
    fn alarm(owned: &[(Equipment, u8)]) -> f32 {
        let mut level = play(1, owned);
        let mut alarm = 0.0;
        for second in 0..20 {
            let side = if second % 2 == 0 { 1.0 } else { -1.0 };
            dig_towards(&mut level, [side, -1.5, -4.5], 1.0);
            alarm += level.guards().squad().alertness();
        }
        alarm
    }

    #[test]
    fn quiet_paws_alarm_the_guards_less() {
        let (loud, quiet) = (alarm(&[]), alarm(&[(Equipment::QuietPaws, 3)]));
        assert!(quiet < loud * 0.8, "{quiet} is not much less than {loud}");
    }

    #[test]
    fn a_pulse_finds_the_house_and_the_guards_hear_it() {
        let mut level = play(2, &[(Equipment::Sonar, 3)]);
        dig_towards(&mut level, [-4.0, -1.5, 5.0], 6.0);
        wait(&mut level, 3.0);
        let calm = level.guards().squad().alertness();
        assert_eq!(level.gear().pulse(), None);
        assert_eq!(level.ping(), Ok(()));
        assert!(matches!(level.ping(), Err(UseError::CoolingDown(_))));

        let heard = sounds(&mut level);
        assert_eq!(heard[0], Heard::SonarPing);
        for answer in [Answer::Foundation, Answer::Pipe, Answer::Guard] {
            let answers = heard
                .iter()
                .filter(|s| matches!(s, Heard::SonarEcho { target, .. } if *target == answer));
            assert_eq!(answers.count(), 1, "{answer:?}");
        }

        level.step(&Intent::default());
        assert!(level.gear().pulse().is_some());
        wait(&mut level, 1.2);
        let echoes = level.gear().kit().sonar().expect("owned").echoes();
        for kind in [EchoKind::Foundation, EchoKind::Pipe, EchoKind::Guard] {
            assert!(echoes.iter().any(|echo| echo.kind == kind), "{kind:?}");
        }
        assert!(level.guards().squad().alertness() > calm);
    }

    #[test]
    fn without_a_sonar_nothing_happens() {
        let mut level = play(0, &[]);
        assert_eq!(level.ping(), Err(UseError::NotOwned));
        assert_eq!(sounds(&mut level), []);
        assert_eq!(level.gear().pulse(), None);
    }

    #[test]
    fn a_charge_opens_a_hole_and_alarms_the_guards() {
        let mut level = play(1, &[(Equipment::Explosives, 1), (Equipment::Map, 1)]);
        dig_towards(&mut level, [0.0, -3.0, -6.0], 3.0);
        assert_eq!(level.plant_charge(), Ok(()));
        assert_eq!(level.plant_charge(), Err(UseError::NoCharges));
        let at = level.mole_position();
        let lit = Heard::LoopOn {
            id: 0,
            sound: LoopSound::Fuse,
            at: at.to_array(),
        };
        assert_eq!(sounds(&mut level), [lit]);
        let drawn: Vec<Charge> = level.gear().charges().collect();
        assert_eq!((drawn.len(), drawn[0].fuse), (1, 1.0));

        // Out of reach of the claws, and inside the 1.2 m of the charge.
        let beside = at + Vector::new(0.0, -0.9, 0.0);
        wait(&mut level, 4.5);
        assert!(level.sim().soil().sample(beside) > 0.0);
        let calm = level.guards().squad().alertness();
        wait(&mut level, 1.0);
        assert!(level.sim().soil().sample(beside) < 0.0);
        assert_eq!(level.gear().charges().count(), 0);
        assert!(level.guards().squad().alertness() > calm + 0.1);
        assert_eq!(sounds(&mut level), [Heard::LoopOff { id: 0 }]);
    }

    #[test]
    fn a_burning_fuse_empties_the_house_before_the_bang() {
        let mut level = play(2, &[(Equipment::Explosives, 1)]);
        let inside = |level: &Level| {
            let [[west, north], _, [east, south], _] =
                crate::career::outline(&campaign().expect("the levels load").houses[2]);
            let people = level.residents().people(1.0);
            people
                .filter(|p| (west..east).contains(&p.position[0]))
                .filter(|p| (north..south).contains(&p.position[2]))
                .count()
        };
        assert!(inside(&level) > 0);
        assert_eq!(level.plant_charge(), Ok(()));
        wait(&mut level, 4.9);
        assert_eq!(level.gear().charges().count(), 1, "the fuse still burns");
        assert_eq!(inside(&level), 0);
    }

    #[test]
    fn the_sonar_does_not_show_a_broken_pipe() {
        let campaign = campaign().expect("the levels load");
        let house = &campaign.houses[2];
        let kit = kit_with(house, &[(Equipment::Sonar, 3)]);
        let mut sim = Sim::new(house, &campaign.rules);
        let mut gear = Gear::new(kit, house, &mut sim, 1.0);
        let guards = Guards::new(house, &sim, 1);
        let mut pipes = |sim: &Sim| {
            gear.find_targets(sim, &guards);
            let targets = gear.targets.iter();
            targets.filter(|t| t.kind == EchoKind::Pipe).count()
        };
        assert!(pipes(&sim) > 10);
        let (_, at) = sim
            .nearest_utility(UtilityKind::WaterPipe, Vector::ZERO)
            .expect("the cottage has a pipe");
        sim.explode(at, 0.5, 0.0);
        sim.step(&mole_sim::Intent::default());
        assert_eq!(pipes(&sim), 0);
    }

    #[test]
    fn a_long_footing_has_a_few_marks_and_not_one_for_each_piece() {
        let campaign = campaign().expect("the levels load");
        for house in &campaign.houses {
            let sim = Sim::new(house, &campaign.rules);
            let footings = sim
                .pieces()
                .iter()
                .filter(|piece| piece.kind == PartKind::Footing && !piece.feet.is_empty());
            let sections = sections(&sim);
            let grouped: usize = sections.iter().map(Vec::len).sum();
            assert_eq!(grouped, footings.count(), "{}", house.id);
            assert!(sections.len() <= 60, "{}: {}", house.id, sections.len());
        }
    }

    #[test]
    fn a_house_built_again_forgets_charges_and_frightened_residents() {
        let campaign = campaign().expect("the levels load");
        let (house, rules) = (&campaign.houses[3], &campaign.rules);
        let owned = [(Equipment::Explosives, 1)];
        let again = |old: Level| {
            let mut builder = SimBuilder::again(old.into_sim());
            let sim = std::iter::repeat_with(|| builder.step(house, rules)).find_map(|sim| sim);
            let sim = sim.expect("the builder finishes");
            Level::new(sim, house, rules, kit_with(house, &owned), 1)
        };
        // Where everything is, several times until long after the fuse would have burnt.
        let story = |level: &mut Level| -> Vec<String> {
            let tell = |level: &mut Level| {
                let people: Vec<_> = level.residents().people(1.0).map(|p| p.position).collect();
                let charges = level.gear().charges().count();
                let sim = level.sim();
                let house = (sim.moving_bodies(), sim.strain().worst);
                let floods = sim.floods().len();
                wait(level, 1.0);
                format!(
                    "{people:?} {charges} {house:?} {floods} {:?}",
                    level.mole_position()
                )
            };
            (0..8).map(|_| tell(level)).collect()
        };
        let first = story(&mut play(3, &owned));

        let mut level = play(3, &owned);
        level.plant_charge().expect("there is one");
        wait(&mut level, 5.0);
        assert_eq!(level.plant_charge(), Err(UseError::NoCharges));
        // A second one is still in the soil when the player gives up.
        let mut level = again(level);
        level.plant_charge().expect("the charge is back");
        wait(&mut level, 1.0);
        let mut level = again(level);
        assert_eq!(story(&mut level), first);
    }

    #[test]
    fn long_pipes_and_cables_have_a_point_every_metre() {
        for house in &campaign().expect("the levels load").houses {
            let points = utilities(house);
            let length: f32 = house
                .utilities
                .iter()
                .flat_map(|utility| utility.path.windows(2))
                .map(|ends| distance(ends[0], ends[1]))
                .sum();
            assert!(points.len() as f32 >= length / SPACING, "{}", house.id);
            let ids = (0..).zip(&points).all(|(id, (_, point))| point.id == id);
            assert!(ids, "every point has its own number");
        }
    }
}
