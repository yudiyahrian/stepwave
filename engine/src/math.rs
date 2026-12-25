//! Small functions that give the same result on every machine.
//!
//! The ones from the system differ in the last digits. With these, the browser, the desktop and
//! the WAV file get the same samples, and the tests can compare them bit by bit.

/// The sine of a full turn: `sine(0.25)` is 1.
pub fn sine(turns: f32) -> f32 {
    let x = turns - (turns + 0.5).floor();
    let x = if x > 0.25 {
        0.5 - x
    } else if x < -0.25 {
        -0.5 - x
    } else {
        x
    };
    let square = x * x;
    let mut sum = -15.094_643;
    for factor in [42.058_693, -76.705_86, 81.605_25, -41.341_7, 6.283_185_5] {
        sum = sum * square + factor;
    }
    sum * x
}

/// 2 to the power of `x`.
pub fn exp2(x: f32) -> f32 {
    let x = x.clamp(-120.0, 120.0);
    let whole = (x + 0.5).floor();
    let rest = (x - whole) * std::f32::consts::LN_2;
    let mut sum = 1.0 / 720.0;
    for factor in [1.0 / 120.0, 1.0 / 24.0, 1.0 / 6.0, 0.5, 1.0, 1.0] {
        sum = sum * rest + factor;
    }
    sum * f32::from_bits(((whole as i32 + 127) as u32) << 23)
}

/// The power of 2 that gives `x`, which must be above zero.
pub fn log2(x: f32) -> f32 {
    // Split into a power of 2 and a rest between 0.7 and 1.4.
    let bits = x.to_bits().wrapping_sub(0x3F35_04F3);
    let whole = (bits as i32) >> 23;
    let rest = f32::from_bits((bits & 0x007F_FFFF) + 0x3F35_04F3);
    let x = (rest - 1.0) / (rest + 1.0);
    let square = x * x;
    let mut sum = 1.0 / 9.0;
    for factor in [1.0 / 7.0, 0.2, 1.0 / 3.0, 1.0] {
        sum = sum * square + factor;
    }
    whole as f32 + 2.0 * std::f32::consts::LOG2_E * x * sum
}

/// The factor per sample that makes something fade to about a third in `seconds`.
pub fn fade(seconds: f32, rate: f32) -> f32 {
    exp2(-std::f32::consts::LOG2_E / (seconds * rate).max(1.0))
}

/// Bends a wave at the top, like a tube that gets too much. Never above 1.
pub fn squash(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

/// Leaves quiet samples as they are, and never lets a loud one above 31/32.
pub fn limit(x: f32) -> f32 {
    const FREE: f32 = 22.0 / 32.0;
    const REST: f32 = 9.0 / 32.0;
    let over = x.abs() - FREE;
    if over <= 0.0 { x } else { (FREE + REST * squash(over / REST)).copysign(x) }
}

/// Numbers this small are silence, but some processors need a hundred times longer for them.
pub fn flush(x: f32) -> f32 {
    if x.abs() < 1e-15 { 0.0 } else { x }
}

/// From `a` to `b`.
pub fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}

/// From `a` to `b`, in steps that sound equal.
pub fn sweep(a: f32, b: f32, part: f32) -> f32 {
    a * exp2(part * log2(b / a))
}

/// White noise between -1 and 1.
#[derive(Clone, Copy, Debug)]
pub struct Noise(u32);

impl Default for Noise {
    fn default() -> Self {
        Self(0x9E37_79B9)
    }
}

impl Noise {
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        // The upper 23 bits become a number between 2 and 4.
        f32::from_bits(self.0 >> 9 | 0x4000_0000) - 3.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_to_the_real_functions() {
        for n in -4000..4000 {
            let x = n as f32 / 700.0;
            assert!((sine(x) - (f64::from(x) * std::f64::consts::TAU).sin() as f32).abs() < 1e-6, "sine({x})");
            assert!((exp2(x) / f64::from(x).exp2() as f32 - 1.0).abs() < 1e-6, "exp2({x})");
            assert!((log2(exp2(x)) - x).abs() < 1e-6, "log2 of 2 to the {x}");
        }
    }

    #[test]
    fn the_limit_is_smooth_and_never_reached() {
        let mut before = limit(-6.0);
        for n in -5999..6000 {
            let now = limit(n as f32 / 1000.0);
            assert!((-1e-6..0.001_01).contains(&(now - before)) && now.abs() <= 31.0 / 32.0);
            before = now;
        }
        assert_eq!(limit(0.5), 0.5);
    }

    #[test]
    fn noise_is_centered_and_stays_in_range() {
        let mut noise = Noise::default();
        let mut sum = 0.0;
        for _ in 0..100_000 {
            let x = noise.next();
            assert!((-1.0..1.0).contains(&x));
            sum += x;
        }
        assert!((sum / 100_000.0).abs() < 0.01);
    }
}
