//! Engine-free basics shared by the game crates.
//!
//! Units everywhere: metres, seconds, radians. Y points up and the lawn is at `y = 0`.

mod fixed_step;

pub use fixed_step::FixedStep;
