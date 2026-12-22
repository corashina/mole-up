//! The numbers that make each guard feel different. Tune the game here.

use crate::events::{Action, GuardKind};

/// Senses and legs of one kind of guard. Distances in metres, speeds in metres per second.
pub(crate) struct Profile {
    pub ears: f32,
    pub feet: f32,
    pub sight: f32,
    /// How far they can smell the mole. Every metre of soil above it counts as 1.5 more metres.
    /// 0 for people.
    pub smell: f32,
    pub walk: f32,
    pub run: f32,
    pub stride: f32,
    pub footfall: f32,
}

impl GuardKind {
    pub(crate) fn profile(self) -> Profile {
        match self {
            Self::Homeowner => Profile {
                ears: 1.0,
                feet: 0.8,
                sight: 12.0,
                smell: 0.0,
                walk: 1.4,
                run: 3.0,
                stride: 0.8,
                footfall: 0.7,
            },
            Self::Dog => Profile {
                ears: 1.8,
                feet: 1.2,
                sight: 9.0,
                smell: 3.5,
                walk: 1.8,
                run: 4.5,
                stride: 0.6,
                footfall: 0.3,
            },
            Self::Gardener => Profile {
                ears: 0.8,
                feet: 1.0,
                sight: 11.0,
                smell: 0.0,
                walk: 1.2,
                run: 2.5,
                stride: 0.75,
                footfall: 0.6,
            },
            Self::PestController => Profile {
                ears: 0.7,
                feet: 0.7,
                sight: 11.0,
                smell: 0.0,
                walk: 1.1,
                run: 2.1,
                stride: 0.7,
                footfall: 0.9,
            },
        }
    }
}

/// Timing and reach of one action. Times in seconds, distances in metres.
pub(crate) struct Moveset {
    /// Warning the player gets.
    pub windup: f32,
    /// How long the action itself lasts.
    pub active: f32,
    /// How long the guard needs to catch their breath.
    pub recover: f32,
    /// Time before the same guard can do it again.
    pub cooldown: f32,
    /// How close the guard must stand to the target. Water and smoke also work from further away
    /// once the guard is as close as the walls allow.
    pub range: f32,
    /// How far from the target the mole is still affected.
    pub radius: f32,
    /// Deepest the action reaches.
    pub depth: f32,
}

impl Action {
    pub(crate) fn moveset(self) -> Moveset {
        let (windup, active, recover, cooldown, range, radius, depth) = match self {
            Self::Whack => (1.0, 0.1, 1.2, 2.5, 1.6, 0.9, 1.0),
            Self::Pounce => (0.5, 0.1, 1.2, 2.0, 2.5, 0.8, 0.3),
            Self::DigDown => (0.7, 1.5, 1.5, 5.0, 3.0, 0.8, 1.8),
            Self::Hose => (1.0, 4.0, 1.0, 9.0, 4.0, 3.0, 4.0),
            Self::SetTrap => (1.5, 0.0, 0.5, 8.0, 1.5, 0.6, 1.5),
            Self::Scan => (0.8, 0.4, 0.4, 7.0, 6.0, 6.0, 3.0),
            Self::Smoke => (1.2, 1.5, 1.0, 20.0, 6.0, 3.5, 4.0),
        };
        Moveset {
            windup,
            active,
            recover,
            cooldown,
            range,
            radius,
            depth,
        }
    }

    /// Actions that hurt the moment they land. Only one guard at a time may do these.
    pub(crate) fn is_strike(self) -> bool {
        matches!(self, Self::Whack | Self::Pounce | Self::DigDown)
    }

    /// Actions that fill the ground with something. These take turns too, so the mole always
    /// has clean tunnels to flee into.
    pub(crate) fn is_cloud(self) -> bool {
        matches!(self, Self::Hose | Self::Smoke)
    }
}

/// Suspicion at which a guard gets curious or alert, and where they calm down again. The gaps
/// stop guards from flickering between moods.
pub(crate) const CURIOUS: (f32, f32) = (0.30, 0.18);
pub(crate) const ALERT: (f32, f32) = (0.65, 0.45);

/// Seconds a guard stops and listens before going to look.
pub(crate) const NOTICE_SECONDS: f32 = 0.6;
/// Seconds without a clue before suspicion starts to fade, and how much fades per second.
pub(crate) const CALM_DELAY: f32 = 2.0;
pub(crate) const CALM_RATE: f32 = 0.05;

/// Share of heard suspicion that also raises the alarm of the whole house.
pub(crate) const ALARM_SHARE: f32 = 0.05;
pub(crate) const ALARM_PER_HIT: f32 = 0.10;
pub(crate) const ALARM_FADE: f32 = 0.004;
/// Lowest the alarm can fall once the house is fully collapsed.
pub(crate) const ALARM_FROM_DAMAGE: f32 = 0.5;

/// Distance at which a bark or shout reaches the others.
pub(crate) const SHOUT_RANGE: f32 = 15.0;
/// How fast the mole must move for the ground to stir or a scanner to find it.
pub(crate) const STILL_SPEED: f32 = 0.4;
/// Depth at which the lawn visibly heaves above a moving mole.
pub(crate) const MOUND_DEPTH: f32 = 0.6;

/// While digging, the dog follows a scent this close, at this many metres per second. A mole that
/// keeps moving outruns it.
pub(crate) const DIG_SCENT: f32 = 2.0;
pub(crate) const DIG_FOLLOW_SPEED: f32 = 0.5;

pub(crate) const MAX_HITS: u32 = 3;
/// Seconds after a hit when nothing can hurt the mole and nobody starts a new strike.
pub(crate) const MERCY_SECONDS: f32 = 3.0;

pub(crate) const MAX_TRAPS: usize = 4;
/// Seconds of clear air after water or smoke before anyone pours in more.
pub(crate) const CLOUD_PAUSE: f32 = 6.0;
/// Seconds before a new trap can snap, so it never springs on a mole already standing there.
pub(crate) const TRAP_ARM_SECONDS: f32 = 1.5;
/// Seconds water and smoke stay in the ground, and how long the mole can bear them.
pub(crate) const WATER: (f32, f32) = (5.0, 2.4);
pub(crate) const SMOKE: (f32, f32) = (7.0, 4.0);
