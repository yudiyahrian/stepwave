//! Turns a song into a WAV file.

use stepwave_engine::song::{PATTERNS, STEPS, Song};
use stepwave_engine::{Command, Engine};

pub const RATE: u32 = 48_000;

/// Plays the song from start to end, much faster than it sounds, and writes it as a file. All
/// patterns that are not empty are played `times` times, and then the last echo may fade out.
pub fn export(song: &Song, times: usize) -> Vec<u8> {
    let patterns = (0..PATTERNS).filter(|&n| !song.is_silent(n));
    let first = patterns.clone().next().unwrap_or(0);
    let steps = patterns.count().max(1) * STEPS * times;
    let frames = (steps as f64 * 15.0 / f64::from(song.tempo) * f64::from(RATE)) as usize;

    let mut engine = Engine::new(RATE as f32);
    engine.command(Command::Song(*song));
    engine.command(Command::Choose { pattern: first as u8, all: true });
    engine.command(Command::Play);
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    engine.render(&mut left, &mut right);
    engine.command(Command::Stop);
    let mut end = ([0.0; 1024], [0.0; 1024]);
    for _ in 0..(6 * RATE as usize / 1024) {
        engine.render(&mut end.0, &mut end.1);
        left.extend(end.0);
        right.extend(end.1);
        if end.0.iter().chain(&end.1).all(|x| x.abs() < 0.0002) {
            break;
        }
    }
    file(&left, &right)
}

/// Two channels with 16 bits.
fn file(left: &[f32], right: &[f32]) -> Vec<u8> {
    let size = left.len() as u32 * 4;
    let mut file = Vec::with_capacity(size as usize + 44);
    file.extend(b"RIFF");
    file.extend((size + 36).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    // Plain numbers, two channels.
    file.extend(1_u16.to_le_bytes());
    file.extend(2_u16.to_le_bytes());
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 4).to_le_bytes());
    file.extend(4_u16.to_le_bytes());
    file.extend(16_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    for x in left.iter().zip(right).flat_map(|(left, right)| [left, right]) {
        file.extend(((x * 32_767.0).round() as i16).to_le_bytes());
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::songs::Example;

    #[test]
    fn the_file_has_the_right_length_and_ends_in_silence() {
        let song = Example::Minibus.song();
        let file = export(&song, 1);
        let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!((&file[..4], &file[8..12], &file[36..40]), (&b"RIFF"[..], &b"WAVE"[..], &b"data"[..]));
        assert_eq!((number(4), number(40)), (file.len() - 8, file.len() - 44));
        let seconds = number(40) as f64 / 4.0 / f64::from(RATE);
        let music = 64.0 * 15.0 / f64::from(song.tempo);
        assert!(seconds > music && seconds < music + 6.0);
        assert!(file[file.len() - 40..].chunks(2).all(|x| i16::from_le_bytes([x[0], x[1]]).abs() < 12));
    }
}
