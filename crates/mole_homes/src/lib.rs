//! What each level looks like: colours, roof shapes, rooms with furniture, garden things and time
//! of day. It holds no rules. Furniture and garden things are decoration, so they pay nothing and
//! block nobody. Large furniture falls by itself: `mole_art::home::Home::bodies` lists it for the
//! simulation. `mole_render` draws the result.

pub mod furniture;
mod looks;
mod rooms;
mod shape;
mod shell;
pub mod things;

pub use looks::home;
