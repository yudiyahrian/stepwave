//! Puts it all together: the clock, the instruments, the mixer and the effects.

use crate::Frame;
use crate::effects::{Echo, Room};
use crate::filter::Smooth;
use crate::instruments::{Bass, Chords, Clap, Hat, Kick, Saron, Snare};
use crate::math::{exp2, fade, limit};
use crate::song::{HOLD, LOUDEST, PATTERNS, STEPS, Song, TRACKS, Track};

/// The engine always works on this many samples, no matter how many it is asked for. So the
/// result does not depend on the size of the buffer, which is different on every system.
const CHUNK: usize = 32;
/// Only every so many samples go into the pictures of the waveforms, they are small anyway.
const TRACK_SKIP: usize = 8;
const MASTER_SKIP: usize = 2;
/// Both are the last 43 milliseconds.
pub const TRACK_SCOPE: usize = 256;
pub const MASTER_SCOPE: usize = 1024;
/// A new report makes sense after this many samples.
pub const SCOPE_EVERY: usize = 1024;

/// What the window can ask for.
#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(clippy::large_enum_variant, reason = "a box would have to be freed on the audio thread")]
pub enum Command {
    Song(Song),
    /// Starts at the first step of the chosen pattern.
    Play,
    Stop,
    /// Plays only this pattern, or goes on through all of them.
    Choose {
        pattern: u8,
        all: bool,
    },
    /// Lets one instrument sound, to hear what it is like.
    Try {
        track: Track,
        value: u8,
    },
}

impl Command {
    pub const MOST_BYTES: usize = 1 + Song::MOST_BYTES;

    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Self::Song(song) => [vec![0], song.to_bytes()].concat(),
            Self::Play => vec![1],
            Self::Stop => vec![2],
            Self::Choose { pattern, all } => vec![3, *pattern, u8::from(*all)],
            Self::Try { track, value } => vec![4, *track as u8, *value],
        }
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        Some(match *bytes {
            [0, ref song @ ..] => Self::Song(Song::from_bytes(song)?),
            [1] => Self::Play,
            [2] => Self::Stop,
            [3, pattern, all @ 0..=1] if usize::from(pattern) < PATTERNS => Self::Choose { pattern, all: all == 1 },
            [4, track, value] => {
                let track = *Track::ALL.get(usize::from(track))?;
                track.takes(value).then_some(Self::Try { track, value })?
            }
            _ => return None,
        })
    }
}

/// What the window wants to know.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub playing: bool,
    pub pattern: usize,
    /// Where the song is, in steps since the start of the pattern.
    pub step: f32,
    /// The last samples of every track, and of everything together.
    pub tracks: [[f32; TRACK_SCOPE]; TRACKS],
    pub master: [f32; MASTER_SCOPE],
}

impl Default for Report {
    fn default() -> Self {
        Self {
            playing: false,
            pattern: 0,
            step: 0.0,
            tracks: [[0.0; TRACK_SCOPE]; TRACKS],
            master: [0.0; MASTER_SCOPE],
        }
    }
}

impl Report {
    pub const SIZE: usize = 3 + TRACKS * TRACK_SCOPE + MASTER_SCOPE;

    /// As plain numbers, because that is what can leave the audio thread of a browser.
    pub fn write(&self, out: &mut [f32; Self::SIZE]) {
        out[..3].copy_from_slice(&[f32::from(u8::from(self.playing)), self.pattern as f32, self.step]);
        for (to, from) in out[3..].chunks_mut(TRACK_SCOPE).zip(&self.tracks) {
            to.copy_from_slice(from);
        }
        out[Self::SIZE - MASTER_SCOPE..].copy_from_slice(&self.master);
    }

    pub fn read(numbers: &[f32]) -> Option<Self> {
        if numbers.len() != Self::SIZE {
            return None;
        }
        let mut report = Self {
            playing: numbers[0] == 1.0,
            pattern: numbers[1] as usize % PATTERNS,
            step: numbers[2],
            ..Self::default()
        };
        for (to, from) in report.tracks.iter_mut().zip(numbers[3..].chunks(TRACK_SCOPE)) {
            to.copy_from_slice(from);
        }
        report.master.copy_from_slice(&numbers[Self::SIZE - MASTER_SCOPE..]);
        Some(report)
    }
}

/// Where the song is.
#[derive(Debug, Default)]
struct Clock {
    playing: bool,
    pattern: usize,
    chosen: usize,
    all: bool,
    /// The step that comes next.
    step: usize,
    /// Steps since the start of the pattern.
    now: f64,
}

/// Level, echo and room of one track. They move slowly, so that turning a knob does not crackle.
#[derive(Clone, Copy, Debug, Default)]
struct Strip {
    level: Smooth,
    echo: Smooth,
    room: Smooth,
}

/// The last samples, in a circle.
#[derive(Debug)]
struct Ring<const N: usize> {
    samples: [f32; N],
    at: usize,
}

impl<const N: usize> Ring<N> {
    const fn new() -> Self {
        Self { samples: [0.0; N], at: 0 }
    }

    fn push(&mut self, x: f32) {
        self.samples[self.at] = x;
        self.at = (self.at + 1) % N;
    }

    fn copy(&self, to: &mut [f32; N]) {
        let (new, old) = self.samples.split_at(self.at);
        to[..old.len()].copy_from_slice(old);
        to[old.len()..].copy_from_slice(new);
    }
}

#[derive(Debug)]
pub struct Engine {
    rate: f32,
    song: Song,
    clock: Clock,
    kick: Kick,
    snare: Snare,
    clap: Clap,
    hat: Hat,
    bass: Bass,
    chords: Chords,
    saron: Saron,
    /// Samples until a note that was only tried is let go.
    trying: usize,
    strips: [Strip; TRACKS],
    /// 1 when the kick hits, then sinks.
    push: f32,
    echo: Echo,
    room: Room,
    floor: [Smooth; 2],
    /// What each instrument plays in this chunk.
    parts: [[Frame; CHUNK]; TRACKS],
    ready: [Frame; CHUNK],
    taken: usize,
    track_rings: [Ring<TRACK_SCOPE>; TRACKS],
    master_ring: Ring<MASTER_SCOPE>,
}

/// So that a knob in the same place is about equally loud on every track.
const BALANCE: [f32; TRACKS] = [0.84, 0.92, 1.15, 1.1, 0.74, 1.1, 0.46];

impl Engine {
    /// `rate` is the number of samples per second.
    pub fn new(rate: f32) -> Self {
        let mut engine = Self {
            rate,
            song: Song::default(),
            clock: Clock::default(),
            kick: Kick::default(),
            snare: Snare::default(),
            clap: Clap::default(),
            hat: Hat::default(),
            bass: Bass::default(),
            chords: Chords::default(),
            saron: Saron::default(),
            trying: 0,
            strips: Default::default(),
            push: 0.0,
            echo: Echo::new(rate),
            room: Room::new(rate),
            floor: Default::default(),
            parts: [[[0.0; 2]; CHUNK]; TRACKS],
            ready: [[0.0; 2]; CHUNK],
            taken: CHUNK,
            track_rings: [const { Ring::new() }; TRACKS],
            master_ring: Ring::new(),
        };
        engine.settle();
        engine
    }

    /// Puts the mixer where the song wants it, without moving there slowly.
    fn settle(&mut self) {
        for (strip, goal) in self.strips.iter_mut().zip(goals(&self.song)) {
            (strip.level.0, strip.echo.0, strip.room.0) = (goal[0], goal[1], goal[2]);
        }
    }

    pub fn command(&mut self, command: Command) {
        match command {
            Command::Song(song) => {
                self.song = song;
                if !self.clock.playing {
                    self.settle();
                }
            }
            Command::Play => {
                let Clock { chosen, all, .. } = self.clock;
                self.clock = Clock { playing: true, pattern: chosen, chosen, all, step: 0, now: 0.0 };
                self.trying = 0;
            }
            Command::Stop => {
                self.clock.playing = false;
                self.bass.release();
                self.chords.release();
            }
            Command::Choose { pattern, all } => {
                (self.clock.chosen, self.clock.all) = (usize::from(pattern) % PATTERNS, all);
                if !self.clock.playing {
                    self.clock.pattern = self.clock.chosen;
                }
            }
            Command::Try { track, value } => {
                self.play(track, value);
                self.trying = (0.22 * self.rate) as usize;
            }
        }
    }

    /// Fills both channels with the next samples.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (left, right) in left.iter_mut().zip(right) {
            if self.taken == CHUNK {
                self.chunk();
                self.taken = 0;
            }
            [*left, *right] = self.ready[self.taken];
            self.taken += 1;
        }
    }

    pub fn report(&self, report: &mut Report) {
        (report.playing, report.pattern, report.step) = (self.clock.playing, self.clock.pattern, self.clock.now as f32);
        for (to, ring) in report.tracks.iter_mut().zip(&self.track_rings) {
            ring.copy(to);
        }
        self.master_ring.copy(&mut report.master);
    }

    fn steps_per_sample(&self) -> f64 {
        f64::from(self.song.tempo) * 4.0 / 60.0 / f64::from(self.rate)
    }

    /// When a step is played. Swing moves every second one towards the next.
    fn moment(&self, step: usize) -> f64 {
        step as f64 + if step % 2 == 1 { f64::from(self.song.swing) / 200.0 } else { 0.0 }
    }

    fn chunk(&mut self) {
        self.parts = [[[0.0; 2]; CHUNK]; TRACKS];
        let mut start = 0;
        while start < CHUNK {
            let mut length = CHUNK - start;
            if self.clock.playing {
                let speed = self.steps_per_sample();
                let wait = (self.moment(self.clock.step) - self.clock.now) / speed;
                if wait <= 0.0 {
                    self.next_step();
                    continue;
                }
                // Stop exactly where the next step starts.
                length = length.min(wait.ceil() as usize);
                self.clock.now += length as f64 * speed;
            } else if self.trying > 0 {
                length = length.min(self.trying);
                self.trying -= length;
            }
            self.sound(start, start + length);
            if self.trying == 0 && !self.clock.playing {
                self.bass.release();
                self.chords.release();
            }
            start += length;
        }
        self.mix();
    }

    fn next_step(&mut self) {
        if self.clock.step == STEPS {
            let Clock { pattern, chosen, all, .. } = self.clock;
            self.clock.pattern = if all { self.song.after(pattern) } else { chosen };
            self.clock.now -= STEPS as f64;
            self.clock.step = 0;
            return;
        }
        let step = self.clock.step;
        let pattern = self.song.patterns[self.clock.pattern];
        for (track, row) in Track::ALL.into_iter().zip(pattern) {
            self.play(track, row[step]);
        }
        self.clock.step += 1;
    }

    fn play(&mut self, track: Track, value: u8) {
        let loud = [0.0, 0.42, 0.74, 1.0][usize::from(value.min(LOUDEST))];
        let knobs = self.song.sounds[track as usize].knobs.map(part);
        match (track, value) {
            (Track::Bass, 0) => self.bass.release(),
            (Track::Chords, 0) => self.chords.release(),
            // Whoever holds a note does nothing.
            (_, 0) | (Track::Bass | Track::Chords, HOLD) => {}
            (Track::Kick, _) => {
                self.kick.hit(loud);
                self.push = loud;
            }
            (Track::Snare, _) => self.snare.hit(loud),
            (Track::Clap, _) => self.clap.hit(loud),
            (Track::Hat, _) => self.hat.hit(loud, value == LOUDEST),
            (Track::Bass, note) => self.bass.press(self.pitch(65.406, note, 0), self.rate),
            (Track::Chords, note) => {
                self.chords.press([0, 2, 4].map(|above| self.pitch(130.813, note, above)), self.rate);
            }
            (Track::Saron, note) => {
                let place = (f32::from(note) - 5.5) / 4.5;
                let pitch = self.pitch(261.626, note, 0);
                self.saron.strike(pitch, place, knobs, self.rate);
            }
        }
    }

    /// The frequency of a note, `above` steps of the scale higher. `base` is a C.
    fn pitch(&self, base: f32, note: u8, above: usize) -> f32 {
        // From G below to F sharp above, so that no root is too high or too low.
        let root = f32::from(self.song.root);
        let root = if root > 6.0 { root - 12.0 } else { root };
        base * exp2(self.song.scale.octaves(usize::from(note) - 1 + above) + root / 12.0)
    }

    fn sound(&mut self, start: usize, end: usize) {
        let knobs = self.song.sounds.map(|sound| sound.knobs.map(part));
        let [kick, snare, clap, hat, bass, chords, saron] = &mut self.parts;
        let at = start..end;
        self.kick.add(&mut kick[at.clone()], knobs[0], self.rate);
        self.snare.add(&mut snare[at.clone()], knobs[1], self.rate);
        self.clap.add(&mut clap[at.clone()], knobs[2], self.rate);
        self.hat.add(&mut hat[at.clone()], knobs[3], self.rate);
        self.bass.add(&mut bass[at.clone()], knobs[4], self.rate);
        self.chords.add(&mut chords[at.clone()], knobs[5], self.rate);
        self.saron.add(&mut saron[at], knobs[6], self.rate);
    }

    fn mix(&mut self) {
        let goals = goals(&self.song);
        let slow = 1.0 - fade(0.012, self.rate);
        let sink = fade(0.11, self.rate);
        let pump = 0.85 * part(self.song.pump);
        // Three steps, so that the echo falls between the beats.
        let echo_time = (3.0 / self.steps_per_sample()) as f32;
        let floor = 1.0 - fade(0.016, self.rate);
        for n in 0..CHUNK {
            let (mut dry, mut to_echo, mut to_room) = ([0.0; 2], 0.0, [0.0; 2]);
            let aside = 1.0 - pump * self.push;
            self.push = if self.push < 1e-4 { 0.0 } else { self.push * sink };
            for (track, (strip, goal)) in self.strips.iter_mut().zip(goals).enumerate() {
                let level = strip.level.to(goal[0], slow);
                let (echo, room) = (strip.echo.to(goal[1], slow), strip.room.to(goal[2], slow));
                let level = if track < 4 { level } else { level * aside };
                let [left, right] = self.parts[track][n].map(|x| x * level);
                dry = [dry[0] + left, dry[1] + right];
                to_echo += (left + right) * 0.5 * echo;
                to_room = [to_room[0] + left * room, to_room[1] + right * room];
                if n % TRACK_SKIP == 0 {
                    self.track_rings[track].push((left + right) * 0.5);
                }
            }
            let echo = self.echo.run(to_echo, echo_time);
            let room = self.room.run([to_room[0] + 0.25 * echo[0], to_room[1] + 0.25 * echo[1]]);
            for side in 0..2 {
                let x = dry[side] + (echo[side] + room[side]) * (0.5 + 0.5 * aside);
                // Whatever does not swing around zero only wastes room for the rest.
                let x = x - self.floor[side].to(x, floor);
                self.ready[n][side] = limit(x);
            }
            if n % MASTER_SKIP == 0 {
                self.master_ring.push((self.ready[n][0] + self.ready[n][1]) * 0.5);
            }
        }
    }
}

/// A knob as a number from 0 to 1.
fn part(knob: u8) -> f32 {
    f32::from(knob.min(100)) / 100.0
}

/// Where level, echo and room of every track should be.
fn goals(song: &Song) -> [[f32; 3]; TRACKS] {
    std::array::from_fn(|n| {
        let sound = song.sounds[n];
        // Squared, because twice the number should sound about twice as loud.
        let curve = |knob: u8| part(knob) * part(knob);
        [curve(sound.level) * BALANCE[n], curve(sound.echo) * 1.6, curve(sound.room) * 1.6]
    })
}
