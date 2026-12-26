//! Linear-phase 2x interpolation and decimation with Kaiser-windowed-sinc halfband filters.
//!
//! See `MATH_SPEC.md`, section 5.

use crate::ring::History;
use std::f64::consts::PI;

/// Taps on each side and Kaiser beta of every 2x stage, from the sample rate upwards.
///
/// Stage 0 passes up to 0.425 of the sample rate and stops from 0.575 of it: 20 kHz and 28 kHz
/// at 48 kHz. The later stages have wide transition bands and are short. All are designed for
/// about 125 dB.
pub(crate) const STAGES: [(usize, f64); 4] = [(28, 13.0), (8, 13.0), (6, 13.0), (5, 13.0)];

fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..80 {
        term *= (x / (2.0 * f64::from(k))).powi(2);
        sum += term;
    }
    sum
}

/// `taps[k]` weights the sample at the half-sample offset `k - m + 0.5`.
fn design(m: usize, beta: f64) -> Vec<f64> {
    (0..2 * m)
        .map(|k| {
            let d = k as f64 - m as f64 + 0.5;
            let window = bessel_i0(beta * (1.0 - (d / m as f64).powi(2)).max(0.0).sqrt()) / bessel_i0(beta);
            (PI * d).sin() / (PI * d) * window
        })
        .collect()
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Doubles the rate. Delays by `m` input samples.
#[derive(Clone, Debug)]
pub(crate) struct Up2 {
    taps: Vec<f64>,
    hist: History,
}

impl Up2 {
    pub(crate) fn new(m: usize, beta: f64) -> Self {
        Self { taps: design(m, beta), hist: History::new(2 * m, 0.0) }
    }

    pub(crate) fn process(&mut self, x: f64) -> [f64; 2] {
        self.hist.push(x);
        let w = self.hist.window();
        [w[w.len() / 2 - 1], dot(w, &self.taps)]
    }

    pub(crate) fn reset(&mut self) {
        self.hist.fill(0.0);
    }
}

/// Halves the rate. Delays by `m - 1` output samples.
#[derive(Clone, Debug)]
pub(crate) struct Down2 {
    taps: Vec<f64>,
    even: History,
    odd: History,
}

impl Down2 {
    pub(crate) fn new(m: usize, beta: f64) -> Self {
        Self { taps: design(m, beta), even: History::new(m, 0.0), odd: History::new(2 * m, 0.0) }
    }

    pub(crate) fn process(&mut self, [even, odd]: [f64; 2]) -> f64 {
        self.even.push(even);
        self.odd.push(odd);
        0.5 * (self.even.window()[0] + dot(self.odd.window(), &self.taps))
    }

    pub(crate) fn reset(&mut self) {
        self.even.fill(0.0);
        self.odd.fill(0.0);
    }
}

/// Delay of `stages` interpolators and their decimators, in samples at the top rate,
/// without the whole samples of stage 0.
pub(crate) fn fractional_delay(stages: usize) -> usize {
    (1..stages).map(|i| (2 * STAGES[i].0 - 1) << (stages - i)).sum()
}

/// Delay of stage 0's interpolator and decimator, in samples at the base rate.
pub(crate) const fn base_delay() -> usize {
    2 * STAGES[0].0 - 1
}
