//! A saturator that cannot alias below 20 kHz.
//!
//! The curve is a polynomial of degree `2M - 1` and runs at `M` times the sample rate, so
//! its highest harmonic of a 24 kHz input still folds above 20 kHz. A polynomial is not
//! bounded, so a look-ahead ceiling turns the level down before a peak would leave the
//! range where the curve is valid. Everything else is linear. `MATH_SPEC.md` has the maths.
//!
//! A [`Config`] is what fixes the latency and the memory: make the saturator from it once,
//! when the host gives the sample rate. [`Params`] are the knobs. They may change before any
//! sample, glide to their new values without a click, and never allocate.
//!
//! ```
//! use polysat::{Config, Params, Saturator};
//!
//! let config = Config::new(48_000.0);
//! assert_eq!(config.latency(), 161); // report it to the host
//! let mut sat = Saturator::new(config, Params { drive_db: 6.0, even: 0.1, ..Params::default() });
//!
//! let mut block = [0.0_f32; 256];
//! for (n, x) in block.iter_mut().enumerate() {
//!     *x = (n as f32 * 0.05).sin();
//! }
//! sat.set_params(Params { drive_db: 12.0, ..sat.params() }); // from the host's automation
//! sat.process_block(&mut block);
//! assert!(block.iter().all(|y| y.is_finite()));
//! ```

/// The examples of the README, as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

mod ceiling;
mod curve;
mod halfband;
mod level;
mod leveller;
mod ring;
pub mod verify_targets;

pub use curve::{Curve, Order};

use ceiling::Ceiling;
use halfband::{Down2, STAGES, Up2};
use level::Follower;
use leveller::Leveller;
use ring::History;
use std::f64::consts::TAU;

/// What is fixed for the life of a [`Saturator`]: everything that sets its latency and its
/// memory. To change any of it, make a new one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// The rate of the samples passed to `process`, in Hz.
    pub sample_rate: f64,
    /// Hardness of the curve and the oversampling that it needs.
    pub order: Order,
    /// Look-ahead of the ceiling, up to 100 ms. A longer one is smoother and adds latency.
    pub lookahead_ms: f64,
    /// How long a change of [`Params`] takes to arrive. 0 changes them at once.
    pub smoothing_ms: f64,
    /// `Some(margin)` puts a leveller in front of the ceiling. It brings a loud sine `margin` dB
    /// below the top of the curve's range, with a gain that does not depend on where the samples
    /// fall, so the ceiling stays at rest and adds no residue (`MATH_SPEC.md`, section 11). 3 dB
    /// suits most sounds. It adds half the look-ahead to the latency. `None` leaves the ceiling
    /// alone.
    pub leveller_db: Option<f64>,
}

/// The lengths that follow from a [`Config`].
struct Layout {
    stages: usize,
    top_rate: f64,
    /// Length of each of the ceiling's four averages, at the top rate.
    box_len: usize,
    /// The ceiling's delay, at the top rate.
    delay: usize,
    /// The leveller's delay, at the top rate. 0 without one.
    ahead: usize,
    latency: usize,
}

impl Config {
    /// Order 7, a look-ahead of 2 ms, and 20 ms for a change of the settings.
    #[must_use]
    pub const fn new(sample_rate: f64) -> Self {
        Self { sample_rate, order: Order::Seven, lookahead_ms: 2.0, smoothing_ms: 20.0, leveller_db: None }
    }

    /// The delay from input to output, in samples, of every saturator made from this.
    ///
    /// # Panics
    ///
    /// If `sample_rate` is not a positive number.
    #[must_use]
    pub fn latency(&self) -> usize {
        self.layout().latency
    }

    /// The highest frequency below which nothing aliases while the ceiling is at rest: 0.425
    /// of the sample rate, where the first filter's pass-band ends. 20.4 kHz at 48 kHz and
    /// 18.7 kHz at 44.1 kHz.
    #[must_use]
    pub fn clean_below_hz(&self) -> f64 {
        0.425 * self.sample_rate
    }

    fn layout(&self) -> Layout {
        assert!(self.sample_rate.is_finite() && self.sample_rate > 0.0, "the sample rate must be positive");
        let stages = self.order.stages();
        let ratio = 1_usize << stages;
        let top_rate = self.sample_rate * ratio as f64;
        // The ceiling's delay is the smallest that covers its averages and makes the delay of
        // the whole chain a whole number of samples.
        let lookahead_ms =
            if self.lookahead_ms.is_finite() { self.lookahead_ms.clamp(0.0, 100.0) } else { 2.0 };
        let box_len = (lookahead_ms * 0.25e-3 * top_rate).round().max(2.0) as usize;
        let fractional = halfband::fractional_delay(stages);
        let ahead = if self.leveller_db.is_some() { Leveller::<1>::delay(box_len) } else { 0 };
        let both = verify_targets::ceiling_delay(4 * box_len - 2 + ahead, fractional, ratio - 1);
        let latency = halfband::base_delay() + (both + fractional) / ratio;
        Layout { stages, top_rate, box_len, delay: both - ahead, ahead, latency }
    }

    /// The length of a change of the settings, in samples at `rate`.
    fn smoothing(&self, rate: f64) -> usize {
        let ms = if self.smoothing_ms.is_finite() { self.smoothing_ms.clamp(0.0, 1000.0) } else { 20.0 };
        (ms * 1e-3 * rate).round() as usize
    }
}

/// The knobs of a [`Saturator`]. All of them may be automated: see [`Saturator::set_params`].
///
/// Levels are relative to the top of the curve's range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Gain into the curve, up to ±120 dB. At 0 dB a full-scale peak just reaches the top of
    /// the range, and above that the ceiling holds it there. The same gain is taken off
    /// behind the curve, so the drive changes the colour and not the level of quiet signals.
    pub drive_db: f64,
    /// Amount of the odd curve, `0.0..=1.0`.
    pub odd: f64,
    /// Even harmonics, `-0.5..=0.5`. The sign is their polarity.
    pub even: f64,
    /// Only what is above this frequency is saturated. 0 saturates everything.
    pub cutoff_hz: f64,
    /// Gain of the saturated band after the curve.
    pub sat_gain_db: f64,
    /// 0 is the dry signal, 1 the saturated one. The dry signal is delayed to match.
    pub balance: f64,
    /// Gain of the output.
    pub output_db: f64,
    /// How quickly the ceiling lets go after a peak.
    pub release_ms: f64,
    /// Gives back the level that the curve and the ceiling take, so that the drive changes the
    /// colour and not the loudness. It follows the sound over 3 s, and a new setting of the drive
    /// is met by calculation, at once.
    pub auto_level: bool,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            drive_db: 0.0,
            odd: 1.0,
            even: 0.0,
            cutoff_hz: 0.0,
            sat_gain_db: 0.0,
            balance: 1.0,
            output_db: 0.0,
            release_ms: 80.0,
            auto_level: false,
        }
    }
}

impl Params {
    /// The same settings with every value inside its range. A value that is not a number
    /// becomes the default. Every setter does this itself.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let d = Self::default();
        let or = |x: f64, default: f64| if x.is_nan() { default } else { x };
        Self {
            drive_db: or(self.drive_db, d.drive_db).clamp(-120.0, 120.0),
            odd: or(self.odd, d.odd).clamp(0.0, 1.0),
            even: or(self.even, d.even).clamp(-0.5, 0.5),
            cutoff_hz: or(self.cutoff_hz, d.cutoff_hz).max(0.0),
            sat_gain_db: or(self.sat_gain_db, d.sat_gain_db).min(120.0),
            balance: or(self.balance, d.balance).clamp(0.0, 1.0),
            output_db: or(self.output_db, d.output_db).min(120.0),
            release_ms: or(self.release_ms, d.release_ms).max(0.0),
            auto_level: self.auto_level,
        }
    }
}

fn db(x: f64) -> f64 {
    10f64.powf(x / 20.0)
}

fn same(a: &[f64], b: &[f64]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

/// Below this a recursive state counts as zero, so that silence does not leave numbers behind
/// that are slow to compute with.
const TINY: f64 = 1e-100;

/// Values that move in straight lines to where they were last sent.
#[derive(Clone, Debug)]
struct Ramp<const N: usize> {
    now: [f64; N],
    step: [f64; N],
    target: [f64; N],
    left: usize,
    len: usize,
}

impl<const N: usize> Ramp<N> {
    fn new(values: [f64; N], len: usize) -> Self {
        Self { now: values, step: [0.0; N], target: values, left: 0, len }
    }

    fn send(&mut self, target: [f64; N]) {
        self.target = target;
        self.left = self.len;
        if self.len == 0 {
            self.now = target;
        } else {
            self.step = std::array::from_fn(|i| (target[i] - self.now[i]) / self.len as f64);
        }
    }

    fn arrive(&mut self) {
        self.now = self.target;
        self.left = 0;
    }

    /// One sample further. Says whether anything moved.
    #[inline]
    fn tick(&mut self) -> bool {
        if self.left == 0 {
            return false;
        }
        self.left -= 1;
        if self.left == 0 {
            self.now = self.target;
        } else {
            for (now, step) in self.now.iter_mut().zip(&self.step) {
                *now += step;
            }
        }
        true
    }
}

/// What runs at the top rate, for `C` channels that share one gain of the ceiling.
#[derive(Clone, Debug)]
struct Core<const C: usize> {
    /// What moves at the top rate: the drive, the bias, `odd`, the gain behind the curve, the
    /// coefficient of the crossover and how much of the make-up gain is used.
    knobs: Ramp<6>,
    /// Whether there is a crossover. Without one the low band drains away.
    split: bool,
    low: [f64; C],
    drain: f64,
    low_delay: History<[f64; C]>,
    inv_drive: f64,
    /// The top of the curve's range at the previous sample.
    range: f64,
    leveller: Option<Leveller<C>>,
    /// `1 / drive` and the bias, delayed as the leveller delays the audio.
    early: Option<History<[f64; 2]>>,
    /// The leveller's gain, delayed as the ceiling delays the audio.
    levelled: Option<History<f64>>,
    ceiling: Ceiling<C>,
    /// `1 / drive` and the bias, delayed as the ceiling delays the audio. A sample then meets
    /// the gain and the curve that it was measured for.
    late: History<[f64; 2]>,
    curve: Curve,
    dc: [f64; C],
    dc_rate: f64,
    follower: Follower,
    peak: f64,
    min_gain: f64,
}

impl<const C: usize> Core<C> {
    fn shape(&mut self, x: [f64; C]) -> [f64; C] {
        let moved = self.knobs.tick();
        let [drive, bias, odd, sat_gain, split, make_up] = self.knobs.now;
        if moved {
            self.inv_drive = 1.0 / drive;
        }

        for (low, x) in self.low.iter_mut().zip(x) {
            if self.split {
                *low += split * (x - *low);
            } else {
                *low -= self.drain * *low;
            }
            if low.abs() < TINY {
                *low = 0.0;
            }
        }

        let high = std::array::from_fn(|c| drive * (x[c] - self.low[c]));
        // The leveller, if there is one, brings the signal into range before the ceiling.
        let (level_gain, high) = match &mut self.leveller {
            Some(leveller) => {
                let (gain, late) = leveller.process(high, 1.0 - bias.abs());
                (gain, late.map(|x| gain * x))
            }
            None => (1.0, high),
        };
        let [inv_now, bias] = match &mut self.early {
            Some(early) => early.push([self.inv_drive, bias]),
            None => [self.inv_drive, bias],
        };
        let (gain, delayed) = self.ceiling.process(high, self.range);
        self.range = 1.0 - bias.abs();
        let [inv_drive, bias] = self.late.push([inv_now, bias]);
        let level_gain = self.levelled.as_mut().map_or(1.0, |levelled| levelled.push(level_gain));
        self.min_gain = self.min_gain.min(gain * level_gain);

        self.curve.set(odd, bias);
        let mut sat = delayed.map(|x| {
            let u = gain * x;
            self.peak = self.peak.max(u.abs() + bias.abs());
            self.curve.eval(u) * inv_drive
        });
        // A shifted curve makes DC. A 5 Hz high-pass takes it out, and drains when not needed.
        for (sat, dc) in sat.iter_mut().zip(&mut self.dc) {
            if bias != 0.0 || *dc != 0.0 {
                let before = *dc;
                *dc += self.dc_rate * (if bias == 0.0 { 0.0 } else { *sat } - before);
                if dc.abs() < TINY {
                    *dc = 0.0;
                }
                *sat -= before;
            }
        }

        let mut gain = sat_gain;
        if make_up != 0.0 || self.knobs.left > 0 {
            let power = |frame: [f64; C]| frame.iter().map(|x| x * x).sum::<f64>() / C as f64;
            let before = inv_drive / level_gain;
            let found = self.follower.process(power(delayed.map(|x| x * before)), power(sat));
            gain *= 1.0 + make_up * (found - 1.0);
        }
        let low = self.low_delay.push(self.low);
        std::array::from_fn(|c| low[c] + sat[c] * gain)
    }

    fn send(&mut self, order: Order, target: [f64; 6]) {
        let [drive, bias, odd, .., make_up] = self.knobs.target;
        if make_up == 0.0 && self.knobs.left == 0 {
            self.follower.reset();
        }
        let to = [target[0], target[1], target[2]];
        let from = [drive, bias, odd];
        if !same(&from, &to) {
            let factor = level::change(order, [from, to], self.follower.peak());
            self.follower.expect(factor, self.knobs.len);
        }
        self.knobs.send(target);
    }

    fn reset(&mut self) {
        self.knobs.arrive();
        let [drive, bias, ..] = self.knobs.now;
        self.inv_drive = 1.0 / drive;
        self.range = 1.0 - bias.abs();
        self.low = [0.0; C];
        self.low_delay.fill([0.0; C]);
        if let Some(leveller) = &mut self.leveller {
            leveller.reset();
        }
        if let Some(early) = &mut self.early {
            early.fill([self.inv_drive, bias]);
        }
        if let Some(levelled) = &mut self.levelled {
            levelled.fill(1.0);
        }
        self.ceiling.reset();
        self.late.fill([self.inv_drive, bias]);
        self.dc = [0.0; C];
        self.follower.reset();
        self.peak = 0.0;
        self.min_gain = 1.0;
    }
}

/// A sample of the host: `f32` or `f64`. The saturator computes in `f64` either way.
pub trait Sample: Copy + sealed::Sealed {
    /// The sample as an `f64`.
    fn to_f64(self) -> f64;
    /// The nearest sample to `x`.
    fn from_f64(x: f64) -> Self;
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for f32 {}
    impl Sealed for f64 {}
}

impl Sample for f32 {
    fn to_f64(self) -> f64 {
        f64::from(self)
    }
    fn from_f64(x: f64) -> Self {
        x as f32
    }
}

impl Sample for f64 {
    fn to_f64(self) -> f64 {
        self
    }
    fn from_f64(x: f64) -> Self {
        x
    }
}

/// `C` channels with the same settings and one gain of the ceiling, from the sample rate to the
/// top rate and back.
#[derive(Clone, Debug)]
struct Chain<const C: usize> {
    config: Config,
    params: Params,
    top_rate: f64,
    up: Vec<[Up2; C]>,
    down: Vec<[Down2; C]>,
    core: Core<C>,
    dry: History<[f64; C]>,
    /// The balance and the gain of the output.
    mix: Ramp<2>,
    latency: usize,
}

impl<const C: usize> Chain<C> {
    fn new(config: Config, params: Params) -> Self {
        let Layout { stages, top_rate, box_len, delay, ahead, latency } = config.layout();
        let margin = config.leveller_db.map(|db| if db.is_finite() { db.clamp(0.0, 24.0) } else { 3.0 });
        let params = params.sanitized();
        let (knobs, split, mix) = Self::targets(&params, top_rate);
        let [drive, bias, odd, ..] = knobs;
        let stages = &STAGES[..stages];
        Self {
            config,
            params,
            top_rate,
            up: stages.iter().map(|&(m, beta)| std::array::from_fn(|_| Up2::new(m, beta))).collect(),
            down: stages
                .iter()
                .rev()
                .map(|&(m, beta)| std::array::from_fn(|_| Down2::new(m, beta)))
                .collect(),
            core: Core {
                knobs: Ramp::new(knobs, config.smoothing(top_rate)),
                split,
                low: [0.0; C],
                drain: 1.0 - (-TAU * 20.0 / top_rate).exp(),
                low_delay: History::new(delay + ahead, [0.0; C]),
                inv_drive: 1.0 / drive,
                range: 1.0 - bias.abs(),
                leveller: margin.map(|db| Leveller::new(box_len, db)),
                early: margin.map(|_| History::new(ahead, [1.0 / drive, bias])),
                levelled: margin.map(|_| History::new(delay, 1.0)),
                ceiling: Ceiling::new(box_len, delay, params.release_ms * 1e-3 * top_rate),
                late: History::new(delay, [1.0 / drive, bias]),
                curve: Curve::new(config.order, odd, bias),
                dc: [0.0; C],
                dc_rate: TAU * 5.0 / top_rate,
                follower: Follower::new(top_rate),
                peak: 0.0,
                min_gain: 1.0,
            },
            dry: History::new(latency, [0.0; C]),
            mix: Ramp::new(mix, config.smoothing(config.sample_rate)),
            latency,
        }
    }

    /// Where the settings put what moves at the top rate, whether there is a crossover, and
    /// what moves at the sample rate.
    fn targets(p: &Params, top_rate: f64) -> ([f64; 6], bool, [f64; 2]) {
        let split = p.cutoff_hz > 0.0;
        let pole = if split { 1.0 - (-TAU * p.cutoff_hz / top_rate).exp() } else { 0.0 };
        let make_up = f64::from(u8::from(p.auto_level));
        let knobs = [db(p.drive_db), p.even, p.odd, db(p.sat_gain_db), pole, make_up];
        (knobs, split, [p.balance, db(p.output_db)])
    }

    fn set_params(&mut self, params: Params) {
        let params = params.sanitized();
        if params == self.params {
            return;
        }
        let (knobs, split, mix) = Self::targets(&params, self.top_rate);
        if params.release_ms.to_bits() != self.params.release_ms.to_bits() {
            self.core.ceiling.set_release(params.release_ms * 1e-3 * self.top_rate);
        }
        if !same(&knobs, &self.core.knobs.target) {
            self.core.send(self.config.order, knobs);
        }
        self.core.split = split;
        if !same(&mix, &self.mix.target) {
            self.mix.send(mix);
        }
        self.params = params;
    }

    fn reset(&mut self) {
        self.up.iter_mut().flatten().for_each(Up2::reset);
        self.down.iter_mut().flatten().for_each(Down2::reset);
        self.core.reset();
        self.dry.fill([0.0; C]);
        self.mix.arrive();
    }

    fn ceiling_db(&self) -> f64 {
        20.0 * self.core.min_gain.log10()
    }

    fn take_ceiling_db(&mut self) -> f64 {
        let db = self.ceiling_db();
        self.core.min_gain = 1.0;
        db
    }

    fn make_up_db(&self) -> f64 {
        let amount = self.core.knobs.now[5];
        20.0 * (1.0 + amount * (self.core.follower.gain() - 1.0)).log10()
    }

    fn process(&mut self, x: [f64; C]) -> [f64; C] {
        let wet = Self::stage(&mut self.up, &mut self.down, &mut self.core, x);
        let dry = self.dry.push(x);
        self.mix.tick();
        let [balance, output] = self.mix.now;
        std::array::from_fn(|c| output * (dry[c] + balance * (wet[c] - dry[c])))
    }

    fn stage(up: &mut [[Up2; C]], down: &mut [[Down2; C]], core: &mut Core<C>, x: [f64; C]) -> [f64; C] {
        let Some((first, rest_up)) = up.split_first_mut() else { return core.shape(x) };
        let (last, rest_down) = down.split_last_mut().expect("one decimator for each interpolator");
        let doubled: [[f64; 2]; C] = std::array::from_fn(|c| first[c].process(x[c]));
        let [even, odd] = [0, 1].map(|n| Self::stage(rest_up, rest_down, core, doubled.map(|pair| pair[n])));
        std::array::from_fn(|c| last[c].process([even[c], odd[c]]))
    }
}

/// The methods that a saturator of one channel and one of two have in common.
macro_rules! chain_methods {
    () => {
        /// Makes everything that will ever be needed. This is the only place that allocates.
        ///
        /// # Panics
        ///
        /// If `config.sample_rate` is not a positive number.
        #[must_use]
        pub fn new(config: Config, params: Params) -> Self {
            Self(Chain::new(config, params))
        }

        /// What this was made from.
        #[must_use]
        pub fn config(&self) -> Config {
            self.0.config
        }

        /// The settings that it is at or on its way to.
        #[must_use]
        pub fn params(&self) -> Params {
            self.0.params
        }

        /// Changes the settings. They glide there over [`Config::smoothing_ms`], so this may be
        /// called before every block with the host's automation. Settings that are already in
        /// force cost a comparison, and a new drive, `odd` or `even` about a microsecond.
        ///
        /// The latency does not change, and neither does the promise of the ceiling: a sample
        /// meets the drive and the curve that it was measured for.
        pub fn set_params(&mut self, params: Params) {
            self.0.set_params(params);
        }

        /// Forgets all sound, as after `new`, and puts the settings where they were going. For a
        /// host's reset, or before a voice is used for another note.
        pub fn reset(&mut self) {
            self.0.reset();
        }

        /// The delay from input to output, in samples.
        #[must_use]
        pub fn latency(&self) -> usize {
            self.0.latency
        }

        /// The largest value that the curve has been given since the last `reset`, as a part of
        /// what it can take. It never exceeds 1.
        #[must_use]
        pub fn peak(&self) -> f64 {
            self.0.core.peak
        }

        /// The lowest gain that the ceiling has applied since the last `reset` or
        /// [`take_ceiling_db`](Self::take_ceiling_db), in dB. 0 means that it has not moved.
        #[must_use]
        pub fn ceiling_db(&self) -> f64 {
            self.0.ceiling_db()
        }

        /// [`ceiling_db`](Self::ceiling_db), and starts measuring afresh. For a meter: call it once
        /// per block or per frame of the display.
        pub fn take_ceiling_db(&mut self) -> f64 {
            self.0.take_ceiling_db()
        }

        /// The gain that [`Params::auto_level`] applies now, in dB.
        #[must_use]
        pub fn make_up_db(&self) -> f64 {
            self.0.make_up_db()
        }
    };
}

/// One channel.
///
/// Making one allocates. Nothing else does: `process`, `process_block`, `set_params` and
/// `reset` are safe on the audio thread.
#[derive(Clone, Debug)]
pub struct Saturator(Chain<1>);

impl Saturator {
    chain_methods!();

    /// One sample in, one sample out.
    pub fn process(&mut self, x: f64) -> f64 {
        let [y] = self.0.process([x]);
        y
    }

    /// A block in place, of `f32` or `f64` samples.
    pub fn process_block<S: Sample>(&mut self, block: &mut [S]) {
        for x in block {
            *x = S::from_f64(self.process(x.to_f64()));
        }
    }
}

/// Left and right with the same settings.
///
/// The ceiling and the make-up gain are the same for both, so a loud side does not move the
/// stereo image.
#[derive(Clone, Debug)]
pub struct Stereo(Chain<2>);

impl Stereo {
    chain_methods!();

    /// One frame in, one frame out.
    pub fn process(&mut self, frame: [f64; 2]) -> [f64; 2] {
        self.0.process(frame)
    }

    /// A block in place. The two slices are a host's channels and have the same length.
    pub fn process_block<S: Sample>(&mut self, left: &mut [S], right: &mut [S]) {
        debug_assert_eq!(left.len(), right.len(), "the channels of a block have the same length");
        for (l, r) in left.iter_mut().zip(right) {
            let [a, b] = self.process([l.to_f64(), r.to_f64()]);
            (*l, *r) = (S::from_f64(a), S::from_f64(b));
        }
    }
}

/// Two channels, saturated as mid and side with settings of their own.
#[derive(Clone, Debug)]
pub struct MidSide {
    mid: Saturator,
    side: Saturator,
}

impl MidSide {
    /// # Panics
    ///
    /// If `config.sample_rate` is not a positive number.
    #[must_use]
    pub fn new(config: Config, mid: Params, side: Params) -> Self {
        Self { mid: Saturator::new(config, mid), side: Saturator::new(config, side) }
    }

    /// See [`Saturator::set_params`].
    pub fn set_params(&mut self, mid: Params, side: Params) {
        self.mid.set_params(mid);
        self.side.set_params(side);
    }

    /// See [`Saturator::reset`].
    pub fn reset(&mut self) {
        self.mid.reset();
        self.side.reset();
    }

    /// The delay from input to output, in samples.
    #[must_use]
    pub fn latency(&self) -> usize {
        self.mid.latency()
    }

    /// The saturators of the mid and of the side, for their meters.
    #[must_use]
    pub fn channels(&mut self) -> [&mut Saturator; 2] {
        [&mut self.mid, &mut self.side]
    }

    /// One frame in, one frame out.
    pub fn process(&mut self, [left, right]: [f64; 2]) -> [f64; 2] {
        let mid = self.mid.process(0.5 * (left + right));
        let side = self.side.process(0.5 * (left - right));
        [mid + side, mid - side]
    }

    /// A block in place. The two slices are a host's channels and have the same length.
    pub fn process_block<S: Sample>(&mut self, left: &mut [S], right: &mut [S]) {
        debug_assert_eq!(left.len(), right.len(), "the channels of a block have the same length");
        for (l, r) in left.iter_mut().zip(right) {
            let [a, b] = self.process([l.to_f64(), r.to_f64()]);
            (*l, *r) = (S::from_f64(a), S::from_f64(b));
        }
    }
}
