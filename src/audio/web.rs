//! Sound in a browser. The other half of this file is `web/audio.js`.

#![allow(unsafe_code)] // Calls to JavaScript count as unsafe.

use stepwave_engine::{Command, Report};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(module = "/web/audio.js")]
extern "C" {
    fn prepare();
    fn send(bytes: &[u8]);
    fn latest(numbers: &mut [f32]) -> bool;
    fn latency() -> f32;
    fn problem() -> Option<String>;
    fn download(name: &str, bytes: &[u8]);
    /// Whether this person asked the system for less motion.
    pub fn calm() -> bool;
    /// The address of this page without the song.
    pub fn home() -> String;
    /// Writes the song into the address, so that a reload keeps it.
    pub fn keep(address: &str);
}

pub struct Speakers {
    numbers: Vec<f32>,
}

impl Speakers {
    #[allow(clippy::unnecessary_wraps)] // On a computer it can fail.
    pub fn open() -> Option<Self> {
        prepare();
        Some(Self { numbers: vec![0.0; Report::SIZE] })
    }

    pub fn send(&self, command: Command) {
        send(&command.to_bytes());
    }

    pub fn listen(&mut self, report: &mut Report) -> bool {
        if latest(&mut self.numbers)
            && let Some(new) = Report::read(&self.numbers)
        {
            *report = new;
            return true;
        }
        false
    }

    pub fn latency(&self) -> f32 {
        latency()
    }

    pub fn problem(&self) -> Option<String> {
        problem()
    }
}

/// Gives the file to the person as a download.
pub fn save(name: &str, bytes: &[u8]) -> String {
    download(name, bytes);
    format!("Saved {name} to your downloads.")
}
