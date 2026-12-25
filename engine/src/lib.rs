//! The sound of Stepwave: seven instruments, a sequencer and two effects.
//!
//! After the start, nothing in here allocates or waits. It runs on the audio thread, where being
//! late by a few milliseconds is a click that everybody hears. It has no dependencies either, so
//! the version for the browser is one small WebAssembly file that needs nothing from outside.

mod effects;
mod engine;
mod filter;
mod instruments;
mod math;
pub mod song;
#[cfg(target_arch = "wasm32")]
mod worklet;

pub use engine::{Command, Engine, MASTER_SCOPE, Report, SCOPE_EVERY, TRACK_SCOPE};
pub use math::sine;

/// Left and right.
pub type Frame = [f32; 2];
