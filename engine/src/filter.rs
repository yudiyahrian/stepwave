//! Filters and oscillators, the parts that every instrument is made of.

use crate::math::sine;

/// A filter with three outputs, in the form by Andrew Simper. It stays calm while its frequency
/// moves, which many simpler ones do not.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filter {
    a: [f32; 3],
    k: f32,
    s: [f32; 2],
}

/// What comes out of a [`Filter`].
#[derive(Clone, Copy, Debug)]
pub struct Bands {
    pub low: f32,
    pub band: f32,
    pub high: f32,
}

impl Filter {
    /// `sharp` goes from 0, which is soft, to 1, which whistles.
    pub fn set(&mut self, frequency: f32, sharp: f32, rate: f32) {
        let turns = (frequency / rate).clamp(0.0005, 0.49) * 0.5;
        // The tangent.
        let g = sine(turns) / sine(turns + 0.25);
        self.k = 1.41 * (1.0 - sharp) + 0.05;
        let first = 1.0 / (1.0 + g * (g + self.k));
        self.a = [first, g * first, g * g * first];
    }

    pub fn run(&mut self, input: f32) -> Bands {
        let [a, b, c] = self.a;
        let rest = input - self.s[1];
        let band = a * self.s[0] + b * rest;
        let low = self.s[1] + b * self.s[0] + c * rest;
        self.s = [2.0 * band - self.s[0], 2.0 * low - self.s[1]];
        // The band is scaled, so that a sharp filter does not get louder.
        Bands { low, band: band * self.k, high: input - self.k * band - low }
    }
}

/// The simplest filter there is. Takes the edge off.
#[derive(Clone, Copy, Debug, Default)]
pub struct Smooth(pub f32);

impl Smooth {
    /// Moves a part of the way to `goal`.
    pub fn to(&mut self, goal: f32, part: f32) -> f32 {
        self.0 += (goal - self.0) * part;
        self.0
    }
}

/// A wave that repeats. Its corners are rounded where they fall between two samples (PolyBLEP).
/// Without that, high notes would come with wrong tones that go down when the note goes up.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wave {
    pub phase: f32,
}

impl Wave {
    fn step(&mut self, by: f32) -> f32 {
        let now = self.phase;
        self.phase += by;
        self.phase -= self.phase.floor();
        now
    }

    /// `by` is the part of a turn per sample.
    pub fn saw(&mut self, by: f32) -> f32 {
        let phase = self.step(by);
        2.0 * phase - 1.0 - corner(phase, by)
    }

    /// `width` is the part of the turn that is high.
    pub fn pulse(&mut self, by: f32, width: f32) -> f32 {
        let phase = self.step(by);
        let fall = phase - width;
        let fall = if fall < 0.0 { fall + 1.0 } else { fall };
        let flat = if phase < width { 1.0 } else { -1.0 };
        // Without the middle, so that the width does not move the wave up or down.
        flat + corner(phase, by) - corner(fall, by) - (2.0 * width - 1.0)
    }
}

/// What to add around a jump from -1 to 1 at the start of the turn.
fn corner(phase: f32, by: f32) -> f32 {
    if phase < by {
        let x = phase / by;
        2.0 * x - x * x - 1.0
    } else if phase > 1.0 - by {
        let x = (phase - 1.0) / by;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}
