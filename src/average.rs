//! A moving average that costs the same for every sample.

use crate::ring::Delay;

#[derive(Clone, Debug)]
pub(crate) struct MovingAverage {
    hist: Delay,
    /// The running sum of the last `len` values.
    sum: f64,
    /// The sum of the values since the last resync. After `len` of them it is the sum of the
    /// window, with none of the drift of the running sum, and takes its place.
    fresh: f64,
    len: usize,
    /// `1 / len`.
    inv_len: f64,
    since_resync: usize,
    /// What the window holds after `new` and `reset`.
    fill: f64,
}

impl MovingAverage {
    /// Of the last `len` values, which are zeros at first.
    pub(crate) fn new(len: usize) -> Self {
        let fill = 0.0;
        Self {
            hist: Delay::new(len, fill),
            sum: len as f64 * fill,
            fresh: 0.0,
            len,
            inv_len: 1.0 / len as f64,
            since_resync: 0,
            fill,
        }
    }

    pub(crate) fn process(&mut self, x: f64) -> f64 {
        self.sum += x - self.hist.push(x);
        self.fresh += x;
        self.since_resync += 1;
        if self.since_resync == self.len {
            // A running sum drifts. Once per window it is replaced by the sum of that window,
            // which has been added up on the way, so no sample costs more than another.
            self.sum = self.fresh;
            self.fresh = 0.0;
            self.since_resync = 0;
        }
        self.sum * self.inv_len
    }

    pub(crate) fn reset(&mut self) {
        self.hist.fill(self.fill);
        self.sum = self.len as f64 * self.fill;
        self.fresh = 0.0;
        self.since_resync = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The moving average is the mean of its window, also after sums of very different sizes.
    #[test]
    fn a_moving_average_is_the_mean_of_its_window() {
        let mut seed = 9_u64;
        let mut next = move || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 11) as f64 / (1_u64 << 53) as f64
        };
        let len = 37;
        let mut average = MovingAverage::new(len);
        let mut past = vec![0.0; len];
        for n in 0..20_000 {
            let x = if (n / 500) % 2 == 0 { 1e9 * next() } else { next() };
            past[n % len] = x;
            let mean = past.iter().sum::<f64>() / len as f64;
            let got = average.process(x);
            assert!((got - mean).abs() <= 1e-6 * mean.max(1.0), "{got} against {mean} at {n}");
        }
    }
}
