//! Carries out the [`mole_audio::Command`]s with Web Audio.
//!
//! The browser mixes everything on its own audio thread, so a slow frame in the game cannot make
//! the sound stutter. The game's own thread only starts and steers sounds.
//!
//! ```ignore
//! let mut audio = GameAudio::new(seed)?;      // after the first frame, never before it
//! audio.unlock();                             // from a click or key press
//! // in a worker, for n in 0..bank::count(), so that no frame waits for it
//! let samples = mole_audio::bank::render(n);
//! // back on the page, for each result
//! audio.store(n, &samples)?;
//! // every frame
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
