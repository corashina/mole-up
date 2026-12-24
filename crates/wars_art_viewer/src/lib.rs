//! Shows a fight in a browser: two houses that really break, the tools, the hands and the
//! neighbour. It draws with `wars_render`, as the game does.

pub mod level;
#[cfg(target_arch = "wasm32")]
mod limp;
pub mod scenes;
pub mod sky;

#[cfg(target_arch = "wasm32")]
mod fight;
#[cfg(target_arch = "wasm32")]
mod rows;
#[cfg(target_arch = "wasm32")]
mod web;
