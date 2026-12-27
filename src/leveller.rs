//! The leveller: a gain made from a power of the signal, with nothing in its path that depends
//! on where the samples fall.
//!
//! See `MATH_SPEC.md`, section 11. The ceiling reads peaks off the samples, with `abs`, a maximum
//! and a sliding minimum. None of them is a polynomial, so their output has images around the
//! multiples of the rate, and no filter at that rate removes those (Theorems 1 and 2): the
//! residue of a moving ceiling. The leveller's detector is a polynomial, the eighth power. Its
//! gain keeps every input below the threshold (Theorem 3), so it takes the ceiling's place.

use crate::{ceiling::BoxAverage, ring::History};

/// The mean of the eighth power of a sine of peak 1.
const SINE_POWER: f64 = 35.0 / 128.0;

#[derive(Clone, Debug)]
pub(crate) struct Leveller<const C: usize> {
    /// Four moving averages in a row: a positive kernel `4 * box_len - 3` long.
    boxes: [BoxAverage; 4],
    delay: History<[f64; C]>,
    /// The eighth power of each sample, delayed with it.
    powers: History,
    /// What the mean eighth power is multiplied by before 1 is added.
    scale: f64,
}

impl<const C: usize> Leveller<C> {
    /// The delay that centres the kernel on the audio, in samples: half its length.
    pub(crate) const fn delay(box_len: usize) -> usize {
        2 * (box_len - 1)
    }

    /// `margin_db` is how far below the threshold a loud sine is brought. Sounds with a higher
    /// crest inside the window come closer to it. `delay` is how late the audio comes out, at
    /// least [`Self::delay`]; the few samples more that make the latency whole leave the kernel
    /// that much off centre.
    pub(crate) fn new(box_len: usize, margin_db: f64, delay: usize) -> Self {
        assert!(box_len >= 2 && delay >= Self::delay(box_len), "the delay covers half the kernel");
        Self {
            boxes: std::array::from_fn(|_| BoxAverage::filled(box_len, 0.0)),
            delay: History::new(delay, [0.0; C]),
            powers: History::new(delay, 0.0),
            scale: 10_f64.powf(0.4 * margin_db) / SINE_POWER,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.boxes.iter_mut().for_each(BoxAverage::reset);
        self.delay.fill([0.0; C]);
        self.powers.fill(0.0);
    }

    /// Returns `(gain, x delayed)`. With `u = (x / threshold)^8`, summed over the channels,
    /// `gain = (1 + u delayed + scale * mean(u))^(-1/8)`, the mean taken around the delayed `x`.
    ///
    /// The delayed `u` itself is in the sum, so `gain * |x delayed|` is below the threshold that
    /// was passed with that `x`, for every input.
    pub(crate) fn process(&mut self, x: [f64; C], threshold: f64) -> (f64, [f64; C]) {
        let inv = 1.0 / threshold;
        let power: f64 = x.iter().map(|v| ((v * inv).powi(2)).powi(4)).sum();
        let mean = self.boxes.iter_mut().fold(power, |s, average| average.process(s)).max(0.0);
        let own = self.powers.push(power);
        let gain = (1.0 + own + self.scale * mean).sqrt().sqrt().sqrt().recip();
        (gain, self.delay.push(x))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A loud sine comes out `margin_db` below the threshold, whatever its level.
    #[test]
    fn a_loud_sine_lands_at_the_margin() {
        for level in [10.0, 1000.0] {
            let mut leveller = Leveller::<1>::new(96, 3.0, 190);
            let peak = (0..20_000)
                .map(|n| {
                    let (gain, [x]) = leveller.process([level * (0.37 * f64::from(n)).sin()], 1.0);
                    if n > 2000 { (gain * x).abs() } else { 0.0 }
                })
                .fold(0.0, f64::max);
            // The sample's own power adds 2 % to the sum at the peak, which is 0.02 dB.
            assert!((20.0 * peak.log10() + 3.0).abs() < 0.08, "{} dB", 20.0 * peak.log10());
        }
    }

    /// The gain times the delayed sample is below the threshold for every input, with no margin.
    #[test]
    fn it_bounds_every_input() {
        let mut seed = 3_u64;
        let mut next = move || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 11) as f64 / (1_u64 << 53) as f64
        };
        let mut leveller = Leveller::<2>::new(48, 0.0, 97);
        for n in 0..200_000 {
            // Clicks in silence, bursts, and levels from 1e-6 to 1e6.
            let size = 10_f64.powf(12.0 * next() - 6.0);
            let x = if n % 311 == 0 {
                [size, -size]
            } else if n % 4000 < 300 {
                [size * next(), 0.0]
            } else {
                [0.0; 2]
            };
            let (gain, late) = leveller.process(x, 1.0);
            assert!(gain <= 1.0 && late.iter().all(|v| (gain * v).abs() < 1.0), "{late:?} at gain {gain}");
        }
    }
}
