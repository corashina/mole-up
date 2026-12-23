//! The catalogue: every sound effect, how loud it is, and how many versions of it exist.

use crate::dsp::{Biquad, Rng, SR, fade_out, samples};
use crate::synth::{digging, fight, gear, guards, house, neighbour, residents};

/// How a sound sits in the mix.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// Loudness of its loudest moment, in dB below full scale, as heard from one metre away.
    pub loudness: f32,
    /// Number of different versions. Repeats never use the same one twice in a row.
    pub takes: u8,
    /// Distance in metres at which it has lost half its strength.
    pub reach: f32,
    /// 2 must be heard, 1 matters, 0 is texture. Texture gives way when a lot is going on.
    pub priority: u8,
    /// Shortest time between two starts, in seconds.
    pub gap: f32,
    /// Random pitch change, as a fraction either way.
    pub vary: f32,
    /// True if it runs until it is stopped.
    pub looping: bool,
}

const fn spec(loudness: f32, takes: u8, reach: f32, priority: u8, gap: f32, vary: f32) -> Spec {
    Spec {
        loudness,
        takes,
        reach,
        priority,
        gap,
        vary,
        looping: false,
    }
}

const fn endless(loudness: f32, reach: f32, priority: u8) -> Spec {
    Spec {
        loudness,
        takes: 1,
        reach,
        priority,
        gap: 0.0,
        vary: 0.0,
        looping: true,
    }
}

macro_rules! sounds {
    ($($(#[$doc:meta])* $name:ident = $label:literal, $spec:expr, $make:expr;)*) => {
        /// Every sound effect in the game.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Sound { $($(#[$doc])* $name,)* }

        impl Sound {
            /// Every sound, in the order of `self as usize`.
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            /// Name in plain words.
            #[must_use]
            pub const fn label(self) -> &'static str {
                match self { $(Self::$name => $label,)* }
            }

            /// Mix settings.
            #[must_use]
            pub const fn spec(self) -> Spec {
                match self { $(Self::$name => $spec,)* }
            }

            fn generate(self, rng: &mut Rng) -> Vec<f32> {
                let make: fn(&mut Rng) -> Vec<f32> = match self { $(Self::$name => $make,)* };
                make(rng)
            }
        }
    };
}

sounds! {
    /// Claws in topsoil.
    DigTopsoil = "Dig topsoil", spec(-23.0, 5, 5.0, 1, 0.05, 0.06), digging::topsoil;
    /// Claws in clay.
    DigClay = "Dig clay", spec(-23.0, 5, 5.0, 1, 0.05, 0.06), digging::clay;
    /// Claws in mud, which is flooded soil.
    DigMud = "Dig mud", spec(-23.0, 5, 5.0, 1, 0.05, 0.06), digging::mud;
    /// Claws in sand.
    DigSand = "Dig sand", spec(-25.0, 5, 5.0, 1, 0.05, 0.06), digging::sand;
    /// Claws in gravel.
    DigGravel = "Dig gravel", spec(-22.0, 5, 6.0, 1, 0.05, 0.06), digging::gravel;
    /// Claws in rock.
    DigRock = "Dig rock", spec(-21.0, 5, 7.0, 1, 0.05, 0.05), digging::rock;
    /// The claws are too weak for this.
    DigBlocked = "Too hard to dig", spec(-21.0, 2, 6.0, 1, 0.12, 0.03), digging::blocked;
    /// Dirt falls from a tunnel roof.
    DirtFall = "Dirt falls", spec(-26.0, 3, 4.0, 0, 0.15, 0.08), digging::dirt_fall;
    /// The mole crawls.
    Crawl = "Crawl", spec(-32.0, 5, 3.0, 0, 0.12, 0.08), digging::crawl;
    /// The mole breaks through the lawn.
    Surface = "Pop out of the lawn", spec(-20.0, 2, 6.0, 1, 0.3, 0.04), digging::surface;
    /// The mole is hit.
    MoleHurt = "Mole is hit", spec(-18.0, 3, 6.0, 2, 0.3, 0.04), digging::mole_hurt;
    /// The mole is pleased.
    MoleHappy = "Mole is pleased", spec(-22.0, 2, 6.0, 1, 0.3, 0.04), digging::mole_happy;

    /// First warning: the house shifts a little.
    CreakSoft = "Creak, mild", spec(-23.0, 3, 14.0, 2, 0.4, 0.06), |r| house::creak(r, 0.1);
    /// Second warning.
    CreakLoud = "Creak, strained", spec(-19.0, 3, 16.0, 2, 0.4, 0.06), |r| house::creak(r, 0.55);
    /// Third warning.
    CreakUrgent = "Creak, about to go", spec(-16.0, 3, 20.0, 2, 0.3, 0.06), |r| house::creak(r, 1.0);
    /// Last warning: the whole house moans.
    Groan = "House groans", spec(-15.0, 2, 24.0, 2, 2.5, 0.05), house::groan;
    /// Plaster dust trickles.
    Dust = "Dust trickles", spec(-34.0, 3, 6.0, 0, 0.4, 0.08), house::dust;
    /// Timber breaks.
    WoodBreak = "Beam snaps", spec(-15.0, 5, 12.0, 2, 0.03, 0.12), house::wood_break;
    /// Timber lands.
    WoodHit = "Wood lands", spec(-18.0, 5, 10.0, 0, 0.02, 0.15), house::wood_hit;
    /// Brick breaks or lands.
    Brick = "Brick", spec(-17.0, 4, 10.0, 0, 0.02, 0.12), |r| house::masonry(r, 0.0);
    /// Foundation stone breaks or lands.
    Stone = "Stone", spec(-16.0, 4, 11.0, 0, 0.02, 0.1), house::stone;
    /// Concrete breaks or lands.
    Concrete = "Concrete", spec(-15.0, 4, 12.0, 0, 0.03, 0.1), |r| house::masonry(r, 1.0);
    /// A window breaks.
    Glass = "Glass", spec(-19.0, 4, 11.0, 1, 0.05, 0.08), house::glass;
    /// Metal lands.
    Metal = "Metal", spec(-20.0, 3, 11.0, 0, 0.05, 0.1), house::metal;
    /// A roof tile breaks.
    RoofTile = "Roof tile", spec(-19.0, 5, 9.0, 0, 0.02, 0.12), house::tile;
    /// A wall or a room comes down.
    CollapseSmall = "Part of the house falls", spec(-11.0, 3, 26.0, 2, 0.35, 0.06), |r| house::collapse(r, 0.2);
    /// The house comes down.
    CollapseBig = "The house falls", spec(-8.0, 2, 40.0, 2, 0.6, 0.04), |r| house::collapse(r, 1.0);
    /// Everything that is still moving.
    Rumble = "Rumble", endless(-15.0, 40.0, 2), house::rumble;
    /// A water pipe bursts.
    PipeBurst = "Water pipe bursts", spec(-16.0, 1, 12.0, 2, 0.3, 0.03), house::pipe_burst;
    /// Water runs into a tunnel.
    Water = "Water runs", endless(-25.0, 6.0, 1), house::water;
    /// A power cable is cut.
    CableSnap = "Power cable is cut", spec(-16.0, 2, 12.0, 2, 0.3, 0.03), house::cable_snap;
    /// The cut cable sparks.
    CableArc = "Cable sparks", endless(-27.0, 5.0, 1), house::cable_arc;
    /// The lights go out.
    PowerDown = "Lights go out", spec(-20.0, 1, 30.0, 2, 1.0, 0.0), house::power_down;

    /// The homeowner walks.
    StepHomeowner = "Homeowner walks", spec(-19.0, 5, 9.0, 2, 0.08, 0.05), guards::step_homeowner;
    /// The dog walks.
    StepDog = "Dog runs", spec(-22.0, 5, 8.0, 2, 0.05, 0.06), guards::step_dog;
    /// The gardener walks.
    StepGardener = "Gardener walks", spec(-20.0, 5, 9.0, 2, 0.08, 0.05), guards::step_gardener;
    /// The pest controller walks.
    StepPestController = "Pest controller walks", spec(-19.0, 5, 9.0, 2, 0.08, 0.05), guards::step_pest_controller;
    /// A stamp or a heavy blow lands.
    Stomp = "Stomp", spec(-13.0, 3, 14.0, 2, 0.15, 0.05), guards::stomp;
    /// A blow misses.
    Swing = "Swing", spec(-22.0, 2, 7.0, 1, 0.1, 0.08), guards::swing;
    /// The homeowner wonders.
    HomeownerHm = "Homeowner: hm?", spec(-22.0, 2, 13.0, 2, 0.5, 0.04), |r| guards::voice_homeowner(r, 0);
    /// The homeowner shouts.
    HomeownerHey = "Homeowner: hey!", spec(-17.0, 2, 16.0, 2, 0.5, 0.04), |r| guards::voice_homeowner(r, 1);
    /// The homeowner sees the house fall.
    HomeownerDespair = "Homeowner: my house!", spec(-15.0, 2, 22.0, 2, 2.0, 0.04), |r| guards::voice_homeowner(r, 2);
    /// The gardener wonders.
    GardenerHm = "Gardener: oh?", spec(-22.0, 2, 13.0, 2, 0.5, 0.04), |r| guards::voice_gardener(r, 0);
    /// The gardener shouts.
    GardenerHey = "Gardener: there!", spec(-17.0, 2, 16.0, 2, 0.5, 0.04), |r| guards::voice_gardener(r, 1);
    /// The pest controller wonders.
    PestHm = "Pest controller: hmm", spec(-22.0, 2, 13.0, 2, 0.5, 0.04), |r| guards::voice_pest_controller(r, 0);
    /// The pest controller has found the mole.
    PestHey = "Pest controller: target!", spec(-17.0, 2, 16.0, 2, 0.5, 0.04), |r| guards::voice_pest_controller(r, 1);
    /// The dog suspects something.
    DogWuf = "Dog: wuf", spec(-22.0, 2, 13.0, 2, 0.4, 0.04), |r| guards::bark(r, false);
    /// The dog barks.
    DogBark = "Dog barks", spec(-15.0, 3, 18.0, 2, 0.4, 0.04), |r| guards::bark(r, true);
    /// The homeowner is about to strike.
    WindupHomeowner = "Homeowner about to swing", spec(-15.0, 1, 13.0, 2, 0.2, 0.0), guards::windup_homeowner;
    /// The dog is about to lunge.
    WindupDog = "Dog about to lunge", spec(-15.0, 1, 13.0, 2, 0.2, 0.0), guards::windup_dog;
    /// The gardener is about to spray.
    WindupGardener = "Gardener about to spray", spec(-15.0, 1, 13.0, 2, 0.2, 0.0), guards::windup_gardener;
    /// The pest controller is about to pump smoke.
    WindupPest = "Pest controller about to spray", spec(-15.0, 1, 13.0, 2, 0.2, 0.0), guards::windup_pest_controller;
    /// A guard sees stars.
    Dazed = "Guard is dazed", spec(-23.0, 1, 9.0, 1, 0.5, 0.03), guards::dazed;
    /// The dog has a scent.
    Sniff = "Dog sniffs", endless(-23.0, 7.0, 2), guards::sniff;
    /// Somebody digs down to you.
    DigFromAbove = "Digging from above", endless(-18.0, 8.0, 2), guards::dig_from_above;
    /// The hose runs.
    Hose = "Hose", endless(-23.0, 8.0, 1), guards::hose;
    /// The scanner searches.
    Scanner = "Scanner", endless(-22.0, 10.0, 2), guards::scanner;
    /// Smoke is pumped in.
    Smoke = "Smoke", endless(-23.0, 8.0, 1), guards::smoke;
    /// A trap is set.
    TrapPlaced = "Trap is set", spec(-22.0, 1, 8.0, 2, 0.2, 0.03), guards::trap_placed;
    /// A trap snaps shut.
    TrapSnap = "Trap snaps", spec(-15.0, 2, 10.0, 2, 0.2, 0.03), guards::trap;

    /// Somebody in the house wakes up.
    ResidentHuh = "Resident: huh?", spec(-24.0, 2, 11.0, 1, 0.25, 0.04), residents::huh;
    /// Somebody screams and runs.
    ResidentScream = "Resident: waaah!", spec(-18.0, 3, 15.0, 1, 0.22, 0.04), residents::scream;
    /// Somebody sees a part of the house fall.
    ResidentGasp = "Resident: ooooh!", spec(-19.0, 2, 14.0, 1, 0.3, 0.04), residents::gasp;
    /// Somebody sees the mole.
    ResidentEek = "Resident: a mole!", spec(-19.0, 2, 14.0, 1, 0.4, 0.04), residents::eek;
    /// Somebody is out and safe.
    ResidentPhew = "Resident: phew", spec(-24.0, 2, 10.0, 1, 0.3, 0.04), residents::phew;
    /// Somebody hops out of the way.
    ResidentHup = "Resident: hup!", spec(-22.0, 3, 10.0, 1, 0.2, 0.05), residents::hup;
    /// A door flies open.
    DoorBurst = "Door flies open", spec(-18.0, 2, 13.0, 1, 0.15, 0.06), residents::door;

    /// The sonar goes out.
    SonarPing = "Sonar", spec(-18.0, 1, 20.0, 2, 0.2, 0.0), gear::sonar_ping;
    /// The sonar finds a foundation.
    EchoFoundation = "Echo: foundation", spec(-24.0, 1, 20.0, 1, 0.03, 0.02), |r| gear::sonar_echo(r, 0);
    /// The sonar finds a pipe or a cable.
    EchoPipe = "Echo: pipe", spec(-25.0, 1, 20.0, 1, 0.03, 0.02), |r| gear::sonar_echo(r, 1);
    /// The sonar finds a guard.
    EchoGuard = "Echo: guard", spec(-23.0, 1, 20.0, 2, 0.03, 0.02), |r| gear::sonar_echo(r, 2);
    /// The vibration sensor feels a step.
    SensorTick = "Vibration sensor", spec(-27.0, 1, 20.0, 1, 0.07, 0.02), gear::sensor_tick;
    /// The map opens or closes.
    MapPaper = "Map", spec(-27.0, 2, 5.0, 1, 0.1, 0.05), gear::map_paper;
    /// A fuse burns.
    Fuse = "Fuse", endless(-24.0, 6.0, 2), gear::fuse;
    /// A charge goes off.
    Explosion = "Explosion", spec(-9.0, 2, 26.0, 2, 0.1, 0.04), gear::explosion;

    /// Moving through a menu.
    UiMove = "Menu: move", spec(-31.0, 1, 1.0, 1, 0.03, 0.02), gear::ui_move;
    /// Choosing.
    UiSelect = "Menu: choose", spec(-26.0, 1, 1.0, 2, 0.05, 0.0), gear::ui_select;
    /// Going back.
    UiBack = "Menu: back", spec(-27.0, 1, 1.0, 2, 0.05, 0.0), gear::ui_back;
    /// Not allowed.
    UiDenied = "Menu: no", spec(-24.0, 1, 1.0, 2, 0.1, 0.0), gear::ui_denied;
    /// One coin of a payout.
    Coin = "Coin", spec(-27.0, 2, 1.0, 1, 0.04, 0.03), gear::coin;
    /// An upgrade is bought.
    Buy = "Buy", spec(-22.0, 1, 1.0, 2, 0.2, 0.0), gear::buy;

    /// Somebody throws something.
    Throw = "Throw", spec(-23.0, 3, 9.0, 1, 0.08, 0.08), fight::throw;
    /// A rock hits a wall.
    RockWall = "Rock hits a wall", spec(-14.0, 4, 18.0, 2, 0.04, 0.08), fight::rock_wall;
    /// A rock lands on the lawn.
    RockLawn = "Rock lands on the lawn", spec(-22.0, 3, 9.0, 1, 0.04, 0.08), fight::rock_lawn;
    /// The catapult is wound up.
    Winch = "Catapult is wound up", endless(-19.0, 18.0, 2), fight::winch;
    /// The catapult is ready.
    CatapultReady = "Catapult is ready", spec(-18.0, 1, 18.0, 2, 0.2, 0.03), fight::catapult_ready;
    /// The catapult fires.
    CatapultFire = "Catapult fires", spec(-12.0, 2, 26.0, 2, 0.2, 0.04), fight::catapult_fire;
    /// Something big comes down. Ends when it lands.
    Whistle = "Something big comes down", spec(-19.0, 1, 40.0, 2, 0.1, 0.0), fight::whistle;
    /// A boulder goes through a wall.
    Boulder = "Boulder hits a wall", spec(-10.0, 2, 32.0, 2, 0.1, 0.05), fight::boulder;
    /// Somebody dials a number.
    PhoneDial = "Phone: a call", spec(-24.0, 1, 14.0, 2, 0.5, 0.0), fight::phone_dial;
    /// The pilot answers.
    PhonePilot = "Phone: the pilot", spec(-23.0, 2, 14.0, 1, 0.5, 0.03), fight::phone_pilot;
    /// The plane is in the air.
    Plane = "Plane", endless(-15.0, 30.0, 2), fight::plane;
    /// The plane has dropped a piano.
    Piano = "Piano lands", spec(-9.0, 2, 38.0, 2, 0.3, 0.04), fight::piano;
    /// The plane has dropped a bathtub.
    Bathtub = "Bathtub lands", spec(-10.0, 2, 38.0, 2, 0.3, 0.04), fight::bathtub;
    /// A catapult or another machine falls apart.
    MachineBreaks = "Machine falls apart", spec(-15.0, 2, 18.0, 2, 0.2, 0.05), fight::machine_breaks;
    /// A nail goes in: a plank, a support or a repair.
    Hammer = "Hammer", spec(-20.0, 4, 14.0, 1, 0.05, 0.06), fight::hammer;
    /// A mattress stops a rock.
    Mattress = "Mattress stops it", spec(-17.0, 2, 14.0, 2, 0.05, 0.06), fight::mattress;
    /// One room falls and the rest stays up.
    RoomFalls = "One room falls", spec(-10.0, 3, 32.0, 2, 0.3, 0.05), fight::room_falls;
    /// Somebody is knocked over.
    KnockedOver = "Knocked over", spec(-17.0, 2, 13.0, 2, 0.3, 0.05), fight::knocked_over;
    /// A shoe on the lawn.
    StepGrass = "Step on the lawn", spec(-29.0, 5, 8.0, 0, 0.1, 0.07), fight::step_grass;
    /// A shoe on a wooden floor.
    StepFloor = "Step on a floor", spec(-27.0, 5, 9.0, 0, 0.1, 0.07), fight::step_floor;

    /// The neighbour is busy.
    NeighbourGrumble = "Neighbour: grumbles", spec(-24.0, 3, 14.0, 1, 1.0, 0.04), neighbour::grumble;
    /// The neighbour throws.
    NeighbourThrow = "Neighbour: hup!", spec(-20.0, 3, 16.0, 1, 0.3, 0.04), neighbour::throw;
    /// The neighbour has hit your house.
    NeighbourLaugh = "Neighbour: ha-ha-haaa", spec(-18.0, 3, 20.0, 1, 1.0, 0.04), neighbour::laugh;
    /// The neighbour is about to use the catapult.
    NeighbourCatapult = "Neighbour warns: catapult", spec(-15.0, 2, 26.0, 2, 0.5, 0.02), neighbour::warn_catapult;
    /// The neighbour has called a plane.
    NeighbourPlane = "Neighbour warns: plane", spec(-15.0, 2, 26.0, 2, 0.5, 0.02), neighbour::warn_plane;
    /// The neighbour's house was hit.
    NeighbourAngry = "Neighbour: hey, my wall!", spec(-17.0, 3, 20.0, 1, 0.5, 0.04), neighbour::angry;
    /// The neighbour has lost a room.
    NeighbourDespair = "Neighbour: my room!", spec(-15.0, 2, 24.0, 2, 1.0, 0.04), neighbour::despair;
    /// The neighbour is knocked over.
    NeighbourOof = "Neighbour: woah, oof", spec(-17.0, 2, 18.0, 2, 0.3, 0.04), neighbour::oof;
    /// The neighbour has lost.
    NeighbourBeaten = "Neighbour gives up", spec(-18.0, 1, 24.0, 2, 1.0, 0.0), neighbour::beaten;
}

/// Loudest a sample may be. Leaves room for pitch changes and resampling to overshoot.
const CEILING: f32 = 0.92;

impl Sound {
    /// Generates one version, mono at [`crate::dsp::SAMPLE_RATE`], ready to play at gain 1.
    ///
    /// The same sound and take always give the same samples.
    #[must_use]
    pub fn render(self, take: u8) -> Vec<f32> {
        let mut rng = Rng::new((self as u32) << 8 | u32::from(take));
        let mut buffer = self.generate(&mut rng);
        // Anything below this is only pressure on the speaker, and it eats headroom.
        Biquad::high_pass(38.0, 0.707).run(&mut buffer);
        let spec = self.spec();
        if !spec.looping {
            fade_out(&mut buffer, 0.012);
            trim(&mut buffer);
        }
        let gain = crate::dsp::db(spec.loudness) / loudest_moment(&buffer).max(1e-6);
        for s in &mut buffer {
            *s = squash(*s * gain);
        }
        buffer
    }
}

/// Leaves quiet samples alone and bends the rest so that they never pass [`CEILING`].
fn squash(x: f32) -> f32 {
    const KNEE: f32 = 0.6;
    let a = x.abs();
    if a <= KNEE {
        x
    } else {
        let room = CEILING - KNEE;
        x.signum() * (KNEE + room * ((a - KNEE) / room).tanh())
    }
}

/// Drops the silent end, which would only hold on to a voice.
fn trim(buffer: &mut Vec<f32>) {
    let peak = buffer.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    let end = buffer
        .iter()
        .rposition(|s| s.abs() > peak * 0.001)
        .map_or(0, |i| i + 1);
    buffer.truncate(end);
    fade_out(buffer, 0.004);
}

/// Loudness of the loudest tenth of a second. Bass is discounted, because ears and small
/// speakers both ignore most of it.
fn loudest_moment(buffer: &[f32]) -> f32 {
    let mut ears = Biquad::high_pass(180.0, 0.6);
    let window = samples(0.1);
    let hop = window / 4;
    let mut parts = vec![0.0_f32; buffer.len() / hop + 1];
    for (i, s) in buffer.iter().enumerate() {
        let v = ears.tick(*s);
        parts[i / hop] += v * v;
    }
    let loudest = (0..parts.len())
        .map(|i| parts[i..].iter().take(4).sum::<f32>())
        .fold(0.0, f32::max);
    (loudest / (0.1 * SR)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::{db, silence};

    fn every_take() -> impl Iterator<Item = (Sound, u8, Vec<f32>)> {
        Sound::ALL
            .iter()
            .flat_map(|&s| (0..s.spec().takes).map(move |t| (s, t, s.render(t))))
    }

    #[test]
    fn every_sound_is_clean() {
        for (sound, take, b) in every_take() {
            assert!(!b.is_empty(), "{sound:?} {take} is empty");
            assert!(
                b.iter().all(|s| s.is_finite()),
                "{sound:?} {take} has bad samples"
            );
            let peak = b.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            assert!(peak <= CEILING, "{sound:?} {take} peaks at {peak}");
            let offset = b.iter().sum::<f32>() / b.len() as f32;
            assert!(
                offset.abs() < 0.004,
                "{sound:?} {take} is off centre by {offset}"
            );
        }
    }

    #[test]
    fn every_sound_is_as_loud_as_its_spec_says() {
        for (sound, take, b) in every_take() {
            let loudness = 20.0 * loudest_moment(&b).log10();
            let wanted = sound.spec().loudness;
            assert!(
                (loudness - wanted).abs() < 2.0,
                "{sound:?} {take}: {loudness:.1} dB, wanted {wanted}"
            );
        }
    }

    #[test]
    fn sounds_start_at_once_and_end_without_a_click() {
        for (sound, take, b) in every_take() {
            let peak = b.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            if sound.spec().looping {
                let step = b
                    .windows(2)
                    .map(|w| (w[1] - w[0]).abs())
                    .fold(0.0, f32::max);
                let seam = (b[0] - b[b.len() - 1]).abs();
                assert!(
                    seam <= step * 1.2,
                    "{sound:?} clicks when it loops: {seam} against {step}"
                );
            } else {
                assert!(
                    b[b.len() - 1].abs() < peak * 0.01,
                    "{sound:?} {take} stops abruptly"
                );
                let first = b
                    .iter()
                    .position(|s| s.abs() > peak * 0.03)
                    .unwrap_or(b.len());
                assert!(
                    first < samples(0.06),
                    "{sound:?} {take} starts {first} samples late"
                );
            }
        }
    }

    #[test]
    fn takes_differ() {
        for &sound in Sound::ALL {
            for take in 1..sound.spec().takes {
                assert_ne!(sound.render(0), sound.render(take), "{sound:?} {take}");
            }
        }
    }

    /// Small laptop and phone speakers play almost nothing below 200 Hz, so a warning that lives
    /// only down there would be silent for many players.
    #[test]
    fn warnings_can_be_heard_on_small_speakers() {
        for &sound in Sound::ALL.iter().filter(|s| s.spec().priority == 2) {
            let b = sound.render(0);
            let mut small = b.clone();
            for _ in 0..2 {
                Biquad::high_pass(200.0, 0.707).run(&mut small);
            }
            let power = |b: &[f32]| b.iter().map(|s| s * s).sum::<f32>();
            let kept = power(&small) / power(&b);
            assert!(
                kept > 0.05,
                "{sound:?} keeps only {:.1} % on a small speaker",
                kept * 100.0
            );
        }
    }

    #[test]
    fn squash_keeps_quiet_sound_and_limits_loud_sound() {
        assert_eq!(squash(0.3), 0.3);
        assert!(squash(20.0) <= CEILING);
        assert!(squash(-20.0) >= -CEILING);
    }

    #[test]
    fn loudness_of_a_known_tone() {
        let mut b = silence(1.0);
        for (i, s) in b.iter_mut().enumerate() {
            *s = (std::f32::consts::TAU * 1000.0 * i as f32 / SR).sin() * db(-20.0);
        }
        let loudness = 20.0 * loudest_moment(&b).log10();
        assert!((loudness + 23.0).abs() < 0.3, "{loudness}");
    }
}
