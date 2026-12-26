//! The look of the game, with no engine attached.
//!
//! Everything here is generated in code: plain vertex and index buffers, joint
//! matrices, one small tiling texture and GLSL ES 3.00 shader source. There are
//! no asset files to download, and any renderer can use the output.
//!
//! Conventions: metres, Y up, models face +Z, counter-clockwise front faces,
//! ground at `y = 0`. The rules behind the look are in `ART_DIRECTION.md`.

pub mod animals;
pub mod ao;
pub mod characters;
pub mod coarse;
pub mod daylight;
pub mod detail;
pub mod effects;
pub mod finish;
pub mod foliage;
pub mod garden;
pub mod home;
pub mod house;
pub mod mesh;
pub mod palette;
pub mod shader;
pub mod sky;
pub mod soil;
pub mod sward;
pub mod texture;
pub mod things;
pub mod tools;
pub mod weather;
pub mod yard;

pub use mesh::{Material, Mesh, Vertex};
