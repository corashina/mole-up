//! Carries out the [`mole_audio::Command`]s with Web Audio.
//!
//! The browser mixes everything on its own audio thread, so a slow frame in the game cannot make
//! the sound stutter. The game's own thread only starts and steers sounds.
//!
//! ```ignore
//! let mut audio = GameAudio::new(seed)?;      // after the first frame, never before it
//! audio.unlock();                             // from a click or key press
//! // every frame
//! audio.load(2.0);                            // up to 2 ms of sound generation, until all is ready
//! audio.director().event(Event::Dig { .. });
//! audio.update(dt, &ear, &scene);
//! ```

#[cfg(target_arch = "wasm32")]
mod game;
#[cfg(target_arch = "wasm32")]
mod speaker;

#[cfg(target_arch = "wasm32")]
pub use game::GameAudio;
#[cfg(target_arch = "wasm32")]
pub use speaker::Speaker;
