//! Draws the game with WebGL2.
//!
//! The caller owns the canvas, its size and the frame loop. It hands over soil and house pieces
//! as plain arrays, so this crate depends on neither the browser nor the simulation.
//!
//! ```ignore
//! let mut renderer = Renderer::new(gl)?;             // ready to draw soil and sky at once
//! renderer.set_level(Level { half: (12.0, 12.0), house: (5.4, 4.4), home: Home::default() });
//! renderer.set_pieces(&pieces)?;                     // once for each level
//! renderer.set_pipes(&pipes);                        // before the soil
//! renderer.set_soil(chunk, &soil)?;                  // whenever a chunk changed
//! renderer.burst(Burst::Dig(Soil::Clay), at, dir);   // for each event that makes dust
//! renderer.frame(&Frame { size, eye, yaw, pitch, dt, places: &places, ..Frame::default() })?;
//! ```
//!
//! Units are metres, seconds and radians. Y is up and the lawn is at `y = 0`. The camera
//! looks along `(sin yaw * cos pitch, sin pitch, -cos yaw * cos pitch)`: a positive yaw turns right
//! and a positive pitch looks up.

mod cast;
mod coarse;
mod dress;
mod gl;
mod ground;
mod pipes;
mod props;
mod renderer;
mod shadows;
mod trim;

pub use dress::{Piece, PieceKind, PieceMaterial, PieceVertex, SoilVertex};
pub use gl::Detail;
pub use mole_art::characters::{Action, Kind};
pub use mole_art::effects::Burst;
pub use mole_art::home::Home;
pub use mole_art::soil::{Service, Soil};
pub use pipes::Pipe;
pub use renderer::{
    Charge, Cloud, CloudKind, Frame, Level, Person, Place, Renderer, Sonar, Stats, Trap,
};
