//! Every track is a string with its notes on it, and it swings the way it sounds.

use crate::theme::{COCONUT, bold};
use egui::{Align2, Color32, Painter, Pos2, Rangef, Rect, Shape, Stroke, pos2, vec2};
use stepwave_engine::song::STEPS;

/// Where the 16 steps are from left to right. After every beat there is a little more space.
#[derive(Clone, Copy, Debug)]
pub struct Steps {
    left: f32,
    width: f32,
    gap: f32,
}

impl Steps {
    pub fn new(span: Rangef, gap: f32) -> Self {
        Self { left: span.min, width: (span.span() - 3.0 * gap) / STEPS as f32, gap }
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn span(&self) -> Rangef {
        Rangef::new(self.left, self.cell(STEPS - 1, Rangef::EVERYTHING).right())
    }

    pub fn cell(&self, step: usize, y: Rangef) -> Rect {
        let left = self.left + step as f32 * self.width + (step / 4) as f32 * self.gap;
        Rect::from_x_y_ranges(left..=left + self.width, y)
    }

    pub fn center(&self, step: usize) -> f32 {
        self.cell(step, Rangef::EVERYTHING).center().x
    }

    /// The step that is closest to `x`.
    pub fn at(&self, x: f32) -> usize {
        let away = |step: &usize| (self.center(*step) - x).abs();
        (0..STEPS).min_by(|a, b| away(a).total_cmp(&away(b))).unwrap_or(0)
    }

    /// Where the hand is, `now` steps after the start. It passes every note exactly when the note
    /// sounds, so with swing it is slower on the way to every second step.
    pub fn hand(&self, now: f32, swing: u8) -> f32 {
        let pair = (now / 2.0).floor() * 2.0;
        let (since, late) = (now - pair, 1.0 + f32::from(swing) / 200.0);
        let place = pair + if since < late { since / late } else { 1.0 + (since - late) / (2.0 - late) };
        let step = place.max(0.0) as usize;
        let from = if place < 0.0 { self.left } else { self.center(step.min(STEPS - 1)) };
        let to = if step + 1 < STEPS { self.center(step + 1) } else { self.span().max };
        from + (to - from) * (place - step as f32).clamp(0.0, 1.0)
    }
}

const PARTS: usize = 144;

/// The shape of a string right now.
pub struct Swing {
    lifts: [f32; PARTS + 1],
    span: Rangef,
    y: f32,
}

impl Swing {
    /// `most` is how far it can swing.
    pub fn new(samples: &[f32], span: Rangef, y: f32, most: f32) -> Self {
        let show = samples.len() * 15 / 32;
        // Begin where the wave goes up through zero. Then the picture stands still, although every
        // time it is another piece of the sound.
        let up = |&n: &usize| samples[n] <= 0.0 && samples[n + 1] > 0.0;
        let start = (0..samples.len() - show - 1).find(up).unwrap_or(0);
        let lifts = std::array::from_fn(|n| {
            let part = n as f32 / PARTS as f32;
            let at = start as f32 + part * show as f32;
            let (a, b) = (samples[at as usize], samples[at as usize + 1]);
            let x = 2.6 * (a + (b - a) * at.fract());
            // Quiet sounds should be visible too, and both ends are tied to something.
            -most * x / (1.0 + x.abs()) * (4.0 * part * (1.0 - part)).sqrt()
        });
        Self { lifts, span, y }
    }

    pub fn at(&self, x: f32) -> Pos2 {
        let part = ((x - self.span.min) / self.span.span()).clamp(0.0, 1.0) * PARTS as f32;
        let n = (part as usize).min(PARTS - 1);
        pos2(x, self.y + self.lifts[n] + (self.lifts[n + 1] - self.lifts[n]) * (part - n as f32))
    }

    /// Where a thing hangs that is this wide. It does not follow every small wave.
    pub fn under(&self, x: f32, radius: f32) -> Pos2 {
        let y = (-2..=2).map(|n| self.at(x + n as f32 * radius / 2.0).y).sum::<f32>() / 5.0;
        pos2(x, y)
    }

    pub fn is_quiet(&self) -> bool {
        self.lifts.iter().all(|lift| lift.abs() < 0.1)
    }

    pub fn paint(&self, painter: &Painter, stroke: Stroke) {
        if self.is_quiet() {
            painter.hline(self.span, self.y, stroke);
            return;
        }
        let step = self.span.span() / PARTS as f32;
        let points = (0..=PARTS).map(|n| pos2(self.span.min + n as f32 * step, self.y + self.lifts[n])).collect();
        painter.add(Shape::line(points, stroke));
    }
}

/// A bead on a string. `heat` goes from 0 to 1 and says how much it sounds right now.
pub fn bead(painter: &Painter, at: Pos2, radius: f32, color: Color32, heat: f32) {
    if heat > 0.02 {
        let ring = Stroke::new(1.0 + 2.5 * heat, color.gamma_multiply(heat));
        painter.circle_stroke(at, radius + 3.0 + 8.0 * (1.0 - heat), ring);
    }
    painter.circle_filled(at, radius, color.lerp_to_gamma(Color32::WHITE, 0.55 * heat));
    let shine = Color32::WHITE.gamma_multiply(color.a() as f32 / 255.0 * 0.6);
    painter.circle_filled(at - vec2(radius, radius) * 0.36, radius * 0.24, shine);
}

/// A long note is wrapped around the string and bends with it.
pub fn wrap(painter: &Painter, swing: &Swing, from: f32, to: f32, radius: f32, color: Color32, heat: f32) {
    let color = color.lerp_to_gamma(Color32::WHITE, 0.45 * heat);
    let count = ((to - from) / 7.0).ceil().max(1.0);
    let at = |n: f32| swing.under(from + (to - from) * n / count, radius);
    let points: Vec<Pos2> = (0..=count as usize).map(|n| at(n as f32)).collect();
    painter.add(Shape::line(points, Stroke::new(2.0 * radius, color)));
    painter.circle_filled(at(0.0), radius, color);
    painter.circle_filled(at(count), radius, color);
}

/// The name of a note, written on it. A dot above means an octave higher, as in the notes for a
/// gamelan.
pub fn name(painter: &Painter, at: Pos2, (text, is_high): (&str, bool), size: f32, color: Color32) {
    let down = if is_high { size * 0.17 } else { size * 0.03 };
    let place = painter.text(at + vec2(0.0, down), Align2::CENTER_CENTER, text, bold(size), color);
    if is_high {
        painter.circle_filled(pos2(place.center().x, at.y - size * 0.45), size * 0.105, color);
    }
}

/// The place where a note could be.
pub fn knot(painter: &Painter, at: Pos2, on_beat: bool, opacity: f32) {
    let (radius, strength) = if on_beat { (3.2, 0.75) } else { (2.2, 0.5) };
    painter.circle_filled(at, radius, COCONUT.gamma_multiply(strength * opacity));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_is_on_a_step_when_it_sounds() {
        let steps = Steps::new(Rangef::new(100.0, 900.0), 10.0);
        for swing in [0_u8, 40, 100] {
            for step in 0..STEPS {
                let late = if step % 2 == 1 { f32::from(swing) / 200.0 } else { 0.0 };
                let x = steps.hand(step as f32 + late, swing);
                assert!((x - steps.center(step)).abs() < 0.01, "step {step}, swing {swing}: {x}");
                assert_eq!(steps.at(x), step);
            }
            // It never goes back.
            let way: Vec<f32> = (-4..160).map(|n| steps.hand(n as f32 / 10.0, swing)).collect();
            assert!(way.is_sorted(), "{way:?}");
        }
    }

    #[test]
    fn a_silent_string_is_straight_and_a_loud_one_stays_in_its_place() {
        let span = Rangef::new(0.0, 500.0);
        assert!(Swing::new(&[0.0; 256], span, 50.0, 20.0).is_quiet());
        let loud: Vec<f32> = (0..256).map(|n| (n as f32 / 9.0).sin()).collect();
        let swing = Swing::new(&loud, span, 50.0, 20.0);
        assert!(!swing.is_quiet());
        assert!((0..=500).all(|x| (swing.at(x as f32).y - 50.0).abs() < 20.0));
        assert_eq!((swing.at(0.0).y, swing.at(500.0).y), (50.0, 50.0));
    }
}
