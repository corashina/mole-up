//! The catalogue: every sound effect, how loud it is, and how many versions of it exist.

use crate::dsp::{Biquad, Rng, SR, fade_out, samples};
use crate::synth::{
    animals, blasts, defence, fight, garden, house, machines, menu, neighbour, people, support,
    weather,
};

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
    /// Somebody sees stars.
    Dazed = "Seeing stars", spec(-23.0, 1, 9.0, 1, 0.5, 0.03), fight::dazed;
    /// Something goes off.
    Explosion = "Explosion", spec(-9.0, 2, 26.0, 2, 0.1, 0.04), fight::explosion;

    /// The potato cannon fires.
    CannonShot = "Potato cannon fires", spec(-13.0, 3, 24.0, 2, 0.1, 0.05), machines::cannon_shot;
    /// Potatoes roll into the cannon.
    CannonFills = "Potato cannon fills up", spec(-23.0, 2, 12.0, 1, 0.5, 0.04), machines::cannon_fills;
    /// The cannon is ready again.
    CannonReady = "Potato cannon is ready", spec(-19.0, 1, 16.0, 2, 0.2, 0.03), machines::cannon_ready;
    /// A potato bursts.
    Splat = "Potato bursts", spec(-17.0, 3, 14.0, 1, 0.04, 0.08), machines::splat;
    /// The laser fires in two seconds.
    LaserWarms = "Laser warms up", spec(-15.0, 1, 30.0, 2, 0.3, 0.0), machines::laser_warms;
    /// The beam.
    LaserBurns = "Laser beam", endless(-18.0, 22.0, 2), machines::laser_burns;
    /// Where the beam meets a wall.
    LaserSizzles = "Laser burns a wall", endless(-22.0, 14.0, 1), machines::laser_sizzles;
    /// A machine loses its power.
    PowerDown = "Power goes away", spec(-20.0, 1, 18.0, 1, 0.2, 0.02), machines::power_down;
    /// The laser is cool again.
    /// A mirror sends the beam back.
    LaserReturns = "Mirror sends the beam back", spec(-16.0, 1, 24.0, 2, 0.3, 0.02), machines::laser_returns;
    /// Somebody lifts a mattress or puts it down.
    MattressMoves = "Mattress is moved", spec(-24.0, 2, 9.0, 1, 0.1, 0.06), machines::mattress_moves;
    /// The mattress tears.
    MattressTears = "Mattress tears", spec(-16.0, 1, 18.0, 2, 0.3, 0.04), machines::mattress_tears;
    /// Somebody lifts a mirror or puts it down.
    MirrorMoves = "Mirror is moved", spec(-24.0, 2, 9.0, 1, 0.1, 0.05), machines::mirror_moves;
    /// The mirror breaks.
    MirrorBreaks = "Mirror breaks", spec(-15.0, 1, 20.0, 2, 0.3, 0.04), machines::mirror_breaks;

    /// Somebody lets an animal go.
    FingerWhistle = "Whistle for an animal", spec(-19.0, 1, 22.0, 2, 0.3, 0.03), animals::finger_whistle;
    /// The moles are on their way, or on their way back.
    MolesSqueak = "Moles squeak", spec(-22.0, 3, 12.0, 1, 0.1, 0.05), animals::moles_squeak;
    /// A molehill pops up.
    Molehill = "Molehill pops up", spec(-17.0, 3, 18.0, 2, 0.1, 0.05), animals::molehill;
    /// The moles dig under the house. One take covers a few digs.
    MolesDig = "Moles dig", spec(-18.0, 2, 16.0, 2, 0.8, 0.05), animals::moles_dig;
    /// The dog is at the fence.
    DogBarks = "Dog barks", spec(-15.0, 3, 26.0, 2, 0.2, 0.04), animals::dog_barks;
    /// The dog runs.
    DogRuns = "Dog runs and pants", endless(-23.0, 10.0, 1), animals::dog_runs;
    /// The dog holds on to what it steals.
    DogGrowls = "Dog growls", spec(-19.0, 2, 14.0, 2, 0.3, 0.04), animals::dog_growls;
    /// The dog goes home.
    DogYelps = "Dog runs home", spec(-19.0, 2, 16.0, 1, 0.3, 0.04), animals::dog_yelps;
    /// A goat arrives.
    GoatBleats = "Goat bleats", spec(-17.0, 3, 22.0, 2, 0.2, 0.06), animals::goat_bleats;
    /// A goat eats a piece of wall.
    GoatEats = "Goat eats a wall", spec(-18.0, 2, 15.0, 2, 0.1, 0.05), animals::goat_eats;
    /// A swarm of bees.
    Bees = "Bees", endless(-19.0, 7.0, 2), animals::bees_hum;

    /// A garden gnome breaks.
    GnomeSmashes = "Garden gnome breaks", spec(-15.0, 3, 18.0, 2, 0.05, 0.07), garden::gnome_smashes;
    /// A bowling ball hits something.
    BallHits = "Bowling ball hits", spec(-14.0, 2, 20.0, 2, 0.06, 0.06), garden::ball_hits;
    /// A bowling ball rolls on the lawn.
    BallRollsGrass = "Bowling ball on the lawn", endless(-24.0, 10.0, 1), garden::ball_rolls_grass;
    /// A bowling ball rolls on a floor.
    BallRollsFloor = "Bowling ball on a floor", endless(-20.0, 14.0, 2), garden::ball_rolls_floor;
    /// A frying pan is in the air.
    PanFlies = "Frying pan flies", endless(-21.0, 12.0, 2), garden::pan_flies;
    /// A frying pan hits something.
    PanHits = "Frying pan hits", spec(-15.0, 2, 20.0, 2, 0.06, 0.04), garden::pan_hits;
    /// Somebody catches the frying pan.
    PanCaught = "Frying pan is caught", spec(-20.0, 1, 10.0, 2, 0.1, 0.04), garden::pan_caught;
    /// The giant slingshot is pulled.
    SlingStretches = "Slingshot is pulled", endless(-19.0, 20.0, 2), garden::sling_stretches;
    /// The giant slingshot lets go.
    SlingFires = "Slingshot fires", spec(-13.0, 2, 26.0, 2, 0.2, 0.04), garden::sling_fires;
    /// A firework is lit.
    Fuse = "Firework: fuse", spec(-21.0, 1, 18.0, 2, 0.1, 0.04), garden::fuse;
    /// A firework climbs for a second.
    RocketFlies = "Firework: climbs", spec(-17.0, 3, 30.0, 2, 0.05, 0.05), garden::rocket_flies;
    /// A firework bangs.
    RocketBangs = "Firework: bang", spec(-12.0, 3, 30.0, 2, 0.05, 0.06), garden::rocket_bangs;
    /// Somebody pulls the cord of a lawnmower.
    MowerStarts = "Lawnmower starts", spec(-15.0, 1, 28.0, 2, 0.5, 0.02), garden::mower_starts;
    /// A runaway lawnmower.
    MowerRuns = "Lawnmower", endless(-16.0, 20.0, 2), garden::mower_runs;
    /// The lawnmower has met a wall.
    MowerChokes = "Lawnmower gives up", spec(-15.0, 1, 20.0, 2, 0.3, 0.04), garden::mower_chokes;
    /// Water leaves a hose.
    HoseSprays = "Hose", endless(-24.0, 12.0, 1), garden::hose_sprays;
    /// Water meets a wall or the lawn.
    WaterSplashes = "Water splashes", endless(-20.0, 18.0, 1), garden::water_splashes;
    /// A leaf blower.
    LeafBlower = "Leaf blower", endless(-18.0, 16.0, 2), garden::blower_runs;

    /// The right moment to click comes closer. Its pitch says how close it is. Softer than the
    /// mildest creak.
    CueRises = "Right moment: comes closer", endless(-25.0, 1.0, 2), defence::cue_rises;
    /// A click is perfect from now on.
    CueTick = "Right moment: now", spec(-24.0, 1, 1.0, 2, 0.3, 0.0), defence::cue_tick;
    /// A trampoline shoots up on its springs.
    SpringsShoot = "Trampoline: springs", spec(-18.0, 2, 18.0, 1, 0.1, 0.05), defence::springs_shoot;
    /// A trampoline sends something back over the fence.
    BoingBig = "Trampoline: perfect", spec(-14.0, 2, 26.0, 2, 0.2, 0.03), defence::boing_big;
    /// A trampoline only pushes something into the garden.
    BoingDull = "Trampoline: nearly", spec(-17.0, 1, 20.0, 2, 0.2, 0.05), defence::boing_dull;
    /// A butterfly net is swung.
    NetSwings = "Butterfly net: swing", spec(-22.0, 2, 12.0, 1, 0.1, 0.06), defence::net_swings;
    /// Something small is in the net. Up to three come in half a second.
    NetCatches = "Butterfly net: caught", spec(-18.0, 2, 16.0, 2, 0.07, 0.1), defence::net_catches;
    /// The net only knocks something down.
    NetFlaps = "Butterfly net: nearly", spec(-20.0, 1, 14.0, 1, 0.07, 0.08), defence::net_flaps;
    /// Something is thrown out of the net.
    NetThrows = "Butterfly net: throws it back", spec(-20.0, 1, 14.0, 1, 0.1, 0.07), defence::net_throws;
    /// A rug rolls out over the lawn.
    RugRolls = "Rug: rolls out", spec(-20.0, 1, 14.0, 1, 0.1, 0.05), defence::rug_rolls;
    /// The rug is pulled at the right moment, and what was on it flies away.
    RugFlips = "Rug: perfect", spec(-17.0, 1, 26.0, 2, 0.2, 0.04), defence::rug_flips;
    /// The rug only makes something fall over.
    RugTrips = "Rug: nearly", spec(-18.0, 1, 20.0, 2, 0.2, 0.05), defence::rug_trips;
    /// The rug is pulled with nothing on it.
    RugCracks = "Rug: nothing on it", spec(-21.0, 1, 14.0, 1, 0.1, 0.06), defence::rug_cracks;
    /// A cardboard house is put up.
    CardboardOpens = "Cardboard house: put up", spec(-20.0, 1, 16.0, 1, 0.1, 0.05), defence::cardboard_opens;
    /// Something hits the cardboard house.
    CardboardKnock = "Cardboard house: hit", spec(-18.0, 2, 20.0, 1, 0.09, 0.08), defence::cardboard_knock;
    /// The cardboard house falls apart.
    CardboardFalls = "Cardboard house: falls apart", spec(-16.0, 1, 24.0, 2, 0.2, 0.04), defence::cardboard_falls;
    /// Paint runs down a wall.
    PaintRuns = "Paint runs down a wall", spec(-21.0, 1, 16.0, 1, 0.3, 0.06), garden::paint_runs;
    /// Somebody has paint in the face.
    Splutters = "Splutters: paint in the face", spec(-18.0, 2, 18.0, 1, 0.3, 0.04), garden::splutters;

    /// A grill is put down, or stood up again.
    GrillStands = "Barbecue: put down", spec(-21.0, 1, 14.0, 1, 0.1, 0.05), support::grill_stands;
    /// A raw sausage goes on the grill.
    SausageOn = "Barbecue: sausage goes on", spec(-23.0, 1, 11.0, 1, 0.1, 0.06), support::sausage_on;
    /// A sausage cooks. It gets louder and higher until it is golden.
    SausageSizzles = "Barbecue: sizzles", endless(-24.0, 9.0, 1), support::sausage_sizzles;
    /// The sausage is golden for two seconds. The owner may be on the other side of the garden.
    SausageGolden = "Barbecue: golden, now!", spec(-17.0, 1, 40.0, 2, 0.3, 0.0), support::sausage_golden;
    /// Somebody eats the golden sausage.
    SausageEaten = "Barbecue: mmh!", spec(-18.0, 1, 16.0, 1, 0.3, 0.03), support::sausage_eaten;
    /// The sausage is black.
    SausageBurns = "Barbecue: burnt", spec(-18.0, 1, 20.0, 1, 0.3, 0.03), support::sausage_burns;
    /// A rock knocks the grill over.
    GrillFalls = "Barbecue: falls over", spec(-16.0, 1, 22.0, 2, 0.2, 0.05), support::grill_falls;
    /// A remote-controlled car is switched on.
    CarStarts = "Toy car: starts", spec(-22.0, 1, 14.0, 1, 0.1, 0.03), support::car_starts;
    /// Its driver stops or goes on.
    CarBeeps = "Toy car: beep", spec(-27.0, 1, 10.0, 1, 0.1, 0.0), support::car_beeps;
    /// It drives. Its pitch says how fast.
    CarRuns = "Toy car: drives", endless(-23.0, 11.0, 1), support::car_runs;
    /// It takes something along.
    CarTakes = "Toy car: takes something", spec(-19.0, 1, 18.0, 2, 0.1, 0.06), support::car_takes;
    /// It is home with what it took.
    CarHome = "Toy car: is home", spec(-19.0, 1, 18.0, 1, 0.2, 0.02), support::car_home;
    /// It is turned over.
    CarCrashes = "Toy car: turned over", spec(-17.0, 1, 20.0, 2, 0.2, 0.05), support::car_crashes;
    /// A party speaker is switched on.
    PartyStarts = "Party speaker: starts", spec(-22.0, 1, 20.0, 2, 0.3, 0.0), support::party_starts;
    /// The beat that its owner claps to. Every note of the party has to be in tune, so none varies.
    PartyBeat = "Party speaker: beat", spec(-18.0, 1, 24.0, 2, 0.2, 0.0), support::party_beat;
    /// The cymbal halfway to the next beat.
    PartyHat = "Party speaker: cymbal", spec(-30.0, 1, 16.0, 0, 0.0, 0.0), support::party_hat;
    /// A click was on the beat.
    PartyStab = "Party speaker: on the beat", spec(-18.0, 1, 24.0, 2, 0.1, 0.0), support::party_stab;
    /// One note of the tune that good clicks play.
    PartyNote = "Party speaker: note", spec(-20.0, 1, 24.0, 2, 0.1, 0.0), support::party_note;
    /// The music breaks down.
    PartyStops = "Party speaker: breaks down", spec(-17.0, 1, 24.0, 2, 0.3, 0.0), support::party_stops;
    /// The song is over.
    PartyEnds = "Party speaker: last chord", spec(-14.0, 1, 26.0, 2, 0.3, 0.0), support::party_ends;

    /// A vacuum cleaner. Its pitch says what it does.
    VacuumRuns = "Vacuum cleaner", endless(-19.0, 14.0, 2), machines::vacuum_runs;
    /// Something sticks to the nozzle.
    VacuumCatches = "Vacuum cleaner: thup", spec(-17.0, 2, 12.0, 2, 0.1, 0.06), machines::vacuum_catches;
    /// A washing machine spins.
    WasherSpins = "Washing machine spins", endless(-19.0, 16.0, 2), machines::washer_spins;
    /// A washing machine hops.
    WasherHops = "Washing machine hops", spec(-15.0, 3, 22.0, 2, 0.1, 0.05), machines::washer_hops;
    /// A washing machine shakes a room.
    WasherRattles = "Washing machine shakes a room", endless(-14.0, 22.0, 2), machines::washer_rattles;
    /// The water leaves the washing machine.
    WasherDrains = "Washing machine drains", spec(-20.0, 1, 14.0, 1, 0.5, 0.03), machines::washer_drains;
    /// A tennis ball machine starts.
    TennisStarts = "Tennis ball machine starts", spec(-17.0, 1, 24.0, 2, 0.3, 0.02), machines::tennis_starts;
    /// A tennis ball leaves the machine.
    TennisShot = "Tennis ball machine: pock", spec(-17.0, 3, 20.0, 1, 0.05, 0.05), machines::tennis_shot;
    /// A tennis ball bounces.
    TennisBounces = "Tennis ball bounces", spec(-24.0, 3, 9.0, 0, 0.05, 0.07), machines::tennis_bounces;
    /// A giant magnet. Its pitch says how strong it is.
    MagnetHums = "Giant magnet", endless(-17.0, 24.0, 2), machines::magnet_hums;
    /// Something sticks to the magnet.
    MagnetCatches = "Giant magnet: clang", spec(-14.0, 2, 22.0, 2, 0.1, 0.05), machines::magnet_catches;
    /// A truck: the water truck or the crane.
    TruckRuns = "Truck", endless(-20.5, 26.0, 2), machines::truck_runs;
    /// The truck stops.
    TruckBrakes = "Truck stops", spec(-17.0, 1, 26.0, 2, 0.5, 0.03), machines::truck_brakes;
    /// The crane turns its arm.
    CraneBeeps = "Crane beeps", endless(-19.0, 28.0, 2), machines::crane_beeps;
    /// The wrecking ball swings.
    CraneSwings = "Wrecking ball swings", spec(-15.0, 2, 30.0, 2, 0.3, 0.04), machines::crane_swings;
    /// The wrecking ball hits a wall.
    WreckingBall = "Wrecking ball hits", spec(-9.0, 2, 36.0, 2, 0.2, 0.04), machines::wrecking_ball;
    /// A scooter with a pizza.
    ScooterRuns = "Pizza scooter", endless(-20.0, 20.0, 1), machines::scooter_runs;
    /// Somebody is at the door.
    Doorbell = "Doorbell", spec(-18.0, 1, 22.0, 2, 0.5, 0.0), machines::doorbell;
    /// The courier has a pizza.
    Courier = "Courier: pizza!", spec(-18.0, 1, 18.0, 1, 0.5, 0.02), people::courier;

    /// A gnome comes apart in the air.
    GnomePops = "Gnome comes apart", spec(-17.0, 2, 22.0, 1, 0.1, 0.05), blasts::pop;
    /// A little gnome goes off. Eight come within a second, and the gap leaves some of them out.
    LittleGnome = "Little gnome goes off", spec(-16.0, 2, 20.0, 1, 0.13, 0.14), blasts::little_gnome;
    /// The bowling ball goes off.
    PinsFall = "Bowling ball: strike!", spec(-10.5, 2, 32.0, 1, 0.3, 0.04), blasts::strike_out;
    /// The frying pan has hit something.
    Gong = "Frying pan: gong", spec(-15.0, 1, 24.0, 1, 0.3, 0.03), blasts::gong;
    /// The flower pot bursts.
    Pollen = "Pollen", spec(-17.0, 2, 18.0, 1, 0.3, 0.05), blasts::pollen;
    /// A stone of the catapult shakes the ground.
    GroundShakes = "Ground shakes", spec(-17.0, 1, 34.0, 1, 0.3, 0.05), blasts::thud;
    /// A piano plays its last chord.
    LastChord = "Piano: the last chord", spec(-14.0, 1, 36.0, 1, 0.5, 0.02), blasts::chord;
    /// A bathtub empties at once.
    Sploosh = "Bathtub: splosh", spec(-13.0, 1, 30.0, 1, 0.3, 0.05), blasts::splash;
    /// A rotten potato.
    Stink = "Rotten potato", spec(-17.0, 2, 18.0, 1, 0.3, 0.08), blasts::stink;
    /// The mower's engine blows up.
    Backfire = "Lawnmower blows up", spec(-11.0, 1, 28.0, 1, 0.3, 0.04), blasts::backfire;
    /// All the foam of a washing machine.
    Foam = "Washing machine: foam", spec(-16.0, 1, 20.0, 1, 0.3, 0.04), blasts::foam;
    /// The magnet lets its lightning go.
    MagnetZaps = "Giant magnet: lightning", spec(-13.0, 2, 28.0, 1, 0.2, 0.05), blasts::lightning;
    /// The bag of the vacuum cleaner bursts.
    DustBag = "Dust bag bursts", spec(-14.0, 1, 22.0, 1, 0.3, 0.06), blasts::dust_bag;
    /// A balloon full of paint bursts.
    PaintBursts = "Paint balloon bursts", spec(-15.0, 2, 20.0, 1, 0.1, 0.06), blasts::paint;
    /// Acid eats a wall. At a lower pitch it is gas that hangs in the air.
    AcidFizzes = "Acid eats a wall", endless(-29.0, 7.0, 0), blasts::acid_fizzes;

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
    /// The neighbour is about to use another big tool.
    NeighbourPlots = "Neighbour warns: something else", spec(-15.0, 2, 26.0, 2, 0.5, 0.02), neighbour::warn_any;
    /// The neighbour's house was hit.
    NeighbourAngry = "Neighbour: hey, my wall!", spec(-17.0, 3, 20.0, 1, 0.5, 0.04), neighbour::angry;
    /// The neighbour has lost a room.
    NeighbourDespair = "Neighbour: my room!", spec(-15.0, 2, 24.0, 2, 1.0, 0.04), neighbour::despair;
    /// The neighbour is knocked over.
    NeighbourOof = "Neighbour: woah, oof", spec(-17.0, 2, 18.0, 2, 0.3, 0.04), neighbour::oof;
    /// The neighbour has lost.
    NeighbourBeaten = "Neighbour gives up", spec(-18.0, 1, 24.0, 2, 1.0, 0.0), neighbour::beaten;
    /// The neighbour sees something big come down.
    NeighbourStartled = "Neighbour: eek, oh-oh!", spec(-17.0, 2, 20.0, 1, 0.5, 0.04), neighbour::startled;

    /// What the homeowner says.
    OfHomeowner = "Homeowner", spec(-17.0, 1, 24.0, 2, 1.0, 0.0), people::homeowner;
    /// What the camper says.
    OfCamper = "Camper", spec(-17.0, 1, 24.0, 2, 1.0, 0.0), people::camper;
    /// What the pensioner says.
    OfPensioner = "Pensioner", spec(-17.0, 1, 24.0, 2, 1.0, 0.0), people::pensioner;
    /// What the dog owner says.
    OfDogOwner = "Dog owner", spec(-17.0, 1, 24.0, 2, 1.0, 0.0), people::dog_owner;
    /// What the surfer says.
    OfSurfer = "Surfer", spec(-17.0, 1, 24.0, 2, 1.0, 0.0), people::surfer;
    /// What the gardener says.
    OfGardener = "Gardener", spec(-17.0, 1, 24.0, 2, 1.0, 0.0), people::gardener;
    /// What the TV fan says.
    OfTvFan = "TV fan", spec(-17.0, 1, 24.0, 2, 1.0, 0.0), people::tv_fan;
    /// What the farmer says.
    OfFarmer = "Farmer", spec(-17.0, 1, 24.0, 2, 1.0, 0.0), people::farmer;
    /// What the millionaire says.
    OfMillionaire = "Millionaire", spec(-17.0, 1, 24.0, 2, 1.0, 0.0), people::millionaire;
    /// What the pest controller says.
    OfPestController = "Pest controller", spec(-17.0, 1, 24.0, 2, 1.0, 0.0), people::pest_controller;

    /// A handle is pressed, and a door turns.
    DoorOpens = "Door opens", spec(-23.0, 2, 10.0, 1, 0.1, 0.06), house::door_opens;
    /// A door falls shut.
    DoorShuts = "Door shuts", spec(-21.0, 2, 12.0, 1, 0.1, 0.06), house::door_shuts;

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

    /// Moving through a menu.
    UiMove = "Menu: move", spec(-31.0, 1, 1.0, 1, 0.03, 0.02), menu::ui_move;
    /// Choosing.
    UiSelect = "Menu: choose", spec(-26.0, 1, 1.0, 2, 0.05, 0.0), menu::ui_select;
    /// Going back.
    UiBack = "Menu: back", spec(-27.0, 1, 1.0, 2, 0.05, 0.0), menu::ui_back;
    /// Not allowed.
    UiDenied = "Menu: no", spec(-24.0, 1, 1.0, 2, 0.1, 0.0), menu::ui_denied;
    /// One coin of a payout.
    Coin = "Coin", spec(-27.0, 2, 1.0, 1, 0.04, 0.03), menu::coin;
    /// An upgrade is bought.
    Buy = "Buy", spec(-22.0, 1, 1.0, 2, 0.2, 0.0), menu::buy;

    /// Rain under a cloud over one house.
    Rain = "Rain", endless(-24.0, 16.0, 0), weather::rain;
    /// The dark cloud over a house warns.
    StormRumbles = "Storm rumbles", spec(-15.0, 1, 40.0, 2, 0.5, 0.03), weather::storm_rumbles;
    /// Lightning strikes a house.
    Lightning = "Lightning strikes", spec(-11.0, 2, 38.0, 2, 0.2, 0.06), weather::lightning;
    /// A tornado.
    Tornado = "Tornado", endless(-18.0, 22.0, 2), weather::tornado;
    /// A tornado touches the ground.
    TornadoLands = "Tornado touches the ground", spec(-14.0, 1, 30.0, 2, 0.5, 0.03), weather::tornado_lands;
    /// A storm goes away, or somebody has blown it away.
    StormGoes = "Storm goes away", spec(-18.0, 1, 26.0, 2, 0.5, 0.03), weather::storm_goes;
    /// Small hail on a roof, under a cloud over one house.
    Hail = "Hail", endless(-24.0, 16.0, 0), weather::hail;
    /// A large hailstone lands. Five come in a second, so they give way like the hail itself.
    Hailstone = "Hailstone lands", spec(-20.0, 3, 16.0, 0, 0.09, 0.1), weather::hailstone;
    /// The wind of a cyclone. It is played on two sides at once.
    Cyclone = "Cyclone", endless(-20.0, 26.0, 2), weather::cyclone;
    /// A cyclone closes around a house.
    CycloneLands = "Cyclone closes in", spec(-14.0, 1, 34.0, 2, 0.5, 0.03), weather::cyclone_lands;
    /// A gust of the cyclone throws people over at the end of its climb.
    CycloneGust = "Cyclone: a gust", spec(-13.0, 1, 34.0, 2, 0.5, 0.0), weather::cyclone_gust;
}

/// Loudest a sample may be. Leaves room for pitch changes and resampling to overshoot.
const CEILING: f32 = 0.92;

impl Sound {
    /// Comes from the name and not from the place in the list. So a new sound never changes the
    /// ones that somebody has already listened to and approved.
    fn seed(self) -> u32 {
        format!("{self:?}").bytes().fold(0x811C_9DC5, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        })
    }

    /// Generates one version, mono at [`crate::dsp::SAMPLE_RATE`], ready to play at gain 1.
    ///
    /// The same sound and take always give the same samples.
    #[must_use]
    pub fn render(self, take: u8) -> Vec<f32> {
        let mut rng = Rng::new(self.seed() ^ u32::from(take));
        let mut buffer = self.generate(&mut rng);
        // Anything below this is only pressure on the speaker, and it eats headroom.
        let mut pressure = Biquad::high_pass(38.0, 0.707);
        let spec = self.spec();
        if spec.looping {
            // Goes round once before, so that the end fits the start.
            for s in &buffer {
                pressure.tick(*s);
            }
        }
        pressure.run(&mut buffer);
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
}
