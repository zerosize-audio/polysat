//! The level that the curve and the leveller take, and the gain that gives it back.
//!
//! See `MATH_SPEC.md`, section 7.

use crate::curve::Order;

/// How long the powers before and behind the curve are averaged, in seconds.
const MEMORY_S: f64 = 3.0;
/// The level now, for predicting what a change of the settings does, in seconds.
const RECENT_S: f64 = 0.05;
/// Peak power over mean power of the signal that a prediction is made for: 7.2 dB, which is
/// what synthesizer notes have over 80 ms. A sine has 3 dB.
const CREST: f64 = 5.2;
/// A mean power that is too small to be worth matching: about -73 dB of full scale. Below it the
/// make-up gain rests at 1, so silence is not turned up.
const FLOOR: f64 = 5e-8;

/// The mean of `x^i` for amplitudes with the density `(1 - x^2)^((crest - 3) / 2)`. It is zero for
/// an odd `i`.
fn moments<const N: usize>(crest: f64) -> [f64; N] {
    let mut moments = [0.0; N];
    moments[0] = 1.0;
    for i in (2..N).step_by(2) {
        moments[i] = moments[i - 2] * (i - 1) as f64 / (crest + (i - 2) as f64);
    }
    moments
}

/// The peak that the leveller lets through of a steady signal with this peak, both as parts of
/// the range. `scale` is the leveller's and `eighth` the signal's mean eighth power over its peak's.
pub(crate) fn let_through(peak: f64, scale: f64, eighth: f64) -> f64 {
    (peak * (1.0 + scale * eighth * peak.powi(8)).powf(-0.125)).min(1.0)
}

/// Mean power behind the curve over the mean power before it, with the drive taken off again, for
/// a signal of the given peak whose peak power is `crest` times its mean power. `scale` is the
/// leveller's.
///
/// Exact for amplitudes with the density `(1 - x^2)^((crest - 3) / 2)` at a steady level. A sine
/// is `crest = 2`.
pub(crate) fn power_ratio(
    order: Order,
    [odd, bias, drive]: [f64; 3],
    peak: f64,
    crest: f64,
    scale: f64,
) -> f64 {
    const TERMS: usize = 32;
    let n = order.n();
    let moments: [f64; 2 * TERMS] = moments(crest);
    // S(a x) = sum of c[j] x^j, where `a` is what the leveller lets through.
    let range = 1.0 - bias.abs();
    let a = range * let_through(drive * peak / range, scale, moments[8]);
    let mut c = [0.0; TERMS];
    let mut binomial = 1.0; // of (1 - t^2)^n
    for k in 0..=n {
        let m = 2 * k + 1;
        let flat_top = if k % 2 == 0 { binomial } else { -binomial } / m as f64;
        binomial *= (n - k) as f64 / (k + 1) as f64;
        let t = odd * flat_top + if k == 0 { 1.0 - odd } else { 0.0 };
        // t (u + bias)^m, from the highest power of u down.
        let mut term = t * a.powi(m as i32);
        for j in (1..=m).rev() {
            c[j] += term;
            if bias == 0.0 {
                break;
            }
            term *= bias / a * j as f64 / (m - j + 1) as f64;
        }
    }
    let mean: f64 = c.iter().zip(&moments).map(|(c, m)| c * m).sum();
    let power: f64 = (1..TERMS)
        .filter(|&i| c[i] != 0.0)
        .map(|i| c[i] * c.iter().zip(&moments[i..]).map(|(c, m)| c * m).sum::<f64>())
        .sum();
    // The high-pass behind a shifted curve takes the mean out.
    (power - mean * mean) * crest / (drive * peak).powi(2)
}

/// Compares the power before the curve with the power behind it.
#[derive(Clone, Debug)]
pub(crate) struct Follower {
    before: f64,
    behind: f64,
    recent: f64,
    memory: f64,
    recent_rate: f64,
    /// A change of the settings on its way into `behind`: a factor per sample, and for how long.
    drift: f64,
    drift_left: usize,
}

impl Follower {
    pub(crate) fn new(rate: f64) -> Self {
        let coefficient = |seconds: f64| 1.0 - (-1.0 / (seconds * rate)).exp();
        Self {
            before: 0.0,
            behind: 0.0,
            recent: 0.0,
            memory: coefficient(MEMORY_S),
            recent_rate: coefficient(RECENT_S),
            drift: 1.0,
            drift_left: 0,
        }
    }

    /// Forgets everything, as after `new`.
    pub(crate) fn clear(&mut self) {
        *self = Self { before: 0.0, behind: 0.0, recent: 0.0, drift: 1.0, drift_left: 0, ..*self };
    }

    /// The settings are where they were going, so what was expected of them has happened. The
    /// two powers stay: the sound is forgotten at a reset, and its level is not. Without them
    /// the gain would have to be found again from the first milliseconds of the next sound,
    /// and would move by all of its size while they play.
    pub(crate) fn settle(&mut self) {
        self.behind *= self.drift.powf(self.drift_left as f64);
        (self.drift, self.drift_left) = (1.0, 0);
    }

    /// The peak that the signal has now, by the crest of a typical one.
    pub(crate) fn peak(&self) -> f64 {
        (self.recent * CREST).sqrt()
    }

    /// The settings change over the next `len` samples, and with them the power behind the curve
    /// is expected to change by `factor`.
    pub(crate) fn expect(&mut self, factor: f64, len: usize) {
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        let on_its_way = self.drift.ln() * self.drift_left as f64;
        self.drift_left = len.max(1);
        self.drift = ((on_its_way + factor.ln()) / self.drift_left as f64).exp();
    }

    /// The make-up gain after a frame with these powers.
    #[inline]
    pub(crate) fn process(&mut self, before: f64, behind: f64) -> f64 {
        if self.drift_left > 0 {
            self.drift_left -= 1;
            self.behind *= self.drift;
        }
        self.before += self.memory * (before - self.before);
        self.behind += self.memory * (behind - self.behind);
        self.recent += self.recent_rate * (before - self.recent);
        for power in [&mut self.before, &mut self.behind, &mut self.recent] {
            if *power < crate::TINY {
                *power = 0.0;
            }
        }
        self.gain()
    }

    pub(crate) fn gain(&self) -> f64 {
        ((self.before + FLOOR) / (self.behind + FLOOR)).sqrt()
    }
}

/// The factor that a change of the settings puts on the power behind the curve, for a signal of
/// this peak. Settings are the drive, the bias and `odd`.
pub(crate) fn change(order: Order, [from, to]: [[f64; 3]; 2], peak: f64, scale: f64) -> f64 {
    if peak < 1e-9 {
        return 1.0;
    }
    let ratio = |[drive, bias, odd]: [f64; 3]| power_ratio(order, [odd, bias, drive], peak, CREST, scale);
    ratio(to) / ratio(from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Curve;
    use std::f64::consts::TAU;

    #[test]
    fn the_formula_is_the_average_over_a_sine() {
        for order in [Order::Three, Order::Seven, Order::Fifteen] {
            for (odd, bias) in [(1.0, 0.0), (1.0, 0.3), (0.6, -0.5), (0.0, 0.2)] {
                for (drive, peak) in [(0.01, 0.5), (1.0, 0.27), (8.0, 0.27), (60.0, 1.0)] {
                    let curve = Curve::new(order, odd, bias);
                    let scale = 10_f64.powf(1.2) * 128.0 / 35.0;
                    let a = curve.range() * let_through(drive * peak / curve.range(), scale, 35.0 / 128.0);
                    let (mut sum, mut squares) = (0.0, 0.0);
                    for i in 0..1024 {
                        let y = curve.eval(a * (TAU * f64::from(i) / 1024.0).sin());
                        sum += y / 1024.0;
                        squares += y * y / 1024.0;
                    }
                    let want = (squares - sum * sum) / (drive * peak).powi(2) * 2.0;
                    let got = power_ratio(order, [odd, bias, drive], peak, 2.0, scale);
                    let db = 10.0 * (got / want).log10();
                    assert!(db.abs() < 1e-3, "{order:?} {odd} {bias} {drive} {peak}: off by {db} dB");
                }
            }
        }
    }
}
