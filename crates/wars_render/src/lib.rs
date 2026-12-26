//! Draws the game with WebGL2.
//!
//! The caller owns the canvas, its size and the frame loop. It hands over soil and house pieces
//! as plain arrays, so this crate depends on neither the browser nor the simulation.
//!
//! ```ignore
//! let mut renderer = Renderer::new(gl)?;             // ready to draw soil and sky at once
//! renderer.set_level(Level { half, fence_height, sites: [yours, theirs] });
//! renderer.set_pieces([yours, theirs])?;             // once for each level
//! renderer.set_soil(chunk, &soil)?;                  // whenever a chunk changed
//! renderer.burst(Burst::Dig(Soil::Topsoil), at, dir);   // for each event that makes dust
//! renderer.frame(&Frame { size, eye, yaw, pitch, dt, places: &places, ..Frame::default() })?;
//! ```
//!
//! Units are metres, seconds and radians. Y is up and the lawn is at `y = 0`. The camera
//! looks along `(sin yaw * cos pitch, sin pitch, -cos yaw * cos pitch)`: a positive yaw turns right
//! and a positive pitch looks up.

mod build;
mod cast;
mod daylight;
mod dress;
mod fine;
mod finish;
mod gl;
mod ground;
mod lamps;
mod limp;
mod props;
mod renderer;
mod rooms;
mod runs;
mod shadows;
mod sky;
mod small;
mod sward;
mod tools;
mod torn;
mod trim;
mod weather;
mod zones;

pub use dress::{Piece, PieceKind, PieceMaterial, PieceVertex, SoilVertex};
pub use gl::Detail;
pub use renderer::{Frame, Level, Person, Place, Renderer, Site, Stats};
pub use tools::{Animal, Catapult, Hands, Loot, Mark, Plane, Thing, in_net, in_pot};
pub use wars_art::animals::{AnimalAction, AnimalKind, JUMP_SECONDS, STARTLED_SECONDS};
pub use wars_art::characters::{Action, BEAT_SECONDS, Carried, Kind, Limp, held_at, measures};
pub use wars_art::effects::Burst;
pub use wars_art::home::Home;
pub use wars_art::soil::Soil;
pub use wars_art::things::ThingKind;
pub use wars_art::tools::hands::{Hold, NET_SWING};
pub use wars_art::tools::support::GRILL_SIDE;
pub use weather::Storm;
