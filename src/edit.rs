//! What happens to a row of notes when somebody draws on it.

use stepwave_engine::song::{HOLD, Row, STEPS, Track};

/// The step where the note begins that sounds at `step`.
pub fn start_of(row: &Row, step: usize) -> Option<usize> {
    let start = (0..=step).rev().find(|&n| row[n] != HOLD)?;
    (row[start] != 0).then_some(start)
}

/// The last step of the note that begins at `start`.
pub fn end_of(row: &Row, start: usize) -> usize {
    start + row[start + 1..].iter().take_while(|&&value| value == HOLD).count()
}

/// Only a note can be held.
fn mend(row: &mut Row) {
    let mut before = 0;
    for value in row {
        if *value == HOLD && before == 0 {
            *value = 0;
        }
        before = *value;
    }
}

/// What a new note should be if nobody says so: the same as its neighbor.
fn usual(track: Track, row: &Row, step: usize) -> u8 {
    if track.is_drum() {
        return 2;
    }
    let is_note = |&&value: &&u8| value != 0 && value != HOLD;
    let before = row[..step].iter().rev().find(is_note);
    *before.or_else(|| row[step..].iter().find(is_note)).unwrap_or(&1)
}

/// One movement of the pointer over a row, from the moment it is pressed until it is let go.
///
/// Pressing on a note takes it away, also from all the steps the pointer moves over. Pressing on
/// anything else puts a note there. Moving on makes the note longer, or, on an instrument that is
/// struck, draws one note after the other.
#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    track: Track,
    before: Row,
    row: Row,
    start: usize,
    /// Zero takes notes away.
    value: u8,
    last: (usize, u8),
}

impl Stroke {
    /// `value` is what the pointer is on, if that place stands for a value.
    pub fn begin(track: Track, row: &Row, step: usize, value: Option<u8>) -> Self {
        let here = start_of(row, step).map(|start| row[start]);
        let value = match (here, value) {
            (Some(here), Some(value)) if here != value => value,
            (Some(_), _) => 0,
            (None, value) => value.unwrap_or_else(|| usual(track, row, step)),
        };
        let mut stroke = Self { track, before: *row, row: *row, start: step, value, last: (step, value) };
        stroke.go(step, Some(value));
        stroke
    }

    pub fn row(&self) -> &Row {
        &self.row
    }

    /// The last note that was put down, or `None` while notes are taken away.
    pub fn note(&self) -> Option<u8> {
        (self.value != 0).then_some(self.last.1)
    }

    pub fn track(&self) -> Track {
        self.track
    }

    /// The pointer has moved here.
    pub fn go(&mut self, step: usize, value: Option<u8>) {
        if self.value == 0 {
            self.row = self.before;
            self.row[self.start.min(step)..=self.start.max(step)].fill(0);
            mend(&mut self.row);
        } else if self.track.can_hold() {
            if step == self.start {
                self.last.1 = value.unwrap_or(self.value);
            }
            self.row = self.before;
            self.row[self.start] = self.last.1;
            if step > self.start {
                self.row[self.start + 1..=step].fill(HOLD);
            }
            mend(&mut self.row);
        } else {
            let (from, goal) = (self.last, (step, value.unwrap_or(self.value)));
            // A fast pointer jumps over steps. Fill them on a straight line.
            let count = from.0.abs_diff(goal.0);
            self.row[goal.0] = goal.1;
            for n in 1..count {
                let part = n as f32 / count as f32;
                let at = |a: f32, b: f32| (a + (b - a) * part).round();
                let place = at(from.0 as f32, goal.0 as f32) as usize;
                self.row[place] = at(f32::from(from.1), f32::from(goal.1)) as u8;
            }
            self.last = goal;
        }
    }
}

const _: () = assert!(STEPS == 16);

#[cfg(test)]
mod tests {
    use super::*;

    const EMPTY: Row = [0; STEPS];

    fn row(values: &[u8]) -> Row {
        let mut row = EMPTY;
        row[..values.len()].copy_from_slice(values);
        row
    }

    #[test]
    fn a_click_puts_a_hit_down_and_takes_it_away() {
        let stroke = Stroke::begin(Track::Kick, &EMPTY, 4, None);
        assert_eq!((stroke.row()[4], stroke.note()), (2, Some(2)));
        let stroke = Stroke::begin(Track::Kick, stroke.row(), 4, None);
        assert_eq!((stroke.row(), stroke.note()), (&EMPTY, None));
    }

    #[test]
    fn moving_on_makes_a_note_longer_and_shorter() {
        let mut stroke = Stroke::begin(Track::Bass, &row(&[0, 0, 0, 0, 5]), 1, Some(3));
        stroke.go(5, Some(8));
        assert_eq!(stroke.row(), &row(&[0, 3, HOLD, HOLD, HOLD, HOLD]));
        // On the way back, the note that was covered is there again.
        stroke.go(2, Some(8));
        assert_eq!(stroke.row(), &row(&[0, 3, HOLD, 0, 5]));
        // Up and down on the first step changes the note.
        stroke.go(1, Some(4));
        assert_eq!(stroke.row(), &row(&[0, 4, 0, 0, 5]));
    }

    #[test]
    fn a_long_note_can_be_cut_or_moved() {
        let long = row(&[6, HOLD, HOLD, HOLD]);
        assert_eq!(Stroke::begin(Track::Chords, &long, 2, Some(6)).row(), &row(&[6, HOLD]));
        assert_eq!(Stroke::begin(Track::Chords, &long, 0, Some(6)).row(), &EMPTY);
        assert_eq!(Stroke::begin(Track::Chords, &long, 0, Some(2)).row(), &row(&[2, HOLD, HOLD, HOLD]));
        assert_eq!(Stroke::begin(Track::Chords, &long, 2, Some(9)).row(), &row(&[6, HOLD, 9, HOLD]));
    }

    #[test]
    fn a_melody_can_be_drawn_in_one_go() {
        let mut stroke = Stroke::begin(Track::Saron, &EMPTY, 2, Some(1));
        stroke.go(6, Some(9));
        assert_eq!(stroke.row(), &row(&[0, 0, 1, 3, 5, 7, 9]));
        stroke.go(6, Some(8));
        assert_eq!(stroke.row()[6], 8);
    }

    #[test]
    fn a_new_note_is_like_its_neighbor() {
        let melody = row(&[0, 0, 7, 0, 0, 4]);
        assert_eq!(Stroke::begin(Track::Saron, &melody, 4, None).note(), Some(7));
        assert_eq!(Stroke::begin(Track::Saron, &melody, 0, None).note(), Some(7));
        assert_eq!(Stroke::begin(Track::Saron, &melody, 9, None).note(), Some(4));
        assert_eq!(Stroke::begin(Track::Saron, &EMPTY, 9, None).note(), Some(1));
    }

    #[test]
    fn whatever_the_pointer_does_the_song_stays_valid() {
        let mut seed = 1_u64;
        let mut roll = |sides: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % sides
        };
        for track in Track::ALL {
            let mut now = EMPTY;
            for _ in 0..2000 {
                let values = usize::from(track.values());
                let mut value = || (roll(3) > 0).then(|| 1 + roll(values) as u8);
                let first = value();
                let mut stroke = Stroke::begin(track, &now, roll(STEPS), first);
                for _ in 0..roll(4) {
                    let value = (roll(3) > 0).then(|| 1 + roll(values) as u8);
                    stroke.go(roll(STEPS), value);
                }
                now = *stroke.row();
                assert!(now.iter().all(|&value| track.takes(value)), "{track:?}: {now:?}");
                let lonely =
                    now.iter().zip([0].iter().chain(&now)).any(|(&value, &before)| value == HOLD && before == 0);
                assert!(!lonely, "{track:?}: {now:?}");
            }
        }
    }
}
