//! Tools that stop what the other side sends, if somebody uses them at the right moment. The quiet
//! ones, which only stand there, are in `arms/shield.rs`.

mod trampoline;

pub(crate) use trampoline::Trampoline;
