//! Echo and room, the two effects that all instruments share.

use crate::Frame;
use crate::filter::Smooth;
use crate::math::{exp2, flush, mix};

/// Remembers the last samples.
#[derive(Debug)]
struct Line {
    samples: Box<[f32]>,
    at: usize,
}

impl Line {
    fn new(length: usize) -> Self {
        Self { samples: vec![0.0; length.max(1)].into(), at: 0 }
    }

    /// Puts one sample in and moves on.
    fn push(&mut self, x: f32) {
        self.samples[self.at] = flush(x);
        self.at = if self.at + 1 == self.samples.len() { 0 } else { self.at + 1 };
    }

    /// The oldest sample.
    fn oldest(&self) -> f32 {
        self.samples[self.at]
    }

    /// The sample from `ago` samples before, also between two of them.
    fn read(&self, ago: f32) -> f32 {
        let ago = ago.clamp(1.0, self.samples.len() as f32 - 2.0);
        let whole = ago as usize;
        let get = |ago: usize| {
            let at = self.at + self.samples.len() - ago;
            self.samples[if at >= self.samples.len() { at - self.samples.len() } else { at }]
        };
        mix(get(whole), get(whole + 1), ago - whole as f32)
    }
}

/// Jumps from left to right, and gets softer and darker with every jump.
#[derive(Debug)]
pub struct Echo {
    lines: [Line; 2],
    time: f32,
    dull: [Smooth; 2],
    rumble: Smooth,
    /// Per sample, for the two filters.
    parts: [f32; 2],
}

impl Echo {
    /// In seconds. Enough for the slowest song.
    const LONGEST: f32 = 0.8;
    const BACK: f32 = 0.42;

    pub fn new(rate: f32) -> Self {
        let line = || Line::new((Self::LONGEST * rate) as usize + 4);
        let part = |frequency: f32| 1.0 - exp2(-9.0647 * frequency / rate);
        Self {
            lines: [line(), line()],
            time: 0.0,
            dull: Default::default(),
            rumble: Smooth::default(),
            parts: [part(3800.0), part(180.0)],
        }
    }

    /// `time` is the length of a jump, in samples.
    pub fn run(&mut self, input: f32, time: f32) -> Frame {
        // When the tempo changes, it glides to the new time like a tape.
        self.time = if self.time == 0.0 { time } else { mix(self.time, time, 0.0002) };
        let heard = [self.lines[0].read(self.time), self.lines[1].read(self.time)];
        let [left, right] = [self.dull[0].to(heard[0], self.parts[0]), self.dull[1].to(heard[1], self.parts[0])];
        let again = input + right * Self::BACK;
        self.lines[0].push(again - self.rumble.to(again, self.parts[1]));
        self.lines[1].push(left);
        [left, right]
    }
}

/// Eight delays that feed each other. Their lengths have nothing in common, so the echoes never
/// line up, and the ear hears a room.
#[derive(Debug)]
pub struct Room {
    blur: [[Line; 2]; 2],
    lines: [Line; 8],
    dull: [Smooth; 8],
    keep: [f32; 8],
    part: f32,
}

impl Room {
    const LENGTHS: [f32; 8] = [0.0297, 0.0371, 0.0411, 0.0437, 0.0533, 0.0617, 0.0719, 0.0839];
    /// Seconds until the room is silent, which means a thousandth.
    const RING: f32 = 1.7;

    pub fn new(rate: f32) -> Self {
        let line = |seconds: f32| Line::new((seconds * rate) as usize);
        Self {
            blur: [[line(0.0051), line(0.0123)], [line(0.0047), line(0.0131)]],
            lines: Self::LENGTHS.map(line),
            dull: Default::default(),
            keep: Self::LENGTHS.map(|seconds| exp2(-9.9658 * seconds / Self::RING) / 8.0_f32.sqrt()),
            part: 1.0 - exp2(-9.0647 * 5200.0 / rate),
        }
    }

    pub fn run(&mut self, mut input: Frame) -> Frame {
        for (x, blur) in input.iter_mut().zip(&mut self.blur) {
            for line in blur {
                let old = line.oldest();
                let new = *x + 0.6 * old;
                line.push(new);
                *x = old - 0.6 * new;
            }
        }
        let mut waves = [0.0; 8];
        for ((wave, line), dull) in waves.iter_mut().zip(&self.lines).zip(&mut self.dull) {
            *wave = dull.to(line.oldest(), self.part);
        }
        let out = [waves[0] - waves[2] + waves[4] - waves[6], waves[1] - waves[3] + waves[5] - waves[7]];
        // Every delay goes into every other one, and the energy stays the same (Hadamard).
        for half in [4, 2, 1] {
            for n in (0..8).filter(|n| n & half == 0) {
                (waves[n], waves[n + half]) = (waves[n] + waves[n + half], waves[n] - waves[n + half]);
            }
        }
        for (n, (line, wave)) in self.lines.iter_mut().zip(waves).enumerate() {
            line.push(input[n % 2] + wave * self.keep[n]);
        }
        out.map(|x| 0.35 * x)
    }
}
