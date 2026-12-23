//! Every sound and all the music of the game.
//!
//! There are no audio files. [`sounds`] and [`music`] generate short buffers from code at
//! start-up, and [`Director`] decides what to play: the game tells it what happens, and it
//! answers with [`Command`]s. This crate knows nothing about the browser; `mole_audio_web`
//! carries the commands out.
//!
//! ```
//! use mole_audio::{Director, Ear, Event, Scene, Soil};
//!
//! let mut director = Director::new(1);
//! director.event(Event::Dig { soil: Soil::Clay, at: [0.0, -1.0, 0.0], strength: 1.0 });
//! let mut commands = Vec::new();
//! director.update(0.0, 1.0 / 60.0, &Ear::default(), &Scene::default(), &mut commands);
//! assert!(!commands.is_empty());
//! ```

pub mod bank;
mod director;
pub mod dsp;
pub mod music;
pub mod sounds;
mod synth;

pub use director::{
    Activity, BigTool, Bus, Command, Cry, Director, Ear, Event, Fight, Ground, Guard, GuardMood,
    Line, LoopId, LoopSound, Material, Missile, Scene, Side, Slider, Soil, SonarTarget, Ui, Vec3,
    Voice,
};
pub use sounds::Sound;
