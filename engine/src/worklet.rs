//! The engine as the audio thread of a browser sees it: a piece of memory and a few functions.

#![allow(unsafe_code)] // For the names. The other side is JavaScript and finds them by name.

use crate::song::Song;
use crate::{Command, Engine, Report};
use std::cell::RefCell;

/// Browsers ask for 128 samples at a time. Nobody asks for more than this.
const MOST_FRAMES: usize = 2048;

struct Worklet {
    engine: Engine,
    inbox: [u8; Command::MOST_BYTES],
    left: [f32; MOST_FRAMES],
    right: [f32; MOST_FRAMES],
    report: Report,
    numbers: [f32; Report::SIZE],
}

thread_local! {
    static WORKLET: RefCell<Option<Box<Worklet>>> = const { RefCell::new(None) };
}

/// Runs `use_it` with the engine. Before the start there is none, and the answer is zero.
fn with<T: Default>(use_it: impl FnOnce(&mut Worklet) -> T) -> T {
    WORKLET.with_borrow_mut(|worklet| worklet.as_deref_mut().map(use_it).unwrap_or_default())
}

#[unsafe(no_mangle)]
pub extern "C" fn start(rate: f32) {
    let worklet = Worklet {
        engine: Engine::new(rate),
        inbox: [0; Command::MOST_BYTES],
        left: [0.0; MOST_FRAMES],
        right: [0.0; MOST_FRAMES],
        report: Report::default(),
        numbers: [0.0; Report::SIZE],
    };
    WORKLET.set(Some(Box::new(worklet)));
}

/// Where to put the bytes of a [`Command`].
#[unsafe(no_mangle)]
pub extern "C" fn inbox() -> usize {
    with(|worklet| worklet.inbox.as_ptr() as usize)
}

/// Reads the command in the inbox.
#[unsafe(no_mangle)]
pub extern "C" fn receive(length: usize) {
    with(|worklet| {
        if let Some(command) = worklet.inbox.get(..length).and_then(Command::from_bytes) {
            worklet.engine.command(command);
        }
    });
}

/// Calculates the next samples of both channels.
#[unsafe(no_mangle)]
pub extern "C" fn render(frames: usize) {
    with(|worklet| {
        let frames = frames.min(MOST_FRAMES);
        worklet.engine.render(&mut worklet.left[..frames], &mut worklet.right[..frames]);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn left() -> usize {
    with(|worklet| worklet.left.as_ptr() as usize)
}

#[unsafe(no_mangle)]
pub extern "C" fn right() -> usize {
    with(|worklet| worklet.right.as_ptr() as usize)
}

/// Writes a new report and returns where it is.
#[unsafe(no_mangle)]
pub extern "C" fn report() -> usize {
    with(|worklet| {
        worklet.engine.report(&mut worklet.report);
        worklet.report.write(&mut worklet.numbers);
        worklet.numbers.as_ptr() as usize
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn report_size() -> usize {
    Report::SIZE
}

const _: () = assert!(Song::MOST_BYTES < Command::MOST_BYTES);
