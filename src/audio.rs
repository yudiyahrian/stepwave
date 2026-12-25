//! The way to the speakers.
//!
//! The engine lives on the thread that fills the buffer of the sound card. This side only sends
//! commands to it, and gets reports back.

#[cfg(not(target_arch = "wasm32"))]
#[path = "audio/native.rs"]
mod platform;
#[cfg(target_arch = "wasm32")]
#[path = "audio/web.rs"]
mod platform;

pub use platform::{calm, save};
#[cfg(target_arch = "wasm32")]
pub use platform::{home, keep};
use stepwave_engine::{Command, Engine, Report};

enum Output {
    Speakers(platform::Speakers),
    /// Without a sound card, for example in a test, time still goes on.
    Clock {
        engine: Box<Engine>,
        owed: f32,
    },
}

pub struct Audio {
    output: Output,
    report: Box<Report>,
}

impl Audio {
    pub fn new() -> Self {
        platform::Speakers::open().map_or_else(Self::silent, |speakers| Self::with(Output::Speakers(speakers)))
    }

    pub fn silent() -> Self {
        Self::with(Output::Clock { engine: Box::new(Engine::new(48_000.0)), owed: 0.0 })
    }

    fn with(output: Output) -> Self {
        Self { output, report: Box::default() }
    }

    pub fn send(&mut self, command: Command) {
        match &mut self.output {
            Output::Speakers(speakers) => speakers.send(command),
            Output::Clock { engine, .. } => engine.command(command),
        }
    }

    /// Whether there is a new report since the last time.
    pub fn listen(&mut self, seconds: f32) -> bool {
        match &mut self.output {
            Output::Speakers(speakers) => speakers.listen(&mut self.report),
            Output::Clock { engine, owed } => {
                *owed = (*owed + seconds * 48_000.0).min(48_000.0);
                let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
                while *owed >= 64.0 {
                    engine.render(&mut left, &mut right);
                    *owed -= 64.0;
                }
                engine.report(&mut self.report);
                true
            }
        }
    }

    pub fn report(&self) -> &Report {
        &self.report
    }

    /// Seconds between the engine and the ear.
    pub fn latency(&self) -> f32 {
        match &self.output {
            Output::Speakers(speakers) => speakers.latency().clamp(0.0, 0.5),
            Output::Clock { .. } => 0.0,
        }
    }

    /// Why nothing can be heard, if that is the case.
    pub fn problem(&self) -> Option<String> {
        match &self.output {
            Output::Speakers(speakers) => speakers.problem(),
            Output::Clock { .. } => None,
        }
    }
}

impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}
