//! The seven instruments. All of them are calculated, there is no recording anywhere.
//!
//! Every instrument has a function that starts a sound, and `add`, which adds the next samples to
//! what is already there. Knobs arrive as numbers from 0 to 1.

use crate::Frame;
use crate::filter::{Filter, Wave};
use crate::math::{Noise, exp2, fade, mix, sine, squash, sweep};

/// Below this, a sound is over.
const QUIET: f32 = 1e-4;

/// Hides the jump when a sound is cut off by the next one.
#[derive(Clone, Copy, Debug, Default)]
struct Seam {
    last: f32,
    rest: f32,
}

impl Seam {
    /// The next sample starts something new. What was there fades out in about a millisecond.
    fn cut(&mut self) {
        self.rest = self.last;
    }

    fn run(&mut self, x: f32) -> f32 {
        self.rest = if self.rest.abs() < QUIET { 0.0 } else { self.rest * 0.985 };
        self.last = x + self.rest;
        self.last
    }
}

fn add_mono(frame: &mut Frame, x: f32) {
    frame[0] += x;
    frame[1] += x;
}

/// A sine that starts high and falls fast. The fall is what sounds like a stick on a skin.
#[derive(Debug, Default)]
pub struct Kick {
    phase: f32,
    body: f32,
    bend: f32,
    click: f32,
    loud: f32,
    seam: Seam,
    noise: Noise,
}

impl Kick {
    pub fn hit(&mut self, loud: f32) {
        self.seam.cut();
        (self.phase, self.loud) = (0.0, loud);
        (self.body, self.bend, self.click) = (1.0, 1.0, 1.0);
    }

    pub fn add(&mut self, out: &mut [Frame], [tune, punch, length]: [f32; 3], rate: f32) {
        if self.body < QUIET {
            return;
        }
        let base = sweep(38.0, 72.0, tune) / rate;
        let depth = mix(1.5, 8.0, punch);
        let body = fade(sweep(0.07, 0.6, length), rate);
        let bend = fade(mix(0.045, 0.02, punch), rate);
        let click = fade(0.0022, rate);
        for frame in out {
            self.phase += base * (1.0 + depth * self.bend);
            let x = 1.5 * sine(self.phase) * self.body + 0.35 * punch * self.noise.next() * self.click;
            add_mono(frame, self.seam.run(squash(x) * self.loud));
            self.body *= body;
            self.bend *= bend;
            self.click *= click;
        }
    }
}

/// Two tones for the skin, noise for the wires below it.
#[derive(Debug, Default)]
pub struct Snare {
    phases: [f32; 2],
    skin: f32,
    wires: f32,
    loud: f32,
    filter: Filter,
    seam: Seam,
    noise: Noise,
}

impl Snare {
    pub fn hit(&mut self, loud: f32) {
        self.seam.cut();
        (self.phases, self.loud) = ([0.0; 2], loud);
        (self.skin, self.wires) = (1.0, 1.0);
    }

    pub fn add(&mut self, out: &mut [Frame], [tune, snap, length]: [f32; 3], rate: f32) {
        if self.skin.max(self.wires) < QUIET {
            return;
        }
        let base = sweep(130.0, 260.0, tune) / rate;
        let skin = fade(mix(0.05, 0.1, length), rate);
        let wires = fade(sweep(0.035, 0.28, length), rate);
        self.filter.set(sweep(900.0, 3200.0, snap), 0.15, rate);
        for frame in out {
            // The skin is tighter right after the hit, so the tone starts higher.
            let by = base * (1.0 + 0.7 * self.skin * self.skin);
            self.phases[0] += by;
            self.phases[1] += by * 1.72;
            let tone = 0.75 * sine(self.phases[0]) + 0.4 * sine(self.phases[1]);
            let noise = self.filter.run(self.noise.next()).high;
            let x = mix(1.0, 0.6, snap) * tone * self.skin + mix(0.4, 0.95, snap) * noise * self.wires;
            add_mono(frame, self.seam.run(squash(1.3 * x) * self.loud));
            self.skin *= skin;
            self.wires *= wires;
        }
    }
}

/// Many hands are never quite together: three short bursts of noise, and then the room.
#[derive(Debug, Default)]
pub struct Clap {
    bursts: u8,
    wait: f32,
    level: f32,
    loud: f32,
    filter: Filter,
    seam: Seam,
    noise: Noise,
}

impl Clap {
    pub fn hit(&mut self, loud: f32) {
        self.seam.cut();
        (self.bursts, self.wait, self.level, self.loud) = (3, 0.0, 1.0, loud);
    }

    pub fn add(&mut self, out: &mut [Frame], [tone, spread, length]: [f32; 3], rate: f32) {
        if self.level < QUIET {
            return;
        }
        let gap = mix(0.005, 0.017, spread) * rate;
        let burst = fade(0.004, rate);
        let tail = fade(sweep(0.03, 0.25, length), rate);
        self.filter.set(sweep(750.0, 1900.0, tone), 0.45, rate);
        for frame in out {
            if self.bursts > 0 {
                if self.wait <= 0.0 {
                    self.bursts -= 1;
                    self.wait += gap;
                    self.level = 1.0;
                }
                self.wait -= 1.0;
            }
            let bands = self.filter.run(self.noise.next());
            let x = (2.6 * bands.band + 0.25 * bands.high) * self.level;
            add_mono(frame, self.seam.run(squash(x) * self.loud));
            self.level *= if self.bursts > 0 { burst } else { tail };
        }
    }
}

/// Six waves that do not fit together sound like metal. A hard hit rings on, like an open hat.
#[derive(Debug, Default)]
pub struct Hat {
    waves: [Wave; 6],
    level: f32,
    loud: f32,
    open: bool,
    filters: [Filter; 2],
    seam: Seam,
    noise: Noise,
}

impl Hat {
    pub fn hit(&mut self, loud: f32, open: bool) {
        self.seam.cut();
        (self.level, self.loud, self.open) = (1.0, loud, open);
    }

    pub fn add(&mut self, out: &mut [Frame], [tone, grit, length]: [f32; 3], rate: f32) {
        if self.level < QUIET {
            return;
        }
        let base = sweep(230.0, 520.0, tone) / rate;
        let steps = [1.0, 1.483, 1.8, 2.546, 2.63, 3.897].map(|ratio| base * ratio);
        let long = if self.open { 5.0 } else { 1.0 };
        let level = fade(sweep(0.014, 0.12, length) * long, rate);
        self.filters[0].set(sweep(6500.0, 11_000.0, tone), 0.3, rate);
        self.filters[1].set(sweep(5500.0, 9000.0, tone), 0.1, rate);
        for frame in out {
            let metal: f32 = self.waves.iter_mut().zip(steps).map(|(wave, by)| wave.pulse(by, 0.5)).sum();
            let x = mix(0.5 * metal, 1.4 * self.noise.next(), 0.8 * grit);
            let band = self.filters[0].run(x).band;
            let x = self.filters[1].run(1.6 * band).high;
            add_mono(frame, self.seam.run(squash(1.5 * x * self.level) * self.loud));
            self.level *= level;
        }
    }
}

/// How loud a held note is. Rises quickly, sinks slowly, and falls when the key is let go.
#[derive(Clone, Copy, Debug, Default)]
struct Hand {
    down: bool,
    /// Goes to 1 while the key is down.
    press: f32,
    /// Starts at 1 and sinks.
    strength: f32,
}

impl Hand {
    fn press(&mut self) {
        (self.down, self.strength) = (true, 1.0);
    }

    fn is_quiet(&self) -> bool {
        self.press * self.strength < QUIET && !self.down
    }
}

/// One saw and a square an octave below, through two filters that close after the start.
#[derive(Debug, Default)]
pub struct Bass {
    waves: [Wave; 2],
    by: f32,
    hand: Hand,
    open: f32,
    filters: [Filter; 2],
}

impl Bass {
    pub fn press(&mut self, frequency: f32, rate: f32) {
        self.by = frequency / rate;
        self.open = 1.0;
        self.hand.press();
    }

    pub fn release(&mut self) {
        self.hand.down = false;
    }

    pub fn add(&mut self, out: &mut [Frame], [bright, bite, length]: [f32; 3], rate: f32) {
        if self.hand.is_quiet() {
            return;
        }
        let strength = fade(sweep(0.12, 2.5, length), rate);
        let part = 1.0 - fade(if self.hand.down { 0.002 } else { 0.02 }, rate);
        let goal = f32::from(u8::from(self.hand.down));
        let cutoff = sweep(110.0, 2600.0, bright) * exp2(self.open * mix(0.6, 3.6, bite));
        self.filters[0].set(cutoff, mix(0.1, 0.8, bite), rate);
        self.filters[1].set(cutoff * 1.4, 0.0, rate);
        self.open *= exp2(-(out.len() as f32) / (rate * sweep(0.035, 0.35, length)));
        for frame in out {
            let x = 0.62 * self.waves[0].saw(self.by) + 0.42 * self.waves[1].pulse(self.by * 0.5, 0.5);
            let low = self.filters[0].run(x).low;
            let x = self.filters[1].run(low).low;
            self.hand.press = mix(self.hand.press, goal, part);
            add_mono(frame, 0.8 * squash(1.5 * x * self.hand.press * self.hand.strength));
            self.hand.strength *= strength;
        }
    }
}

/// Three notes at once.
#[derive(Clone, Copy, Debug, Default)]
struct Chord {
    waves: [[Wave; 2]; 3],
    by: [f32; 3],
    hand: Hand,
    open: f32,
    filters: [Filter; 2],
}

/// Soft saws in pairs that are slightly out of tune with each other. Two chords can sound at the
/// same time, so the last one fades out while the next one starts.
#[derive(Debug, Default)]
pub struct Chords {
    chords: [Chord; 2],
    now: usize,
    drift: f32,
}

impl Chords {
    pub fn press(&mut self, frequencies: [f32; 3], rate: f32) {
        self.release();
        self.now ^= 1;
        let chord = &mut self.chords[self.now];
        chord.by = frequencies.map(|frequency| frequency / rate);
        chord.open = 1.0;
        chord.hand.press();
    }

    pub fn release(&mut self) {
        self.chords[self.now].hand.down = false;
    }

    pub fn add(&mut self, out: &mut [Frame], [bright, width, length]: [f32; 3], rate: f32) {
        self.drift += out.len() as f32 * 0.31 / rate;
        self.drift -= self.drift.floor();
        let strength = fade(sweep(0.18, 5.0, length), rate);
        let apart = mix(0.0008, 0.0075, width) * (1.0 + 0.25 * sine(self.drift));
        let side = mix(0.15, 0.85, width);
        for chord in &mut self.chords {
            if chord.hand.is_quiet() {
                continue;
            }
            let part = 1.0 - fade(if chord.hand.down { 0.012 } else { sweep(0.04, 0.7, length) }, rate);
            let goal = f32::from(u8::from(chord.hand.down));
            let cutoff = sweep(260.0, 5200.0, bright) * exp2(1.3 * chord.open);
            chord.filters.iter_mut().for_each(|filter| filter.set(cutoff, 0.12, rate));
            chord.open *= exp2(-(out.len() as f32) / (rate * sweep(0.08, 0.9, length)));
            for frame in out.iter_mut() {
                let mut sum = [0.0; 2];
                for (pair, by) in chord.waves.iter_mut().zip(chord.by) {
                    let (a, b) = (pair[0].saw(by * (1.0 + apart)), pair[1].saw(by * (1.0 - apart)));
                    sum[0] += a + b * (1.0 - side);
                    sum[1] += b + a * (1.0 - side);
                }
                chord.hand.press = mix(chord.hand.press, goal, part);
                let loud = 0.2 * chord.hand.press * chord.hand.strength;
                for ((frame, filter), x) in frame.iter_mut().zip(&mut chord.filters).zip(sum) {
                    *frame += filter.run(x).low * loud;
                }
                chord.hand.strength *= strength;
            }
        }
    }
}

/// A tone that swings and dies away, turned a little further with every sample.
#[derive(Clone, Copy, Debug, Default)]
struct Tone {
    x: f32,
    y: f32,
    turn: [f32; 2],
}

/// How high the tones of a key are above the lowest one, how loud they are, and how long they
/// ring. On a string they would be 2, 3 and 4 times as high. That they are not is what makes a
/// piece of metal sound like metal.
const KEY: [[f32; 3]; 8] = [
    [1.0, 0.8, 1.0],
    [2.39, 0.4, 0.6],
    [2.78, 0.9, 0.6],
    [4.75, 0.6, 0.4],
    [5.08, 0.6, 0.4],
    [5.96, 0.5, 0.3],
    [9.1, 0.35, 0.18],
    [12.4, 0.2, 0.1],
];

/// One key that was struck.
#[derive(Clone, Copy, Debug, Default)]
struct Key {
    /// Every tone, and next to it the same one from the second key of the pair.
    tones: [Tone; 2 * KEY.len()],
    /// Sinks when a hand damps the key.
    level: f32,
    damped: bool,
    /// From -1, left, to 1, right.
    place: f32,
}

/// The bronze keys of a gamelan, struck with a wooden mallet. The player damps the last key while
/// striking the next one. On Bali such instruments come in pairs that are tuned slightly apart, so
/// that they shimmer together.
#[derive(Debug, Default)]
pub struct Saron {
    keys: [Key; 6],
    next: usize,
    knock: f32,
    filter: Filter,
    noise: Noise,
}

impl Saron {
    pub fn strike(&mut self, frequency: f32, place: f32, [mallet, shimmer, length]: [f32; 3], rate: f32) {
        for key in &mut self.keys {
            key.damped = true;
        }
        let ring = sweep(0.12, 2.6, length) * (262.0 / frequency).sqrt();
        let tone = |[ratio, loud, long]: [f32; 3], apart: f32, part: f32| {
            let turns = (frequency * ratio + apart) / rate;
            if turns > 0.45 {
                return Tone::default();
            }
            // A soft mallet leaves out the high tones.
            let loud = loud * part * exp2((1.0 - ratio) * 0.6 * (1.0 - mallet).powi(3));
            let fade = fade(ring * long, rate);
            Tone { x: loud, y: 0.0, turn: [sine(turns + 0.25) * fade, sine(turns) * fade] }
        };
        let mut tones = [Tone::default(); 2 * KEY.len()];
        for (pair, from) in tones.chunks_mut(2).zip(KEY) {
            pair.copy_from_slice(&[tone(from, 0.0, 1.0), tone(from, 6.5, shimmer)]);
        }
        self.keys[self.next] = Key { tones, level: 1.0, damped: false, place };
        self.next = (self.next + 1) % self.keys.len();
        self.knock = mix(0.3, 1.3, mallet);
    }

    pub fn add(&mut self, out: &mut [Frame], [mallet, _, length]: [f32; 3], rate: f32) {
        let damp = fade(sweep(0.03, 1.6, length), rate);
        for key in &mut self.keys {
            let energy: f32 = key.tones.iter().map(|tone| tone.x * tone.x + tone.y * tone.y).sum();
            if energy * key.level * key.level < QUIET * QUIET {
                *key = Key::default();
                continue;
            }
            let sides = [0.36 - 0.22 * key.place, 0.36 + 0.22 * key.place];
            for frame in out.iter_mut() {
                let mut sum = 0.0;
                for Tone { x, y, turn: [cosine, sine] } in &mut key.tones {
                    (*x, *y) = (*x * *cosine - *y * *sine, *x * *sine + *y * *cosine);
                    sum += *y;
                }
                sum *= key.level;
                frame[0] += sum * sides[0];
                frame[1] += sum * sides[1];
                if key.damped {
                    key.level *= damp;
                }
            }
        }
        if self.knock > QUIET {
            self.filter.set(mix(1200.0, 3000.0, mallet), 0.4, rate);
            let fade = fade(0.004, rate);
            for frame in out {
                add_mono(frame, self.filter.run(self.noise.next()).band * self.knock);
                self.knock *= fade;
            }
        }
    }
}
