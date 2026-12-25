//! What a song is made of, and how it becomes bytes.

pub const TRACKS: usize = 7;
pub const PATTERNS: usize = 4;
pub const STEPS: usize = 16;
/// How many notes a melodic track can choose from. They are steps of the scale, so none is wrong.
pub const NOTES: u8 = 10;
/// A step that lets the note before it go on.
pub const HOLD: u8 = 15;
/// How loud a drum can be hit: softly, normally, hard.
pub const LOUDEST: u8 = 3;
pub const SLOWEST: u8 = 60;
pub const FASTEST: u8 = 180;

/// 16 steps of one track. Zero is silence. On a drum, the number says how hard it is hit. On all
/// the others it is a note from 1 to [`NOTES`], and on some also [`HOLD`].
pub type Row = [u8; STEPS];
pub type Pattern = [Row; TRACKS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Kick,
    Snare,
    Clap,
    Hat,
    Bass,
    Chords,
    Saron,
}

impl Track {
    pub const ALL: [Self; TRACKS] =
        [Self::Kick, Self::Snare, Self::Clap, Self::Hat, Self::Bass, Self::Chords, Self::Saron];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Kick => "Kick",
            Self::Snare => "Snare",
            Self::Clap => "Clap",
            Self::Hat => "Hat",
            Self::Bass => "Bass",
            Self::Chords => "Chords",
            Self::Saron => "Saron",
        }
    }

    pub const fn is_drum(self) -> bool {
        matches!(self, Self::Kick | Self::Snare | Self::Clap | Self::Hat)
    }

    /// What the three knobs of this instrument do.
    pub const fn knobs(self) -> [&'static str; 3] {
        match self {
            Self::Kick => ["Tune", "Punch", "Length"],
            Self::Snare => ["Tune", "Snap", "Length"],
            Self::Clap => ["Tone", "Spread", "Length"],
            Self::Hat => ["Tone", "Grit", "Length"],
            Self::Bass => ["Bright", "Bite", "Length"],
            Self::Chords => ["Bright", "Width", "Length"],
            Self::Saron => ["Mallet", "Shimmer", "Length"],
        }
    }

    /// Whether a note lasts as long as it is held. A key of the saron rings after it was struck,
    /// and a drum does not even do that.
    pub const fn can_hold(self) -> bool {
        matches!(self, Self::Bass | Self::Chords)
    }

    /// How many values a step can have, apart from silence and [`HOLD`].
    pub const fn values(self) -> u8 {
        if self.is_drum() { LOUDEST } else { NOTES }
    }

    /// Whether a step of this track can have this value.
    pub const fn takes(self, value: u8) -> bool {
        value <= self.values() || (value == HOLD && self.can_hold())
    }
}

/// The notes to choose from, in cents above the root. An octave has 1200.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    Slendro,
    Pelog,
    MinorFive,
    MajorFive,
    Minor,
    Major,
}

impl Scale {
    pub const ALL: [Self; 6] = [Self::Slendro, Self::Pelog, Self::MinorFive, Self::MajorFive, Self::Minor, Self::Major];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Slendro => "Slendro",
            Self::Pelog => "Pelog",
            Self::MinorFive => "Minor 5",
            Self::MajorFive => "Major 5",
            Self::Minor => "Minor",
            Self::Major => "Major",
        }
    }

    /// Slendro and pelog are the two tunings of a gamelan. No two gamelans are tuned the same, so
    /// these are typical values and not a standard. Pelog has seven tones, and most pieces use five.
    pub const fn cents(self) -> &'static [f32] {
        match self {
            Self::Slendro => &[0.0, 231.0, 474.0, 717.0, 955.0],
            Self::Pelog => &[0.0, 120.0, 258.0, 675.0, 785.0],
            Self::MinorFive => &[0.0, 300.0, 500.0, 700.0, 1000.0],
            Self::MajorFive => &[0.0, 200.0, 400.0, 700.0, 900.0],
            Self::Minor => &[0.0, 200.0, 300.0, 500.0, 700.0, 800.0, 1000.0],
            Self::Major => &[0.0, 200.0, 400.0, 500.0, 700.0, 900.0, 1100.0],
        }
    }

    /// How far step `n` of the scale is above the root, in octaves.
    pub fn octaves(self, n: usize) -> f32 {
        let cents = self.cents();
        (n / cents.len()) as f32 + cents[n % cents.len()] / 1200.0
    }
}

/// The knobs of one track, from 0 to 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub level: u8,
    pub echo: u8,
    pub room: u8,
    /// See [`Track::knobs`].
    pub knobs: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Song {
    /// Beats per minute. A beat has four steps.
    pub tempo: u8,
    /// How late every second step comes, from 0 to 100.
    pub swing: u8,
    /// How much the kick pushes everything else aside, from 0 to 100.
    pub pump: u8,
    /// Semitones above C.
    pub root: u8,
    pub scale: Scale,
    pub sounds: [Sound; TRACKS],
    pub patterns: [Pattern; PATTERNS],
}

impl Default for Song {
    /// No notes, but sounds that go well together.
    fn default() -> Self {
        let sound = |level, echo, room, knobs| Sound { level, echo, room, knobs };
        Self {
            tempo: 108,
            swing: 0,
            pump: 40,
            root: 0,
            scale: Scale::MinorFive,
            sounds: [
                sound(84, 0, 4, [40, 50, 40]),
                sound(68, 4, 22, [50, 55, 40]),
                sound(60, 10, 30, [50, 45, 45]),
                sound(56, 8, 8, [55, 40, 25]),
                sound(74, 0, 4, [45, 45, 45]),
                sound(60, 16, 40, [58, 55, 55]),
                sound(68, 30, 34, [60, 55, 65]),
            ],
            patterns: [[[0; STEPS]; TRACKS]; PATTERNS],
        }
    }
}

const VERSION: u8 = 1;

impl Song {
    /// Longer than any song can be.
    pub const MOST_BYTES: usize = 6 + 6 * TRACKS + PATTERNS * (1 + TRACKS * STEPS / 2);

    pub fn is_silent(&self, pattern: usize) -> bool {
        self.patterns[pattern].iter().flatten().all(|&value| value == 0)
    }

    /// The pattern after this one when all of them are played. Empty ones are left out.
    pub fn after(&self, pattern: usize) -> usize {
        (1..=PATTERNS).map(|n| (pattern + n) % PATTERNS).find(|&next| !self.is_silent(next)).unwrap_or(pattern)
    }

    /// Writes the song into `bytes` and returns how many it took.
    pub fn write(&self, bytes: &mut [u8; Self::MOST_BYTES]) -> usize {
        let mut length = 0;
        let mut push = |byte| {
            bytes[length] = byte;
            length += 1;
        };
        for byte in [VERSION, self.tempo, self.swing, self.pump, self.root, self.scale as u8] {
            push(byte);
        }
        for sound in &self.sounds {
            for byte in [sound.level, sound.echo, sound.room].into_iter().chain(sound.knobs) {
                push(byte);
            }
        }
        for pattern in &self.patterns {
            // First which tracks have notes at all. Two bits are enough for a drum, four for a note.
            let used = |row: &Row| row.iter().any(|&value| value != 0);
            push(pattern.iter().enumerate().map(|(n, row)| u8::from(used(row)) << n).sum());
            for (track, row) in Track::ALL.into_iter().zip(pattern).filter(|(_, row)| used(row)) {
                let bits = if track.is_drum() { 2 } else { 4 };
                for values in row.chunks(8 / bits) {
                    push(values.iter().rev().fold(0, |byte, value| byte << bits | value));
                }
            }
        }
        length
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = [0; Self::MOST_BYTES];
        let length = self.write(&mut bytes);
        bytes[..length].to_vec()
    }

    /// Reads what [`Song::write`] wrote. The bytes can come from a link that somebody changed, so
    /// everything is checked, and one wrong value is enough to refuse all of it.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut bytes = bytes.iter().copied();
        let mut next = |most: u8| bytes.next().filter(|&byte| byte <= most);
        if next(u8::MAX)? != VERSION {
            return None;
        }
        let tempo = next(FASTEST).filter(|&tempo| tempo >= SLOWEST)?;
        let (swing, pump, root) = (next(100)?, next(100)?, next(11)?);
        let scale = *Scale::ALL.get(usize::from(next(u8::MAX)?))?;
        let mut song = Self { tempo, swing, pump, root, scale, ..Self::default() };
        for sound in &mut song.sounds {
            let (level, echo, room) = (next(100)?, next(100)?, next(100)?);
            *sound = Sound { level, echo, room, knobs: [next(100)?, next(100)?, next(100)?] };
        }
        for pattern in &mut song.patterns {
            let used = next(0x7F)?;
            for (track, row) in Track::ALL.into_iter().zip(pattern).filter(|(track, _)| used >> *track as u8 & 1 == 1) {
                let bits = if track.is_drum() { 2 } else { 4 };
                for values in row.chunks_mut(8 / bits) {
                    let byte = next(u8::MAX)?;
                    for (n, value) in values.iter_mut().enumerate() {
                        *value = byte >> (n * bits) & ((1 << bits) - 1);
                    }
                }
                let mut before = 0;
                for &value in row.iter() {
                    // Only a note can be held.
                    if !track.takes(value) || (value == HOLD && track.can_hold() && before == 0) {
                        return None;
                    }
                    before = value;
                }
            }
        }
        if bytes.next().is_some() { None } else { Some(song) }
    }
}
