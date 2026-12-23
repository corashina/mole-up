//! What each level looks like: colours, roof shapes, rooms with furniture, garden things and time
//! of day. It holds no rules. Furniture and garden things are decoration, so they pay nothing and
//! block nobody. `mole_render` draws the result.

pub mod furniture;
mod looks;
mod rooms;
mod shape;
mod shell;
pub mod things;
pub mod trimmings;

pub use looks::home;
