//! The look-ahead ceiling: a smooth gain that keeps `|gain * x| <= threshold`, the same one for
//! every channel.
//!
//! See `MATH_SPEC.md`, section 4. Nothing here allocates after `new`: the queue of the sliding
//! minimum never holds more than `delay + 1` entries, and it is given that many.

use crate::ring::History;
use std::collections::VecDeque;

#[derive(Clone, Debug)]
pub(crate) struct BoxAverage {
    hist: History,
    sum: f64,
    len: usize,
    since_resync: usize,
    /// What the window holds after `new` and `reset`.
    fill: f64,
}

impl BoxAverage {
    fn new(len: usize) -> Self {
        Self::filled(len, 1.0)
    }

    pub(crate) fn filled(len: usize, fill: f64) -> Self {
        Self { hist: History::new(len, fill), sum: len as f64 * fill, len, since_resync: 0, fill }
    }

    pub(crate) fn process(&mut self, x: f64) -> f64 {
        self.sum += x - self.hist.push(x);
        self.since_resync += 1;
        if self.since_resync == self.len {
            // A running sum drifts, so it is computed afresh once per window.
            self.sum = self.hist.window().iter().sum();
            self.since_resync = 0;
        }
        self.sum / self.len as f64
    }

    pub(crate) fn reset(&mut self) {
        self.hist.fill(self.fill);
        self.sum = self.len as f64 * self.fill;
        self.since_resync = 0;
    }
}

fn release_coefficient(release_samples: f64) -> f64 {
    1.0 - (-1.0 / release_samples.max(1.0)).exp()
}

/// The level of the sample before `x`. At a local peak it is raised to the vertex of the parabola
/// through its neighbours, because the samples alone read less than the peak.
fn previous_level(recent: &mut [f64; 2], x: f64) -> f64 {
    let [a, b] = recent.map(f64::abs);
    let same_sign = x * recent[1] > 0.0 && recent[0] * recent[1] > 0.0;
    let c = if same_sign { x.abs() } else { 0.0 };
    let curvature = a - 2.0 * b + c;
    *recent = [recent[1], x];
    if c > 0.0 && b >= a && b >= c && curvature < 0.0 { b - (c - a).powi(2) / (8.0 * curvature) } else { b }
}

#[derive(Debug)]
pub(crate) struct Ceiling<const C: usize> {
    release: f64,
    env: f64,
    minima: VecDeque<(u64, f64)>,
    span: u64,
    boxes: [BoxAverage; 4],
    delay: History<[f64; C]>,
    recent: [[f64; 2]; C],
    n: u64,
}

impl<const C: usize> Clone for Ceiling<C> {
    /// A derived clone would give the queue room for what it holds now, and it would grow later.
    fn clone(&self) -> Self {
        let mut minima = VecDeque::with_capacity(self.span as usize + 1);
        minima.extend(&self.minima);
        Self { minima, boxes: self.boxes.clone(), delay: self.delay.clone(), ..*self }
    }
}

impl<const C: usize> Ceiling<C> {
    /// `delay` is how late the audio comes out, in samples. It must be at least
    /// `4 * box_len - 3`, the length of the four averages plus the detector's one sample.
    pub(crate) fn new(box_len: usize, delay: usize, release_samples: f64) -> Self {
        assert!(delay + 3 >= 4 * box_len, "the delay must cover the averages");
        Self {
            release: release_coefficient(release_samples),
            env: 1.0,
            minima: VecDeque::with_capacity(delay + 1),
            span: delay as u64,
            boxes: std::array::from_fn(|_| BoxAverage::new(box_len)),
            delay: History::new(delay, [0.0; C]),
            recent: [[0.0; 2]; C],
            n: 0,
        }
    }

    /// How quickly the gain comes back after a peak.
    pub(crate) fn set_release(&mut self, release_samples: f64) {
        self.release = release_coefficient(release_samples);
    }

    /// Back to the state after `new`.
    pub(crate) fn reset(&mut self) {
        self.env = 1.0;
        self.minima.clear();
        self.boxes.iter_mut().for_each(BoxAverage::reset);
        self.delay.fill([0.0; C]);
        self.recent = [[0.0; 2]; C];
        self.n = 0;
    }

    /// Returns `(gain, x delayed)`. `threshold` is for the previous `x`: the product of the gain
    /// and the delayed `x` never exceeds, in magnitude, the threshold that was passed one call
    /// after that `x`. A threshold that does not move is simply never exceeded.
    pub(crate) fn process(&mut self, x: [f64; C], threshold: f64) -> (f64, [f64; C]) {
        let level =
            self.recent.iter_mut().zip(x).map(|(recent, x)| previous_level(recent, x)).fold(0.0, f64::max);

        let need = if level > threshold { threshold / level } else { 1.0 };
        self.env = need.min(self.env + (1.0 - self.env) * self.release);
        while self.minima.back().is_some_and(|&(_, v)| v >= self.env) {
            self.minima.pop_back();
        }
        self.minima.push_back((self.n, self.env));
        while self.minima.front().is_some_and(|&(i, _)| i + self.span <= self.n) {
            self.minima.pop_front();
        }
        let floor = self.minima.front().map_or(1.0, |&(_, v)| v);
        let gain = self.boxes.iter_mut().fold(floor, |g, average| average.process(g));
        self.n += 1;
        (gain, self.delay.push(x))
    }
}
