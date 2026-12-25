//! Sound on a computer.

use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use stepwave_engine::{Command, Engine, Report, SCOPE_EVERY};

/// The report, and whether it is new.
type Mailbox = Arc<Mutex<(Report, bool)>>;

pub struct Speakers {
    commands: Sender<Command>,
    mailbox: Mailbox,
    /// The sound stops when this is dropped.
    _stream: cpal::Stream,
}

impl Speakers {
    pub fn open() -> Option<Self> {
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?;
        let (commands, inbox) = channel();
        let mailbox = Mailbox::default();
        let start = match config.sample_format() {
            SampleFormat::F32 => play::<f32>,
            SampleFormat::I16 => play::<i16>,
            SampleFormat::I32 => play::<i32>,
            SampleFormat::U16 => play::<u16>,
            _ => return None,
        };
        let stream = start(&device, config.into(), inbox, mailbox.clone())?;
        stream.play().ok()?;
        Some(Self { commands, mailbox, _stream: stream })
    }

    pub fn send(&self, command: Command) {
        // It only fails when the sound card is gone.
        let _ = self.commands.send(command);
    }

    pub fn listen(&self, report: &mut Report) -> bool {
        let Ok(mut mail) = self.mailbox.lock() else { return false };
        if mail.1 {
            report.clone_from(&mail.0);
        }
        std::mem::take(&mut mail.1)
    }

    pub fn latency(&self) -> f32 {
        0.02
    }

    pub fn problem(&self) -> Option<String> {
        None
    }
}

fn play<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    inbox: Receiver<Command>,
    mailbox: Mailbox,
) -> Option<cpal::Stream> {
    let mut engine = Engine::new(config.sample_rate as f32);
    let channels = usize::from(config.channels);
    let (mut left, mut right) = ([0.0; 256], [0.0; 256]);
    let mut since = 0;
    let fill = move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
        inbox.try_iter().for_each(|command| engine.command(command));
        for part in data.chunks_mut(256 * channels) {
            let count = part.len() / channels;
            engine.render(&mut left[..count], &mut right[..count]);
            for (n, frame) in part.chunks_mut(channels).enumerate() {
                for (channel, sample) in frame.iter_mut().enumerate() {
                    let x = if channels == 1 { (left[n] + right[n]) * 0.5 } else { [left[n], right[n]][channel % 2] };
                    *sample = T::from_sample(x);
                }
            }
            since += count;
        }
        // If the window is reading right now, it gets the next one. Never wait here.
        if since >= SCOPE_EVERY
            && let Ok(mut mail) = mailbox.try_lock()
        {
            engine.report(&mut mail.0);
            (mail.1, since) = (true, 0);
        }
    };
    device.build_output_stream(config, fill, |error| eprintln!("Sound: {error}"), None).ok()
}

/// Writes the file into the folder where the program was started.
pub fn save(name: &str, bytes: &[u8]) -> String {
    match std::fs::write(name, bytes) {
        Ok(()) => format!("Saved {name} in the folder you started Stepwave from."),
        Err(error) => format!("Could not save {name}: {error}"),
    }
}

/// Whether this person asked the system for less motion. Only browsers can tell.
pub const fn calm() -> bool {
    false
}
