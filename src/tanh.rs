//! Two classic saturators beside the polynomial one: `tanh`, oversampled, and `tanh` on each of
//! three bands.
//!
//! Neither has what [`Saturator`](crate::Saturator) has. `tanh` is not a polynomial, so it
//! aliases, more the harder it is driven, and oversampling only pushes that down
//! (`MATH_SPEC.md`, sections 11 and 12). They are here for their sound: `tanh` distorts more the
//! harder it is driven, and on three bands a loud bass no longer modulates or buries what plays
//! above it.
//!
//! ```
//! use polysat::tanh::{TanhConfig, TanhParams, TanhSaturator};
//!
//! // `TanhConfig::new` is one `tanh` over everything; `bands` splits at 300 Hz and 2.5 kHz.
//! let config = TanhConfig::bands(48_000.0);
//! let mut sat = TanhSaturator::new(config, TanhParams { drive_db: 12.0, ..TanhParams::default() });
//! assert_eq!(sat.latency(), config.latency());
//!
//! let mut block = [0.0_f32; 256];
//! for (n, x) in block.iter_mut().enumerate() {
//!     *x = (n as f32 * 0.05).sin();
//! }
//! sat.process_block(&mut block);
//! assert!(block.iter().all(|y| y.is_finite()));
//! ```

use crate::halfband::{self, Down2, STAGES, Up2};
use crate::ring::Delay;
use crate::{Ramp, Sample, TINY, db, same, verify_targets};
use std::f64::consts::{PI, SQRT_2};

/// How many times the sample rate the curve runs at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Oversampling {
    /// Twice.
    X2,
    /// Four times.
    X4,
    /// Eight times.
    #[default]
    X8,
    /// Sixteen times.
    X16,
}

impl Oversampling {
    const fn stages(self) -> usize {
        match self {
            Self::X2 => 1,
            Self::X4 => 2,
            Self::X8 => 3,
            Self::X16 => 4,
        }
    }

    /// The factor itself.
    #[must_use]
    pub const fn ratio(self) -> usize {
        1 << self.stages()
    }
}

/// What is fixed for the life of a [`TanhSaturator`]. To change any of it, make a new one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TanhConfig {
    /// The rate of the samples passed to `process`, in Hz.
    pub sample_rate: f64,
    /// The rate that `tanh` runs at. More is cleaner and costs in proportion.
    pub oversampling: Oversampling,
    /// `Some([low, high])` saturates three bands apart, split at these two frequencies. `None`
    /// is one `tanh` over everything.
    pub splits_hz: Option<[f64; 2]>,
    /// How long a change of [`TanhParams`] takes to arrive. 0 changes them at once.
    pub smoothing_ms: f64,
}

impl TanhConfig {
    /// One `tanh` over everything, at 8x, with 20 ms for a change of the settings.
    #[must_use]
    pub const fn new(sample_rate: f64) -> Self {
        Self { sample_rate, oversampling: Oversampling::X8, splits_hz: None, smoothing_ms: 20.0 }
    }

    /// Three bands, split at 300 Hz and 2.5 kHz.
    #[must_use]
    pub const fn bands(sample_rate: f64) -> Self {
        Self { splits_hz: Some([300.0, 2500.0]), ..Self::new(sample_rate) }
    }

    /// The delay from input to output, in samples, of every saturator made from this. The
    /// crossover of [`bands`](Self::bands) adds a phase shift that this does not count.
    ///
    /// # Panics
    ///
    /// If `sample_rate` is not a positive number.
    #[must_use]
    pub fn latency(&self) -> usize {
        self.layout().1
    }

    /// The delay to add at the top rate for the latency to be whole, and the latency.
    fn layout(&self) -> (usize, usize) {
        assert!(self.sample_rate.is_finite() && self.sample_rate > 0.0, "the sample rate must be positive");
        let stages = self.oversampling.stages();
        let ratio = self.oversampling.ratio();
        let fractional = halfband::fractional_delay(stages);
        let delay = verify_targets::aligned_delay(0, fractional, ratio - 1);
        (delay, halfband::base_delay() + (delay + fractional) / ratio)
    }

    /// The two split frequencies, in order and inside the band, if there are bands.
    fn splits(&self) -> Option<[f64; 2]> {
        let [a, b] = self.splits_hz?;
        let top = 0.45 * self.sample_rate;
        let clean = |f: f64, default: f64| if f.is_finite() { f.clamp(20.0, top) } else { default.min(top) };
        let (a, b) = (clean(a, 300.0), clean(b, 2500.0));
        Some([a.min(b), a.max(b)])
    }
}

/// The knobs of a [`TanhSaturator`]. All of them may be automated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TanhParams {
    /// Gain into `tanh`, up to ±120 dB. The same gain is taken off behind it, so the drive
    /// changes the colour and not the level of quiet signals.
    pub drive_db: f64,
    /// More or less drive for the low, the middle and the high band, ±60 dB each. Without
    /// bands only the first is used.
    pub band_db: [f64; 3],
    /// 0 is the signal without `tanh`, 1 the saturated one. With bands, the signal without
    /// `tanh` has the phase shift of the crossover, so the two mix without cancelling.
    pub balance: f64,
    /// Gain of the output.
    pub output_db: f64,
}

impl Default for TanhParams {
    fn default() -> Self {
        Self { drive_db: 0.0, band_db: [0.0; 3], balance: 1.0, output_db: 0.0 }
    }
}

impl TanhParams {
    /// The same settings with every value inside its range. A value that is not a number
    /// becomes the default.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let or = |x: f64, default: f64| if x.is_nan() { default } else { x };
        Self {
            drive_db: or(self.drive_db, 0.0).clamp(-120.0, 120.0),
            band_db: self.band_db.map(|x| or(x, 0.0).clamp(-60.0, 60.0)),
            balance: or(self.balance, 1.0).clamp(0.0, 1.0),
            output_db: or(self.output_db, 0.0).min(120.0),
        }
    }
}

/// A second-order state-variable filter in its trapezoidal form, with the damping of a
/// Butterworth filter. One step gives the low-pass, the band-pass and the high-pass.
#[derive(Clone, Copy, Debug)]
struct Svf {
    a1: f64,
    a2: f64,
    a3: f64,
    s1: f64,
    s2: f64,
}

impl Svf {
    fn new(cutoff_hz: f64, rate: f64) -> Self {
        let g = (PI * cutoff_hz / rate).tan();
        let a1 = 1.0 / (1.0 + g * (g + SQRT_2));
        Self { a1, a2: g * a1, a3: g * g * a1, s1: 0.0, s2: 0.0 }
    }

    /// `[low, band, high]`.
    #[inline]
    fn process(&mut self, x: f64) -> [f64; 3] {
        let v3 = x - self.s2;
        let band = self.a1 * self.s1 + self.a2 * v3;
        let low = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = 2.0 * band - self.s1;
        self.s2 = 2.0 * low - self.s2;
        for s in [&mut self.s1, &mut self.s2] {
            if s.abs() < TINY {
                *s = 0.0;
            }
        }
        [low, band, x - SQRT_2 * band - low]
    }

    fn reset(&mut self) {
        (self.s1, self.s2) = (0.0, 0.0);
    }
}

/// A fourth-order Linkwitz-Riley split: two Butterworth filters in a row for each side. The
/// two sides sum to an all-pass of the input.
#[derive(Clone, Copy, Debug)]
struct Split {
    first: Svf,
    low: Svf,
    high: Svf,
}

impl Split {
    fn new(cutoff_hz: f64, rate: f64) -> Self {
        let svf = Svf::new(cutoff_hz, rate);
        Self { first: svf, low: svf, high: svf }
    }

    /// `[below, above]`.
    #[inline]
    fn process(&mut self, x: f64) -> [f64; 2] {
        let [low, _, high] = self.first.process(x);
        [self.low.process(low)[0], self.high.process(high)[2]]
    }

    fn reset(&mut self) {
        [&mut self.first, &mut self.low, &mut self.high].into_iter().for_each(Svf::reset);
    }
}

/// Three bands that sum to an all-pass of the input.
#[derive(Clone, Copy, Debug)]
struct Crossover {
    upper: Split,
    lower: Split,
    /// The phase of the lower split, for the high band, which does not pass through it.
    phase: Svf,
}

impl Crossover {
    fn new([low_hz, high_hz]: [f64; 2], rate: f64) -> Self {
        Self {
            upper: Split::new(high_hz, rate),
            lower: Split::new(low_hz, rate),
            phase: Svf::new(low_hz, rate),
        }
    }

    /// `[low, middle, high]`.
    #[inline]
    fn process(&mut self, x: f64) -> [f64; 3] {
        let [rest, high] = self.upper.process(x);
        let [low, middle] = self.lower.process(rest);
        // The two sides of a split sum to `high - 2 * sqrt(2) * band` of one such filter.
        let [_, band, _] = self.phase.process(high);
        [low, middle, high - 2.0 * SQRT_2 * band]
    }

    fn reset(&mut self) {
        self.upper.reset();
        self.lower.reset();
        self.phase.reset();
    }
}

/// `tanh` at several times the sample rate, on everything or on three bands. One channel: for
/// two, use two, since nothing is shared between them.
///
/// Making one allocates. Nothing else does.
#[derive(Clone, Debug)]
pub struct TanhSaturator {
    config: TanhConfig,
    params: TanhParams,
    up: Vec<Up2>,
    down: Vec<Down2>,
    crossover: Option<Crossover>,
    /// The drive of each band, the balance and the gain of the output, at the top rate.
    knobs: Ramp<5>,
    inv_drive: [f64; 3],
    /// What makes the latency a whole number of samples.
    align: Option<Delay>,
    latency: usize,
    /// The largest value that the `tanh` of each band was given.
    peaks: [f64; 3],
}

impl TanhSaturator {
    /// Makes everything that will ever be needed. This is the only place that allocates.
    ///
    /// # Panics
    ///
    /// If `config.sample_rate` is not a positive number.
    #[must_use]
    pub fn new(config: TanhConfig, params: TanhParams) -> Self {
        let (delay, latency) = config.layout();
        let params = params.sanitized();
        let stages = &STAGES[..config.oversampling.stages()];
        let top_rate = config.sample_rate * config.oversampling.ratio() as f64;
        let knobs = Self::targets(&params);
        let smoothing =
            if config.smoothing_ms.is_finite() { config.smoothing_ms.clamp(0.0, 1000.0) } else { 20.0 };
        Self {
            config,
            params,
            up: stages.iter().map(|&(m, beta)| Up2::new(m, beta)).collect(),
            down: stages.iter().rev().map(|&(m, beta)| Down2::new(m, beta)).collect(),
            crossover: config.splits().map(|splits| Crossover::new(splits, top_rate)),
            knobs: Ramp::new(knobs, (smoothing * 1e-3 * top_rate).round() as usize),
            inv_drive: [1.0 / knobs[0], 1.0 / knobs[1], 1.0 / knobs[2]],
            align: (delay > 0).then(|| Delay::new(delay, 0.0)),
            latency,
            peaks: [0.0; 3],
        }
    }

    fn targets(p: &TanhParams) -> [f64; 5] {
        let [low, middle, high] = p.band_db.map(|band| db(p.drive_db + band));
        [low, middle, high, p.balance, db(p.output_db)]
    }

    /// What this was made from.
    #[must_use]
    pub fn config(&self) -> TanhConfig {
        self.config
    }

    /// The settings that it is at or on its way to.
    #[must_use]
    pub fn params(&self) -> TanhParams {
        self.params
    }

    /// Changes the settings. They glide there over [`TanhConfig::smoothing_ms`].
    pub fn set_params(&mut self, params: TanhParams) {
        let params = params.sanitized();
        if params == self.params {
            return;
        }
        let knobs = Self::targets(&params);
        if !same(&knobs, &self.knobs.target) {
            self.knobs.send(knobs);
        }
        self.params = params;
    }

    /// Forgets all sound, as after `new`, and puts the settings where they were going.
    pub fn reset(&mut self) {
        self.up.iter_mut().for_each(Up2::reset);
        self.down.iter_mut().for_each(Down2::reset);
        if let Some(crossover) = &mut self.crossover {
            crossover.reset();
        }
        self.knobs.arrive();
        self.inv_drive = [1.0 / self.knobs.now[0], 1.0 / self.knobs.now[1], 1.0 / self.knobs.now[2]];
        if let Some(align) = &mut self.align {
            align.fill(0.0);
        }
        self.peaks = [0.0; 3];
    }

    /// The delay from input to output, in samples.
    #[must_use]
    pub fn latency(&self) -> usize {
        self.latency
    }

    /// The largest value that `tanh` has been given since the last call or `reset`, drive included,
    /// for the low, the middle and the high band. Without bands only the first is used. For a
    /// display of how much of the curve is in use: `tanh` of it is the part.
    pub fn take_peaks(&mut self) -> [f64; 3] {
        std::mem::take(&mut self.peaks)
    }

    /// One sample at the top rate.
    #[inline]
    fn shape(&mut self, x: f64) -> f64 {
        if self.knobs.tick() {
            let [low, middle, high, ..] = self.knobs.now;
            self.inv_drive = [1.0 / low, 1.0 / middle, 1.0 / high];
        }
        let [low, middle, high, balance, output] = self.knobs.now;
        let (dry, wet) = if let Some(crossover) = &mut self.crossover {
            let bands = crossover.process(x);
            let driven = [low * bands[0], middle * bands[1], high * bands[2]];
            self.peaks = std::array::from_fn(|j| self.peaks[j].max(driven[j].abs()));
            let wet: f64 = (0..3).map(|j| driven[j].tanh() * self.inv_drive[j]).sum();
            (bands.iter().sum::<f64>(), wet)
        } else {
            let driven = low * x;
            self.peaks[0] = self.peaks[0].max(driven.abs());
            (x, driven.tanh() * self.inv_drive[0])
        };
        let y = output * (dry + balance * (wet - dry));
        self.align.as_mut().map_or(y, |align| align.push(y))
    }

    /// One sample in, one sample out.
    pub fn process(&mut self, x: f64) -> f64 {
        let (mut now, mut next) = ([0.0; 16], [0.0; 16]);
        now[0] = x;
        let mut n = 1;
        for stage in 0..self.up.len() {
            for i in 0..n {
                [next[2 * i], next[2 * i + 1]] = self.up[stage].process(now[i]);
            }
            n *= 2;
            now = next;
        }
        for v in &mut now[..n] {
            *v = self.shape(*v);
        }
        for stage in 0..self.down.len() {
            n /= 2;
            for i in 0..n {
                now[i] = self.down[stage].process([now[2 * i], now[2 * i + 1]]);
            }
        }
        now[0]
    }

    /// A block in place, of `f32` or `f64` samples.
    pub fn process_block<S: Sample>(&mut self, block: &mut [S]) {
        for x in block {
            *x = S::from_f64(self.process(x.to_f64()));
        }
    }
}
