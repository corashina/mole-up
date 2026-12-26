//! Tools that stop what the other side sends, if somebody uses them at the right moment. The quiet
//! ones, which only stand there, are in `cardboard.rs` and `arms/shield.rs`.

mod cardboard;
mod net;
mod rug;
mod trampoline;

pub(crate) use cardboard::CardboardHouse;
pub(crate) use net::ButterflyNet;
pub(crate) use rug::{Rug, rolls};
pub(crate) use trampoline::Trampoline;
