//! Every sound and all the music of the game.
//!
//! There are no audio files. [`sounds`] and [`music`] generate short buffers from code at
//! start-up, and [`Director`] decides what to play: the game tells it what happens, and it
//! answers with [`Command`]s. This crate knows nothing about the browser; `wars_audio_web`
//! carries the commands out.
//!
//! ```
//! use wars_audio::{Director, Ear, Fight, Scene, Side};
//!
//! let mut director = Director::new(1);
//! director.event(Fight::Throw { side: Side::Mine, at: [0.0, 1.6, 0.0] }.into());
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
    BigTool, Bus, Command, Director, Ear, Event, Fight, Ground, Line, LoopId, Material, Missile,
    Person, Scene, Side, Slider, Ui, Vec3, Voice,
};
pub use sounds::Sound;
pub use synth::weather::GUST_RISES;
