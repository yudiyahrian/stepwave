//! What the engine promises, checked from the outside.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use stepwave_engine::song::{HOLD, PATTERNS, STEPS, Scale, Song, Track};
use stepwave_engine::{Command, Engine, Report, sine};

const RATE: f32 = 48_000.0;

/// Counts how often this thread asks for memory.
struct Counter;

thread_local!(static ASKED: Cell<usize> = const { Cell::new(0) });

// SAFETY: everything is passed on to the allocator of the system.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ASKED.with(|asked| asked.set(asked.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        unsafe { System.dealloc(memory, layout) }
    }
}

#[global_allocator]
static COUNTER: Counter = Counter;

/// The same numbers in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % sides
    }
}

fn random_song(dice: &mut Dice) -> Song {
    let mut song = Song {
        tempo: 60 + dice.roll(121) as u8,
        swing: dice.roll(101) as u8,
        pump: dice.roll(101) as u8,
        root: dice.roll(12) as u8,
        scale: Scale::ALL[dice.roll(6)],
        ..Song::default()
    };
    for sound in &mut song.sounds {
        // The ends of the knobs are where mistakes hide.
        let mut knob = || [0, 100, dice.roll(101) as u8, dice.roll(101) as u8][dice.roll(4)];
        (sound.level, sound.echo, sound.room) = (knob(), knob(), knob());
        sound.knobs = [knob(), knob(), knob()];
    }
    for pattern in &mut song.patterns {
        for (track, row) in Track::ALL.into_iter().zip(pattern) {
            let full = 1 + dice.roll(4);
            for step in 0..STEPS {
                let held = track.can_hold() && step > 0 && row[step - 1] != 0 && dice.roll(3) == 0;
                row[step] = match dice.roll(5) {
                    _ if held => HOLD,
                    n if n >= full => 0,
                    _ => 1 + dice.roll(usize::from(track.values())) as u8,
                };
            }
        }
    }
    song
}

fn play(song: Song, seconds: f32) -> Vec<[f32; 2]> {
    let mut engine = Engine::new(RATE);
    engine.command(Command::Song(song));
    engine.command(Command::Choose { pattern: 0, all: true });
    engine.command(Command::Play);
    render(&mut engine, (seconds * RATE) as usize, &[4096])
}

/// Asks for samples in pieces of these sizes, over and over.
fn render(engine: &mut Engine, frames: usize, sizes: &[usize]) -> Vec<[f32; 2]> {
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    let (mut start, mut n) = (0, 0);
    while start < frames {
        let end = (start + sizes[n % sizes.len()]).min(frames);
        engine.render(&mut left[start..end], &mut right[start..end]);
        (start, n) = (end, n + 1);
    }
    left.into_iter().zip(right).map(|(left, right)| [left, right]).collect()
}

/// Only one track, without effects.
fn solo(track: Track, row: &[(usize, u8)]) -> Song {
    let mut song = Song { tempo: 120, pump: 0, ..Song::default() };
    for sound in &mut song.sounds {
        (sound.echo, sound.room) = (0, 0);
    }
    for &(step, value) in row {
        song.patterns[0][track as usize][step] = value;
    }
    song
}

fn peak(samples: &[[f32; 2]]) -> f32 {
    samples.iter().flatten().fold(0.0, |peak, x| peak.max(x.abs()))
}

#[test]
fn nothing_is_ever_too_loud_or_broken() {
    let mut dice = Dice(1);
    for _ in 0..60 {
        let samples = play(random_song(&mut dice), 2.0);
        assert!(samples.iter().flatten().all(|x| x.is_finite() && x.abs() <= 0.98));
    }
}

#[test]
fn every_instrument_can_be_heard_and_becomes_silent() {
    for track in Track::ALL {
        let mut engine = Engine::new(RATE);
        engine.command(Command::Song(solo(track, &[])));
        engine.command(Command::Try { track, value: 2 });
        let samples = render(&mut engine, 48_000 * 12, &[512]);
        let loud = peak(&samples[..24_000]);
        assert!((0.12..0.98).contains(&loud), "{track:?}: {loud}");
        assert!(peak(&samples[48_000 * 11..]) < 0.001, "{track:?} never stops");
    }
}

#[test]
fn the_size_of_the_buffer_does_not_matter() {
    let song = random_song(&mut Dice(7));
    let run = |sizes: &[usize]| {
        let mut engine = Engine::new(RATE);
        engine.command(Command::Song(song));
        engine.command(Command::Play);
        render(&mut engine, 96_000, sizes)
    };
    let whole = run(&[96_000]);
    assert!(peak(&whole) > 0.1);
    for sizes in [&[128][..], &[1], &[441, 7, 333, 64]] {
        assert_eq!(run(sizes), whole, "in pieces of {sizes:?}");
    }
}

/// The first sample that is not silent.
fn start_of(samples: &[[f32; 2]]) -> usize {
    samples.iter().position(|frame| frame[0].abs() > 1e-5).expect("a sound")
}

#[test]
fn every_step_starts_exactly_in_time() {
    for (tempo, swing) in [(120, 0), (97, 0), (173, 60), (60, 100)] {
        for step in 0..STEPS {
            let song = Song { tempo, swing, ..solo(Track::Snare, &[(step, 2)]) };
            let late = if step % 2 == 1 { f64::from(swing) / 200.0 } else { 0.0 };
            let goal = (step as f64 + late) * f64::from(RATE) * 15.0 / f64::from(tempo);
            let start = start_of(&play(song, 5.0)) as f64;
            // A sample or two until the first wave has left zero.
            assert!((start - goal).abs() <= 2.0, "step {step} at {tempo}: {start} instead of {goal}");
        }
    }
}

#[test]
fn the_tempo_does_not_drift() {
    // After 200 bars, the first beat is still where it should be.
    let song = Song { tempo: 173, ..solo(Track::Snare, &[(0, 2)]) };
    let mut engine = Engine::new(RATE);
    engine.command(Command::Song(song));
    engine.command(Command::Play);
    let bar = 16.0 * f64::from(RATE) * 15.0 / 173.0;
    let goal = 200.0 * bar;
    let before = goal as usize - 2000;
    render(&mut engine, before, &[1024]);
    let start = before + start_of(&render(&mut engine, 4000, &[1024]));
    assert!((start as f64 - goal).abs() <= 2.0, "{start} instead of {goal}");
}

/// How much of this frequency is in the samples.
fn strength(samples: &[[f32; 2]], frequency: f64) -> f64 {
    let (mut x, mut y) = (0.0, 0.0);
    for (n, frame) in samples.iter().enumerate() {
        let window = 0.5 - 0.5 * (std::f64::consts::TAU * n as f64 / samples.len() as f64).cos();
        let turn = std::f64::consts::TAU * frequency * n as f64 / f64::from(RATE);
        let sample = window * f64::from(frame[0] + frame[1]);
        x += sample * turn.cos();
        y += sample * turn.sin();
    }
    x.hypot(y)
}

#[test]
fn notes_are_in_tune() {
    for scale in Scale::ALL {
        for note in [1, 3, 6, 10] {
            let mut song = Song { scale, ..solo(Track::Saron, &[(0, note)]) };
            // No second bar next to the first, and a long ring.
            song.sounds[Track::Saron as usize].knobs = [0, 0, 100];
            let samples = &play(song, 1.2)[4800..52_800];
            let goal = 261.626 * f64::from(scale.octaves(usize::from(note) - 1)).exp2();
            let best = (-60..=60)
                .map(|cents| f64::from(cents) / 2.0)
                .max_by(|a, b| {
                    let at = |cents: &f64| strength(samples, goal * (cents / 1200.0).exp2());
                    at(a).total_cmp(&at(b))
                })
                .unwrap();
            assert!(best.abs() <= 1.0, "{scale:?} note {note} is {best} cents off");
        }
    }
}

#[test]
fn high_notes_do_not_bring_wrong_tones() {
    // Between the overtones of a high saw there should be nothing.
    let mut song =
        solo(Track::Bass, &[(0, 10), (1, HOLD), (2, HOLD), (3, HOLD), (4, HOLD), (5, HOLD), (6, HOLD), (7, HOLD)]);
    song.root = 6;
    song.scale = Scale::MajorFive;
    song.sounds[Track::Bass as usize].knobs = [100, 0, 100];
    let samples = &play(song, 0.9)[9600..42_000];
    let base = 65.406 * 0.5 * (f64::from(Scale::MajorFive.octaves(9)) + 0.5).exp2();
    let tone = strength(samples, base * 2.0);
    let worst = (4..200).map(|n| strength(samples, base * (f64::from(n) + 0.5))).fold(0.0, f64::max);
    assert!(worst < tone / 800.0, "only {:.0} times quieter", tone / worst);
}

#[test]
fn a_held_note_is_longer() {
    let energy = |row: &[(usize, u8)]| -> f32 {
        play(solo(Track::Chords, row), 1.6)[24_000..].iter().map(|frame| frame[0] * frame[0]).sum()
    };
    let short = energy(&[(0, 3)]);
    let long = energy(&[(0, 3), (1, HOLD), (2, HOLD), (3, HOLD), (4, HOLD), (5, HOLD)]);
    assert!(long > 20.0 * short, "{long} and {short}");
}

#[test]
fn patterns_follow_each_other_without_the_empty_ones() {
    let mut song = Song { tempo: 180, ..Song::default() };
    song.patterns[0][0][0] = 2;
    song.patterns[2][0][0] = 2;
    let mut engine = Engine::new(RATE);
    engine.command(Command::Song(song));
    let order = |engine: &mut Engine| {
        let bar = (16.0 * RATE * 15.0 / 180.0) as usize;
        let mut report = Report::default();
        let mut order = Vec::new();
        for _ in 0..5 {
            render(engine, bar / 2, &[128]);
            engine.report(&mut report);
            order.push(report.pattern);
            render(engine, bar - bar / 2, &[128]);
        }
        order
    };
    engine.command(Command::Choose { pattern: 0, all: true });
    engine.command(Command::Play);
    assert_eq!(order(&mut engine), [0, 2, 0, 2, 0]);
    engine.command(Command::Choose { pattern: 1, all: false });
    engine.command(Command::Play);
    assert_eq!(order(&mut engine), [1, 1, 1, 1, 1]);
}

#[test]
fn the_audio_thread_never_asks_for_memory() {
    let mut dice = Dice(3);
    let mut engine = Engine::new(RATE);
    let songs: Vec<Song> = (0..20).map(|_| random_song(&mut dice)).collect();
    let (mut left, mut right, mut report) = ([0.0; 128], [0.0; 128], Report::default());
    let before = ASKED.with(Cell::get);
    for (n, song) in songs.iter().enumerate() {
        engine.command(Command::Song(*song));
        engine.command(Command::Choose { pattern: (n % PATTERNS) as u8, all: n % 2 == 0 });
        engine.command(if n % 7 == 6 { Command::Stop } else { Command::Play });
        engine.command(Command::Try { track: Track::ALL[n % 7], value: 1 });
        for _ in 0..200 {
            engine.render(&mut left, &mut right);
        }
        engine.report(&mut report);
    }
    assert_eq!(ASKED.with(Cell::get), before);
}

#[test]
fn songs_survive_the_way_to_bytes_and_back() {
    let mut dice = Dice(4);
    for _ in 0..500 {
        let song = random_song(&mut dice);
        let bytes = song.to_bytes();
        assert!(bytes.len() <= Song::MOST_BYTES);
        assert_eq!(Song::from_bytes(&bytes), Some(song));
        let command = Command::Song(song);
        assert_eq!(Command::from_bytes(&command.to_bytes()), Some(command));
        // Too short, too long, or with one wrong byte: refused, or a song that is fine.
        assert_eq!(Song::from_bytes(&bytes[..bytes.len() - 1]), None);
        assert_eq!(Song::from_bytes(&[&bytes[..], &[0]].concat()), None);
        let mut broken = bytes.clone();
        let at = dice.roll(broken.len());
        broken[at] = dice.roll(256) as u8;
        if let Some(song) = Song::from_bytes(&broken) {
            assert_eq!(Song::from_bytes(&song.to_bytes()), Some(song));
        }
    }
}

#[test]
fn a_report_survives_the_way_out_of_the_audio_thread() {
    let mut engine = Engine::new(RATE);
    engine.command(Command::Song(random_song(&mut Dice(5))));
    engine.command(Command::Play);
    render(&mut engine, 30_000, &[128]);
    let (mut report, mut numbers) = (Report::default(), [0.0; Report::SIZE]);
    engine.report(&mut report);
    report.write(&mut numbers);
    assert_eq!(Report::read(&numbers), Some(report.clone()));
    assert!(report.playing && report.step > 3.0 && report.master.iter().any(|x| x.abs() > 0.01));
    assert!((sine(0.25) - 1.0).abs() < 1e-6);
}
