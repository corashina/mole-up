//! What the HUD shows, and working out when it has to change.
//!
//! The game fills in a [`HudView`] every frame. [`HudValues`] rounds it to what
//! a player could actually see, so the page is only touched when something
//! visible changed.

use mole_gear::Kit;
use mole_gear::equipment::Equipment;
use mole_gear::geometry::Position;
use mole_gear::kit::UseError;
use mole_gear::vibration::{GuardKind, Tremor};

/// Times the guards may catch the mole before it is thrown out.
pub const LIVES: u8 = 3;
/// Steps a cooldown is shown in.
pub const COOLDOWN_STEPS: u8 = 32;
/// Steps the strength of a tremor is shown in.
pub const TREMOR_STEPS: u8 = 20;
/// Tremors shown at once.
pub const MAX_TREMOR_MARKS: usize = 4;
/// Footsteps closer together than this look like one mark.
const SAME_DIRECTION_DEG: i16 = 20;

/// How worked up the guards are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum AlertStage {
    Calm,
    Curious,
    Alert,
    Hunting,
}

/// How close the house is to breaking somewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Strain {
    Solid,
    Creaking,
    Cracking,
    Breaking,
}

impl Strain {
    /// The stage for the most strained joint, where 1 is its limit. A joint
    /// wears out above 0.85, so that is where it turns urgent.
    pub fn new(strain: f32) -> Self {
        match strain {
            s if s >= 0.85 => Self::Breaking,
            s if s >= 0.6 => Self::Cracking,
            s if s >= 0.3 => Self::Creaking,
            _ => Self::Solid,
        }
    }
}

/// A short line at the bottom of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    /// These claws can't dig this. Holds the claws level that could, if any.
    SoilTooHard {
        /// Lowest claws level that would do.
        needed_level: Option<u8>,
    },
    /// A large fall is seconds away. Time to go up and watch.
    HouseFalling,
    /// Enough has collapsed to win. Shown by itself once it has.
    TargetReached,
    /// The whole house is down. Shown by itself once it is.
    NothingLeft,
    /// A charge is about to go off. Shown by itself while one is planted.
    ChargeTicking {
        /// Whole seconds left.
        seconds: u8,
    },
    /// The player reached for something they haven't bought.
    NotOwned(Equipment),
    /// Sonar is still recharging.
    SonarNotReady,
    /// All charges are used up.
    NoCharges,
}

impl Hint {
    /// Explains why a device did nothing.
    /// `None` for a fault in the game that the player can't do anything about.
    pub fn for_use_error(equipment: Equipment, error: UseError) -> Option<Self> {
        match error {
            UseError::NotOwned => Some(Self::NotOwned(equipment)),
            UseError::CoolingDown(_) => Some(Self::SonarNotReady),
            UseError::NoCharges => Some(Self::NoCharges),
            UseError::BadPosition => None,
        }
    }
}

/// Everything the HUD needs to know about this frame.
#[derive(Debug, Clone, Copy)]
pub struct HudView<'a> {
    /// Times the mole can still be caught, 0 to [`LIVES`].
    pub hits_left: u8,
    /// How worked up the guards are, 0 to 1.
    pub alertness: f32,
    /// The same as a stage. The guards' rules decide where one begins.
    pub stage: AlertStage,
    /// How much of the house has collapsed, 0 to 1.
    pub collapsed: f32,
    /// How much has to collapse to win, 0 to 1.
    pub target: f32,
    /// Load on the most strained joint still holding, where 1 is its limit.
    pub strain: f32,
    /// How deep the mole is.
    pub depth_m: f32,
    /// Something to say for as long as it is true. For a one-off, use
    /// `Ui::flash_hint`.
    pub hint: Option<Hint>,
    /// Where the mole is.
    pub mole: Position,
    /// Where it looks, as in `mole_gear`.
    pub heading: f32,
    /// Corners of the house as `[x, z]`, drawn on the map.
    pub house_outline: &'a [[f32; 2]],
    /// The equipment. Sonar, map, sensor and charges are read from here.
    pub kit: &'a Kit,
}

impl HudView<'_> {
    /// Whether enough has collapsed. Goes by the whole percent the player sees.
    pub fn is_won(&self) -> bool {
        percent(self.collapsed) >= percent(self.target)
    }
}

/// A footstep on the edge of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TremorMark {
    /// Direction, 0 ahead and positive to the right.
    pub degrees: i16,
    /// 1 to [`TREMOR_STEPS`].
    pub strength: u8,
    /// Who it is, if the sensor can tell.
    pub guard: Option<GuardKind>,
}

/// What the vibration sensor shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TremorMarks {
    /// Footsteps with a direction.
    pub marks: [Option<TremorMark>; MAX_TREMOR_MARKS],
    /// Strongest footstep without one, 0 to [`TREMOR_STEPS`].
    pub shiver: u8,
}

impl TremorMarks {
    /// Joins the footsteps of one walk into one mark, so a guard running past
    /// doesn't fill the screen.
    pub fn new(tremors: impl Iterator<Item = Tremor>) -> Self {
        let mut shown = Self::default();
        for tremor in tremors {
            let strength = steps(tremor.intensity, TREMOR_STEPS);
            if strength == 0 {
                continue;
            }
            let Some(bearing) = tremor.bearing else {
                shown.shiver = shown.shiver.max(strength);
                continue;
            };
            shown.add(TremorMark {
                degrees: bearing.to_degrees().round() as i16,
                strength,
                guard: tremor.guard,
            });
        }
        shown
    }

    fn add(&mut self, mark: TremorMark) {
        let same_walk = |other: &TremorMark| {
            let turn = (other.degrees - mark.degrees).rem_euclid(360);
            other.guard == mark.guard && turn.min(360 - turn) <= SAME_DIRECTION_DEG
        };
        let slot = self
            .marks
            .iter()
            .position(|slot| slot.as_ref().is_some_and(same_walk))
            .or_else(|| self.marks.iter().position(Option::is_none));
        let slot = match slot {
            Some(index) => &mut self.marks[index],
            // All slots are busy: the faintest one makes room.
            None => match self.marks.iter_mut().min_by_key(|s| s.map(|m| m.strength)) {
                Some(faintest) => faintest,
                None => return,
            },
        };
        if slot.is_none_or(|old| old.strength <= mark.strength) {
            *slot = Some(mark);
        }
    }
}

/// A [`HudView`] rounded to what the player can see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudValues {
    /// Lives left.
    pub hits_left: u8,
    /// Stage of the guards.
    pub stage: AlertStage,
    /// Alertness, 0 to 100.
    pub alert_percent: u8,
    /// Collapsed part, 0 to 100.
    pub collapse_percent: u8,
    /// Part needed to win, 0 to 100.
    pub target_percent: u8,
    /// How close the house is to breaking.
    pub strain: Strain,
    /// Depth in tenths of a metre.
    pub depth_dm: u16,
    /// How much of the sonar cooldown is left, 0 to [`COOLDOWN_STEPS`].
    /// `None` if there is no sonar.
    pub sonar_wait: Option<u8>,
    /// Whether the mole has a map.
    pub has_map: bool,
    /// Charges left, or `None` without explosives.
    pub charges: Option<u8>,
    /// The line at the bottom.
    pub hint: Option<Hint>,
    /// Footsteps felt.
    pub tremors: TremorMarks,
}

impl HudValues {
    /// Rounds a view. `flash` is a one-off hint, which only shows when nothing
    /// more urgent does.
    pub fn new(view: &HudView<'_>, flash: Option<Hint>) -> Self {
        let kit = view.kit;
        Self {
            hits_left: view.hits_left.min(LIVES),
            stage: view.stage,
            alert_percent: percent(view.alertness),
            collapse_percent: percent(view.collapsed),
            target_percent: percent(view.target),
            strain: Strain::new(view.strain),
            depth_dm: (view.depth_m * 10.0).round() as u16,
            sonar_wait: kit.sonar().map(|sonar| {
                let left = sonar.cooldown_left_s() / sonar.level().cooldown_s;
                // Rounded up, so it only reads ready when it is.
                (left.clamp(0.0, 1.0) * f32::from(COOLDOWN_STEPS)).ceil() as u8
            }),
            has_map: kit.map().is_some(),
            charges: kit.explosives().map(|e| e.charges_left()),
            hint: most_urgent([view.hint, ticking_charge(kit), flash, winning(view)]),
            tremors: kit
                .vibration_sensor()
                .map(|sensor| TremorMarks::new(sensor.tremors(view.mole, view.heading)))
                .unwrap_or_default(),
        }
    }

    /// Whether a value differs from what is on screen now.
    pub fn changed<T: PartialEq>(&self, shown: Option<&Self>, value: fn(&Self) -> T) -> bool {
        shown.is_none_or(|shown| value(shown) != value(self))
    }
}

fn winning(view: &HudView<'_>) -> Option<Hint> {
    let hint = if percent(view.collapsed) == 100 {
        Hint::NothingLeft
    } else {
        Hint::TargetReached
    };
    view.is_won().then_some(hint)
}

fn ticking_charge(kit: &Kit) -> Option<Hint> {
    let planted = kit.explosives()?.planted();
    let soonest = planted.iter().map(|c| c.fuse_left_s).reduce(f32::min)?;
    Some(Hint::ChargeTicking {
        seconds: soonest.ceil() as u8,
    })
}

fn most_urgent(hints: [Option<Hint>; 4]) -> Option<Hint> {
    let urgency = |hint: &Hint| match hint {
        Hint::ChargeTicking { .. } => 3,
        Hint::HouseFalling => 2,
        // Stays up for the rest of the level, so anything new goes before it.
        Hint::TargetReached | Hint::NothingLeft => 0,
        _ => 1,
    };
    // `max_by_key` keeps the last of equals and the game's hint comes first,
    // so walk backwards.
    hints.into_iter().rev().flatten().max_by_key(urgency)
}

/// Whole percent, rounded down so a win never shows too early. The tiny extra
/// makes 0.7 read as 70, which a float would otherwise miss.
pub fn percent(part: f32) -> u8 {
    (part.clamp(0.0, 1.0) * 100.0 + 1e-3) as u8
}

fn steps(part: f32, count: u8) -> u8 {
    (part.clamp(0.0, 1.0) * f32::from(count)).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text;
    use mole_gear::equipment::Loadout;
    use mole_gear::kit::Surroundings;
    use mole_gear::map::Plot;
    use mole_gear::vibration::Footstep;
    use mole_gear::{GearBalance, Kit};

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

    fn view(kit: &Kit) -> HudView<'_> {
        HudView {
            hits_left: 3,
            alertness: 0.2,
            stage: AlertStage::Calm,
            collapsed: 0.5,
            target: 0.7,
            strain: 0.1,
            depth_m: 1.8,
            hint: None,
            mole: [0.0; 3],
            heading: 0.0,
            house_outline: &[],
            kit,
        }
    }

    fn wait(kit: &mut Kit, seconds: f32) {
        let nothing = Surroundings {
            mole: [0.0; 3],
            sonar_targets: &[],
            weak_points: &[],
        };
        for _ in 0..(seconds / 0.05).round() as u32 {
            kit.update(0.05, nothing);
        }
    }

    fn tremor(degrees: f32, intensity: f32) -> Tremor {
        Tremor {
            intensity,
            bearing: Some(degrees.to_radians()),
            guard: None,
        }
    }

    #[test]
    fn change_too_small_to_see_is_no_change() {
        let kit = kit(&[]);
        let shown = HudValues::new(&view(&kit), None);
        let next = HudView {
            alertness: 0.2004,
            collapsed: 0.5004,
            depth_m: 1.804,
            mole: [0.01, 0.0, 0.0],
            heading: 0.01,
            ..view(&kit)
        };
        assert_eq!(HudValues::new(&next, None), shown);
    }

    #[test]
    fn only_the_value_that_moved_is_reported() {
        let kit = kit(&[]);
        let shown = HudValues::new(&view(&kit), None);
        let next = HudView {
            hits_left: 2,
            ..view(&kit)
        };
        let next = HudValues::new(&next, None);
        assert!(next.changed(Some(&shown), |v| v.hits_left));
        assert!(!next.changed(Some(&shown), |v| v.collapse_percent));
    }

    #[test]
    fn first_frame_changes_everything() {
        let kit = kit(&[]);
        assert!(HudValues::new(&view(&kit), None).changed(None, |v| v.hits_left));
    }

    #[test]
    fn target_is_not_reached_a_moment_too_early() {
        assert_eq!((percent(0.6999), percent(0.7)), (69, 70));
    }

    #[test]
    fn winning_says_so_until_something_else_comes_up() {
        let kit = kit(&[]);
        let won = HudView {
            collapsed: 0.7,
            ..view(&kit)
        };
        assert_eq!(HudValues::new(&won, None).hint, Some(Hint::TargetReached));
        let flash = Some(Hint::NoCharges);
        assert_eq!(HudValues::new(&won, flash).hint, flash);
        let all = HudView {
            collapsed: 1.0,
            ..won
        };
        assert_eq!(HudValues::new(&all, None).hint, Some(Hint::NothingLeft));
    }

    #[test]
    fn nonsense_numbers_show_as_zero() {
        assert_eq!(percent(f32::NAN), 0);
    }

    #[test]
    fn new_mole_has_no_tool_slots() {
        let kit = kit(&[]);
        let values = HudValues::new(&view(&kit), None);
        assert_eq!(
            (values.sonar_wait, values.has_map, values.charges),
            (None, false, None)
        );
    }

    #[test]
    fn sonar_only_reads_ready_when_it_is() {
        let mut kit = kit(&[(Equipment::Sonar, 1)]);
        kit.ping([0.0; 3]).unwrap();
        wait(&mut kit, 7.9);
        assert_eq!(HudValues::new(&view(&kit), None).sonar_wait, Some(1));
        wait(&mut kit, 0.2);
        assert_eq!(HudValues::new(&view(&kit), None).sonar_wait, Some(0));
    }

    #[test]
    fn planted_charge_counts_down_by_itself() {
        let mut kit = kit(&[(Equipment::Explosives, 1)]);
        kit.plant_charge([0.0; 3]).unwrap();
        wait(&mut kit, 1.5);
        assert_eq!(
            HudValues::new(&view(&kit), Some(Hint::NoCharges)).hint,
            Some(Hint::ChargeTicking { seconds: 3 })
        );
    }

    #[test]
    fn lasting_hint_beats_a_one_off() {
        let kit = kit(&[]);
        let soil = Hint::SoilTooHard {
            needed_level: Some(2),
        };
        let view = HudView {
            hint: Some(soil),
            ..view(&kit)
        };
        assert_eq!(
            HudValues::new(&view, Some(Hint::NoCharges)).hint,
            Some(soil)
        );
    }

    #[test]
    fn steps_of_one_walk_become_one_mark() {
        let shown = TremorMarks::new([tremor(40.0, 0.3), tremor(50.0, 0.8)].into_iter());
        let marks: Vec<_> = shown.marks.into_iter().flatten().collect();
        assert_eq!(
            marks,
            [TremorMark {
                degrees: 50,
                strength: 16,
                guard: None
            }]
        );
    }

    #[test]
    fn steps_either_side_of_behind_become_one_mark() {
        let shown = TremorMarks::new([tremor(175.0, 0.5), tremor(-178.0, 0.5)].into_iter());
        assert_eq!(shown.marks.into_iter().flatten().count(), 1);
    }

    #[test]
    fn faintest_mark_makes_room_when_all_are_busy() {
        let walks = [0.0, 60.0, 120.0, -60.0].map(|degrees| tremor(degrees, 0.5));
        let faint = tremor(-120.0, 0.1);
        let strong = tremor(-120.0, 0.9);
        let shown = TremorMarks::new(walks.into_iter().chain([faint, strong]));
        assert!(
            shown
                .marks
                .into_iter()
                .flatten()
                .any(|m| m.degrees == -120 && m.strength == 18)
        );
    }

    #[test]
    fn basic_sensor_only_shivers() {
        let mut kit = kit(&[(Equipment::VibrationSensor, 1)]);
        let step = Footstep {
            position: [4.0, 0.0, 0.0],
            strength: 1.0,
            guard: GuardKind::Homeowner,
        };
        kit.feel_footstep([0.0; 3], step);
        let tremors = HudValues::new(&view(&kit), None).tremors;
        assert_eq!((tremors.shiver, tremors.marks), (10, [None; 4]));
    }

    #[test]
    fn fallen_house_no_longer_stands_firm() {
        let kit = kit(&[]);
        let state = |collapsed, strain| {
            let view = HudView {
                collapsed,
                strain,
                ..view(&kit)
            };
            text::house_state(&HudValues::new(&view, None))
        };
        assert_eq!(state(0.0, 0.1), "Standing firm");
        assert_eq!(state(0.4, 0.1), "The rest holds");
        assert_eq!(state(0.4, 0.9), "About to go");
        assert_eq!(state(1.0, 0.0), "Nothing left");
        assert_eq!(state(1.0, 0.9), "Nothing left");
    }
}
