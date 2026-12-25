//! Songs to start from.

use stepwave_engine::song::{HOLD, Row, STEPS, Scale, Song, Sound, TRACKS, Track};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Example {
    NightMarket,
    Minibus,
    AfternoonRain,
    Fireworks,
    Empty,
}

/// How a pattern is written here: one line for each track, one letter for each step.
/// On a drum, `o` is a soft hit, `x` a normal one and `X` a hard one. On the others, `1` to `9`
/// and `a` are notes, and `-` holds the note before it. A dot is silence.
type Lines = [&'static str; TRACKS];

const NIGHT_MARKET: [Lines; 4] = [
    [
        "x.....x.x.......", // kick
        "................", // snare
        "............o...", // clap
        "..o...o...o...o.", // hat
        "1-----1.3-----3.", // bass
        "1-------3-------", // chords
        "4.5.6.5.8.6.5.4.", // saron
    ],
    [
        "x...x...x...x..o",
        "....x.......x...",
        "................",
        "o.x.o.x.o.x.o.X.",
        "1-.1..1.3-.3..5.",
        "1-----..3-----..",
        "4656465686565645",
    ],
    [
        "x...x...x...x.x.",
        "....x.......x...",
        "............x..o",
        "o.x.o.x.o.x.o.X.",
        "4-.4..4.5-.5..3.",
        "4-----..5-----..",
        "8.86.65.9.98.86.",
    ],
    [
        "x...............",
        "..............ox",
        "............x...",
        "..o...o...o...o.",
        "1-------3---2---",
        "1-------3---2---",
        "6...8...a...9.8.",
    ],
];

const MINIBUS: [Lines; 4] = [
    [
        "x...x...x...x...",
        "................",
        "....x.......x...",
        "o.X.o.X.o.X.o.Xo",
        "..1.1..1..3.1.2.",
        "................",
        "................",
    ],
    [
        "x...x...x...x..o",
        "................",
        "....x.......x...",
        "o.X.o.X.o.X.o.Xo",
        "..1.1..1..3.1.2.",
        "1..1..1...3..2..",
        "................",
    ],
    [
        "x...x...x...x...",
        "...............o",
        "....x.......x...",
        "o.Xoo.X.o.Xoo.Xo",
        "..1.1..1..3.1.2.",
        "1..1..1...3..2..",
        "6..8..6.5..6....",
    ],
    [
        "x...x...x...x.xx",
        "............o.xx",
        "....x.......x...",
        "o.Xoo.X.o.Xoo.Xo",
        "..4.4..4..5.5.3.",
        "4..4..4...5..5..",
        "9..8..6.8..a.9.8",
    ],
];

const AFTERNOON_RAIN: [Lines; 4] = [
    [
        "................",
        "................",
        "................",
        "..o...o...o..o..",
        "................",
        "4-------3-------",
        "6..5...3....5...",
    ],
    [
        "x......ox.x.....",
        "....x.......x...",
        "................",
        "o.o.x.oo..o.x.o.",
        "4------.3-----1.",
        "4-------3-------",
        "6..5...3....5..8",
    ],
    [
        "x......ox.x.....",
        "....x..o....x...",
        "................",
        "o.o.x.oo..o.x.o.",
        "1------.2---3-5.",
        "1-------2-------",
        "8...6..5.3..1...",
    ],
    [
        "x......o..x.....",
        "....x.......x.oo",
        "................",
        "o.o.x.oo..o.x.X.",
        "4------.3---1---",
        "4-------3---1---",
        "6..5...3..5.6.8a",
    ],
];

const FIREWORKS: [Lines; 4] = [
    [
        "x..x..x.x..x..x.",
        "....x.......x...",
        "................",
        "x.x.x.x.x.x.x.xo",
        "1.11.11.4.44.44.",
        "1---....4---....",
        "3.4.6.4.8.6.4.3.",
    ],
    [
        "x..x..x.x..x..x.",
        "....x.......x..o",
        "............x...",
        "x.x.x.x.x.x.x.X.",
        "5.55.55.4.44.44.",
        "5---....4---....",
        "9.8.6.8.9.a.9.8.",
    ],
    [
        "x..x..x.x..x..x.",
        "....x.......x...",
        "....x.......x...",
        "xoxoxoxoxoxoxoxo",
        "1.11.11.4.44.44.",
        "1---1---4---4---",
        "3643684836436864",
    ],
    [
        "x...x...x.x.xxxx",
        "....x...o.o.oxxX",
        "x...............",
        "X.......x.x.x.x.",
        "5.55.55.1.......",
        "5-------1-------",
        "98689a9a6.......",
    ],
];

impl Example {
    pub const ALL: [Self; 5] = [Self::NightMarket, Self::Minibus, Self::AfternoonRain, Self::Fireworks, Self::Empty];

    pub const fn name(self) -> &'static str {
        match self {
            Self::NightMarket => "Night market",
            Self::Minibus => "Minibus",
            Self::AfternoonRain => "Afternoon rain",
            Self::Fireworks => "Fireworks",
            Self::Empty => "Empty",
        }
    }

    pub fn song(self) -> Song {
        let sound = |level, echo, room, knobs| Sound { level, echo, room, knobs };
        let start = Song::default();
        let (song, lines) = match self {
            Self::NightMarket => (
                Song {
                    tempo: 104,
                    swing: 14,
                    pump: 35,
                    root: 2,
                    scale: Scale::Slendro,
                    sounds: [
                        sound(84, 0, 6, [38, 45, 45]),
                        sound(62, 6, 30, [42, 60, 45]),
                        sound(56, 22, 40, [45, 60, 50]),
                        sound(52, 10, 12, [58, 35, 22]),
                        sound(72, 0, 4, [38, 38, 50]),
                        sound(56, 14, 48, [52, 60, 62]),
                        sound(74, 34, 34, [55, 45, 55]),
                    ],
                    ..start
                },
                NIGHT_MARKET,
            ),
            Self::Minibus => (
                Song {
                    tempo: 124,
                    swing: 18,
                    pump: 75,
                    root: 9,
                    scale: Scale::MinorFive,
                    sounds: [
                        sound(88, 0, 2, [35, 62, 42]),
                        sound(60, 0, 20, [55, 70, 30]),
                        sound(66, 8, 34, [55, 50, 45]),
                        sound(54, 0, 10, [62, 45, 24]),
                        sound(76, 0, 2, [42, 62, 35]),
                        sound(62, 26, 34, [62, 70, 30]),
                        sound(58, 44, 36, [35, 30, 48]),
                    ],
                    ..start
                },
                MINIBUS,
            ),
            Self::AfternoonRain => (
                Song {
                    tempo: 78,
                    swing: 48,
                    pump: 45,
                    root: 5,
                    scale: Scale::Pelog,
                    sounds: [
                        sound(86, 0, 10, [30, 30, 38]),
                        sound(64, 10, 40, [30, 40, 38]),
                        sound(50, 10, 40, [50, 50, 50]),
                        sound(54, 12, 24, [35, 60, 20]),
                        sound(76, 0, 6, [24, 20, 70]),
                        sound(60, 18, 56, [40, 75, 78]),
                        sound(72, 52, 56, [25, 60, 72]),
                    ],
                    ..start
                },
                AFTERNOON_RAIN,
            ),
            Self::Fireworks => (
                Song {
                    tempo: 150,
                    swing: 0,
                    pump: 40,
                    root: 7,
                    scale: Scale::MajorFive,
                    sounds: [
                        sound(78, 0, 4, [45, 58, 28]),
                        sound(68, 6, 26, [58, 60, 34]),
                        sound(60, 12, 36, [60, 40, 40]),
                        sound(48, 0, 8, [60, 40, 16]),
                        sound(68, 0, 2, [50, 50, 28]),
                        sound(56, 18, 40, [64, 60, 50]),
                        sound(64, 30, 30, [72, 35, 42]),
                    ],
                    ..start
                },
                FIREWORKS,
            ),
            Self::Empty => return start,
        };
        Song { patterns: lines.map(|lines| read(&lines)), ..song }
    }
}

fn read(lines: &Lines) -> [Row; TRACKS] {
    let mut rows = [[0; STEPS]; TRACKS];
    for ((track, row), line) in Track::ALL.into_iter().zip(&mut rows).zip(lines) {
        for (step, letter) in row.iter_mut().zip(line.bytes()) {
            *step = match letter {
                b'o' => 1,
                b'x' => 2,
                b'X' => 3,
                b'1'..=b'9' if !track.is_drum() => letter - b'0',
                b'a' if !track.is_drum() => 10,
                b'-' if track.can_hold() => HOLD,
                _ => 0,
            };
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_song_is_written_without_a_mistake() {
        for lines in [NIGHT_MARKET, MINIBUS, AFTERNOON_RAIN, FIREWORKS].iter().flatten() {
            for (track, line) in Track::ALL.into_iter().zip(lines) {
                let letters = match track {
                    Track::Bass | Track::Chords => ".123456789a-",
                    Track::Saron => ".123456789a",
                    _ => ".oxX",
                };
                assert!(line.len() == STEPS && line.chars().all(|c| letters.contains(c)), "{track:?}: {line}");
            }
        }
        for example in Example::ALL {
            assert_eq!(Song::from_bytes(&example.song().to_bytes()), Some(example.song()), "{example:?}");
        }
    }
}
