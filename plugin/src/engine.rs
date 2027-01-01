//! The library's saturators behind the plugin's parameters, and the change from one to another
//! while the sound runs.

use nice_plug::prelude::Enum;
use polysat::tanh::{Oversampling, TanhConfig, TanhParams, TanhSaturator};
use polysat::{Config, MidSide, Order, Params, Stereo};
use serde::{Deserialize, Serialize};

use crate::spec::{
    BALANCE, CUTOFF, DRIVE, EVEN, HIGH, KNOBS, LOW, MARGIN, MID, ODD, OUTPUT, SAT_GAIN, SPLIT_HIGH,
    SPLIT_LOW, VOICE, WINDOW,
};

pub type Frame = [f32; 2];

/// How long a new setting takes to arrive.
const SMOOTHING_MS: f64 = 10.0;
/// How long a new saturator runs unheard, so that its leveller and its make-up gain have settled,
/// and the crossfade to it.
const WARM_UP_S: f64 = 0.06;
const FADE_S: f64 = 0.02;
/// What a meter loses from one report to the next.
const PEAK_FALL: f32 = 0.9;
const GAIN_FALL: f32 = 0.85;
/// The leveller's reduction that counts as all the way, for the others on XMOD.
const DEEPEST_DB: f32 = -48.0;
/// How fast the amplitude that XMOD sends falls, in 1/s.
const AMP_RELEASE: f32 = 12.0;

/// The peak of a sound for which AUTO LEVEL keeps the level through `tanh`: -6 dB.
pub const REFERENCE: f64 = 0.5;

/// The library's three saturators.
#[derive(Enum, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A polynomial behind a leveller.
    #[default]
    #[id = "polynomial"]
    #[name = "POLYNOMIAL"]
    Polynomial,
    #[id = "tanh"]
    #[name = "TANH"]
    Tanh,
    /// `tanh` on each of three bands.
    #[id = "tanh_bands"]
    #[name = "TANH 3-BAND"]
    Bands,
}

impl Kind {
    /// The knobs that it has, in their places between DRIVE and BALANCE.
    #[must_use]
    pub const fn own(self) -> &'static [usize] {
        match self {
            Self::Polynomial => &[ODD, EVEN, CUTOFF, SAT_GAIN],
            Self::Tanh => &[],
            Self::Bands => &[LOW, MID, HIGH],
        }
    }
}

/// How many times the sample rate `tanh` runs at.
#[derive(Enum, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rate {
    #[id = "2x"]
    #[name = "2x"]
    #[serde(rename = "2x")]
    X2,
    #[id = "4x"]
    #[name = "4x"]
    #[serde(rename = "4x")]
    X4,
    #[default]
    #[id = "8x"]
    #[name = "8x"]
    #[serde(rename = "8x")]
    X8,
    #[id = "16x"]
    #[name = "16x"]
    #[serde(rename = "16x")]
    X16,
}

impl Rate {
    #[must_use]
    pub const fn oversampling(self) -> Oversampling {
        match self {
            Self::X2 => Oversampling::X2,
            Self::X4 => Oversampling::X4,
            Self::X8 => Oversampling::X8,
            Self::X16 => Oversampling::X16,
        }
    }
}

/// The hardness of the curve.
#[derive(Enum, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hardness {
    #[id = "3"]
    #[name = "3"]
    Three,
    #[default]
    #[id = "7"]
    #[name = "7"]
    Seven,
    #[id = "15"]
    #[name = "15"]
    Fifteen,
}

impl Hardness {
    #[must_use]
    pub const fn order(self) -> Order {
        match self {
            Self::Three => Order::Three,
            Self::Seven => Order::Seven,
            Self::Fifteen => Order::Fifteen,
        }
    }
}

/// What the two channels are.
#[derive(Enum, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channels {
    /// The same settings, and one leveller.
    #[default]
    #[id = "stereo"]
    #[name = "STEREO"]
    Stereo,
    /// Settings of their own for the mid and the side.
    #[id = "mid_side"]
    #[name = "MID/SIDE"]
    MidSide,
}

/// What a saturator is made for. A change takes a new one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup {
    pub sample_rate: f32,
    pub kind: Kind,
    pub channels: Channels,
    pub hardness: Hardness,
    pub rate: Rate,
    /// Normalised, as [`WINDOW`] and [`MARGIN`] have them.
    pub window: f32,
    pub margin: f32,
    /// As [`SPLIT_LOW`] and [`SPLIT_HIGH`] have them.
    pub splits: [f32; 2],
}

impl Setup {
    #[must_use]
    pub fn config(&self) -> Config {
        Config {
            order: self.hardness.order(),
            window_ms: WINDOW.map.value(self.window).into(),
            margin_db: MARGIN.map.value(self.margin).into(),
            smoothing_ms: SMOOTHING_MS,
            ..Config::new(self.sample_rate.into())
        }
    }

    #[must_use]
    pub fn latency(&self) -> u32 {
        match self.kind {
            Kind::Polynomial => self.config().latency() as u32,
            Kind::Tanh | Kind::Bands => self.tanh().latency() as u32,
        }
    }

    /// For `tanh`, with bands or without.
    #[must_use]
    pub fn tanh(&self) -> TanhConfig {
        let [low, high] = self.splits;
        let splits = [SPLIT_LOW.map.value(low).into(), SPLIT_HIGH.map.value(high).into()];
        TanhConfig {
            oversampling: self.rate.oversampling(),
            splits_hz: (self.kind == Kind::Bands).then_some(splits),
            smoothing_ms: SMOOTHING_MS,
            ..TanhConfig::new(self.sample_rate.into())
        }
    }
}

/// What may change in every block. Knobs are normalised.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Live {
    /// The mid's, or those of both channels, and the side's.
    pub voices: [[f32; KNOBS]; 2],
    pub output: f32,
    pub auto_level: bool,
    /// Passes the sound through, as late as ever.
    pub bypass: bool,
}

impl Live {
    fn params(&self, voice: usize) -> Params {
        let k = self.voices[voice];
        let value = |i: usize| f64::from(VOICE[i].map.value(k[i]));
        Params {
            drive_db: value(DRIVE),
            odd: value(ODD) / 100.0,
            even: value(EVEN) / 100.0,
            cutoff_hz: value(CUTOFF),
            sat_gain_db: value(SAT_GAIN),
            balance: if self.bypass { 0.0 } else { value(BALANCE) / 100.0 },
            output_db: if self.bypass { 0.0 } else { OUTPUT.map.value(self.output).into() },
            auto_level: self.auto_level,
        }
    }

    /// The drives of `tanh` as gains: of everything, or of the three bands.
    #[must_use]
    pub fn drives(&self, voice: usize, kind: Kind) -> [f64; 3] {
        let value = |i: usize| f64::from(VOICE[i].map.value(self.voices[voice][i]));
        let band = |i: usize| if kind == Kind::Bands { value(i) } else { 0.0 };
        [LOW, MID, HIGH].map(|i| gain(value(DRIVE) + band(i)))
    }

    /// What AUTO LEVEL adds behind `tanh`, in dB: as much as a sound that peaks at -6 dB loses. With
    /// bands, that sound is spread evenly over them.
    #[must_use]
    pub fn tanh_make_up_db(&self, voice: usize, kind: Kind) -> f64 {
        let wet =
            self.drives(voice, kind).map(|d| (d * REFERENCE).tanh() / (d * REFERENCE)).iter().sum::<f64>();
        let balance = f64::from(VOICE[BALANCE].map.value(self.voices[voice][BALANCE])) / 100.0;
        if self.auto_level { -decibels(1.0 + balance * (wet / 3.0 - 1.0)) } else { 0.0 }
    }

    fn tanh(&self, voice: usize, kind: Kind) -> TanhParams {
        let value = |i: usize| f64::from(VOICE[i].map.value(self.voices[voice][i]));
        TanhParams {
            drive_db: value(DRIVE),
            band_db: [LOW, MID, HIGH].map(value),
            balance: value(BALANCE) / 100.0,
            output_db: f64::from(OUTPUT.map.value(self.output)) + self.tanh_make_up_db(voice, kind),
        }
        .sanitized()
    }

    /// With what others add to the knobs.
    #[must_use]
    pub fn moved(mut self, by: &Offsets) -> Self {
        // Exactly the same where nothing is added.
        let plus = |v: &mut f32, offset: f32| {
            if offset != 0.0 && offset.is_finite() {
                *v = (*v + offset).clamp(0.0, 1.0);
            }
        };
        for (v, offset) in self.voices.iter_mut().flatten().zip(by.voices.iter().flatten()) {
            plus(v, *offset);
        }
        plus(&mut self.output, by.output);
        self
    }
}

/// What others add to the normalised knobs during a block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Offsets {
    pub voices: [[f32; KNOBS]; 2],
    pub output: f32,
}

fn gain(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn decibels(gain: f64) -> f64 {
    20.0 * gain.max(1e-12).log10()
}

/// `tanh` for two channels, or for the mid and the side.
struct Pair {
    kind: Kind,
    is_split: bool,
    voices: [TanhSaturator; 2],
    /// The input, as late as the output, for BYPASS: the crossover turns the phase of its own dry sound.
    late: Vec<[f64; 2]>,
    at: usize,
    /// How much of that is heard, and how fast it changes.
    bypass: f64,
    step: f64,
    /// For the meters.
    drives: [[f64; 3]; 2],
    make_up: [f64; 2],
    is_bypassed: bool,
}

impl Pair {
    fn new(setup: &Setup, live: &Live) -> Self {
        let config = setup.tanh();
        let second = usize::from(setup.channels == Channels::MidSide);
        let mut pair = Self {
            kind: setup.kind,
            is_split: second == 1,
            voices: [0, second].map(|v| TanhSaturator::new(config, live.tanh(v, setup.kind))),
            late: vec![[0.0; 2]; config.latency()],
            at: 0,
            bypass: f64::from(u8::from(live.bypass)),
            step: 1e3 / (SMOOTHING_MS * config.sample_rate),
            drives: [[1.0; 3]; 2],
            make_up: [0.0; 2],
            is_bypassed: false,
        };
        pair.set(live);
        pair
    }

    fn set(&mut self, live: &Live) {
        self.is_bypassed = live.bypass;
        for (i, saturator) in self.voices.iter_mut().enumerate() {
            let voice = if self.is_split { i } else { 0 };
            saturator.set_params(live.tanh(voice, self.kind));
            self.drives[i] = live.drives(voice, self.kind);
            self.make_up[i] = live.tanh_make_up_db(voice, self.kind);
        }
    }

    fn reset(&mut self) {
        self.voices.iter_mut().for_each(TanhSaturator::reset);
        self.late.fill([0.0; 2]);
    }

    #[inline]
    fn process(&mut self, x: [f64; 2]) -> [f64; 2] {
        let v = if self.is_split { [f64::midpoint(x[0], x[1]), 0.5 * (x[0] - x[1])] } else { x };
        let [a, b] = [self.voices[0].process(v[0]), self.voices[1].process(v[1])];
        let y = if self.is_split { [a + b, a - b] } else { [a, b] };
        let dry = std::mem::replace(&mut self.late[self.at], x);
        self.at = if self.at + 1 == self.late.len() { 0 } else { self.at + 1 };
        let to = if self.is_bypassed { self.step } else { -self.step };
        self.bypass = (self.bypass + to).clamp(0.0, 1.0);
        [0, 1].map(|c| y[c] + self.bypass * (dry[c] - y[c]))
    }

    fn work(&mut self) -> Work {
        let mut driven = self.voices.each_mut().map(TanhSaturator::take_peaks);
        if !self.is_split {
            driven = [std::array::from_fn(|b| driven[0][b].max(driven[1][b])); 2];
        }
        // That of the band that is driven hardest.
        let most = driven.map(|d| d.into_iter().fold(0.0, f64::max));
        let taken = most.map(|d| if d > 1e-6 { decibels(d.tanh() / d) } else { 0.0 });
        Work {
            used: most.map(|d| d.tanh() as f32),
            reach: [0, 1].map(|v| std::array::from_fn(|b| (driven[v][b] / self.drives[v][b]) as f32)),
            levelling: taken.map(|v| v as f32),
            make_up: self.make_up.map(|v| v as f32),
        }
    }
}

#[allow(clippy::large_enum_variant, reason = "there is one, in a box")]
enum Chain {
    Stereo(Stereo),
    MidSide(MidSide),
    Tanh(Pair),
}

/// A saturator and what it was made for.
pub struct Engine {
    setup: Setup,
    latency: u32,
    chain: Chain,
}

/// What the curve did since the last look, for the two voices.
struct Work {
    /// How much of the curve was in use.
    used: [f32; 2],
    /// As in [`Telemetry`].
    reach: [[f32; 3]; 2],
    /// The lowest gain of the leveller, or of `tanh` at the peaks.
    levelling: [f32; 2],
    make_up: [f32; 2],
}

impl Engine {
    /// Allocates, so not on the audio thread.
    #[must_use]
    pub fn new(setup: Setup, live: &Live) -> Self {
        let config = setup.config();
        let chain = match (setup.kind, setup.channels) {
            (Kind::Tanh | Kind::Bands, _) => Chain::Tanh(Pair::new(&setup, live)),
            (Kind::Polynomial, Channels::Stereo) => Chain::Stereo(Stereo::new(config, live.params(0))),
            (Kind::Polynomial, Channels::MidSide) => {
                Chain::MidSide(MidSide::new(config, live.params(0), live.params(1)))
            }
        };
        Self { setup, latency: setup.latency(), chain }
    }

    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    fn set(&mut self, live: &Live) {
        match &mut self.chain {
            Chain::Stereo(s) => s.set_params(live.params(0)),
            Chain::MidSide(s) => s.set_params(live.params(0), live.params(1)),
            Chain::Tanh(s) => s.set(live),
        }
    }

    fn reset(&mut self) {
        match &mut self.chain {
            Chain::Stereo(s) => s.reset(),
            Chain::MidSide(s) => s.reset(),
            Chain::Tanh(s) => s.reset(),
        }
    }

    #[inline]
    fn process(&mut self, x: [f64; 2]) -> [f64; 2] {
        match &mut self.chain {
            Chain::Stereo(s) => s.process(x),
            Chain::MidSide(s) => s.process(x),
            Chain::Tanh(s) => s.process(x),
        }
    }

    fn work(&mut self) -> Work {
        let (used, levelling, make_up) = match &mut self.chain {
            Chain::Stereo(s) => ([s.take_peak(); 2], [s.take_levelling_db(); 2], [s.make_up_db(); 2]),
            Chain::MidSide(s) => {
                let [m, s] = s.channels();
                (
                    [m.take_peak(), s.take_peak()],
                    [m.take_levelling_db(), s.take_levelling_db()],
                    [m.make_up_db(), s.make_up_db()],
                )
            }
            Chain::Tanh(s) => return s.work(),
        };
        let narrow = |v: [f64; 2]| v.map(|v| v as f32);
        let used = narrow(used);
        Work { used, reach: used.map(|v| [v; 3]), levelling: narrow(levelling), make_up: narrow(make_up) }
    }
}

/// What the editor shows. Peaks are linear and fall slowly.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Telemetry {
    pub input: [f32; 2],
    pub output: [f32; 2],
    /// How much of the curve is in use, for the two voices.
    pub used: [f32; 2],
    /// How far the sound reaches on the curve as the editor draws it, for the three bands of the two
    /// voices: as [`used`](Self::used) for the polynomial, and the peak before the drive for `tanh`.
    pub reach: [[f32; 3]; 2],
    pub levelling_db: [f32; 2],
    pub make_up_db: [f32; 2],
    /// The knobs with what XMOD adds.
    pub live: Live,
}

/// What others hear of the work, each from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    pub amp: f32,
    pub levelling: f32,
    pub used: f32,
}

/// The saturator that plays, and the next one on its way.
pub struct Processor {
    playing: Box<Engine>,
    /// The new one and for how many frames it has run.
    coming: Option<(Box<Engine>, usize)>,
    /// The old one, for another thread to free.
    spent: Option<Box<Engine>>,
    warm_up: usize,
    fade: usize,
    telemetry: Telemetry,
    heard: Heard,
}

impl Processor {
    /// Allocates, so not on the audio thread.
    #[must_use]
    pub fn new(engine: Box<Engine>) -> Self {
        let rate = f64::from(engine.setup.sample_rate);
        Self {
            playing: engine,
            coming: None,
            spent: None,
            warm_up: (WARM_UP_S * rate) as usize,
            fade: ((FADE_S * rate) as usize).max(1),
            telemetry: Telemetry::default(),
            heard: Heard::default(),
        }
    }

    /// The delay of what is heard. During a crossfade it is already that of the new one.
    #[must_use]
    pub fn latency(&self) -> u32 {
        match &self.coming {
            Some((engine, at)) if *at >= self.warm_up => engine.latency,
            _ => self.playing.latency,
        }
    }

    /// Whether another saturator may come.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.coming.is_none() && self.spent.is_none()
    }

    /// Goes over to `engine`. Only when [settled](Self::is_settled).
    pub fn change(&mut self, mut engine: Box<Engine>, live: &Live) {
        engine.set(live);
        engine.reset();
        self.coming = Some((engine, 0));
    }

    /// The one that was replaced.
    pub fn take_spent(&mut self) -> Option<Box<Engine>> {
        self.spent.take()
    }

    /// Forgets all sound. A change on its way is done at once.
    pub fn reset(&mut self) {
        if let Some((engine, _)) = self.coming.take() {
            self.spent = Some(std::mem::replace(&mut self.playing, engine));
        }
        self.playing.reset();
        (self.telemetry, self.heard) = Default::default();
    }

    /// A block: at most a few milliseconds, because the knobs are read once. The slices have the
    /// same length.
    pub fn process(&mut self, live: &Live, input: &[Frame], out: &mut [Frame]) {
        debug_assert_eq!(input.len(), out.len(), "the input is as long as the output");
        self.playing.set(live);
        for (x, y) in input.iter().zip(&mut *out) {
            *y = self.playing.process(x.map(f64::from)).map(|v| v as f32);
        }
        if let Some((mut engine, mut at)) = self.coming.take() {
            engine.set(live);
            for (x, y) in input.iter().zip(&mut *out) {
                let new = engine.process(x.map(f64::from));
                let share = at.saturating_sub(self.warm_up) as f32 / self.fade as f32;
                let share = share.min(1.0);
                for (y, new) in y.iter_mut().zip(new) {
                    *y += share * (new as f32 - *y);
                }
                at += 1;
            }
            if at >= self.warm_up + self.fade {
                self.spent = Some(std::mem::replace(&mut self.playing, engine));
            } else {
                self.coming = Some((engine, at));
            }
        }
        self.measure(live, input, out);
    }

    fn measure(&mut self, live: &Live, input: &[Frame], out: &[Frame]) {
        let peaks = |frames: &[Frame]| {
            frames.iter().fold([0.0_f32; 2], |m, x| [m[0].max(x[0].abs()), m[1].max(x[1].abs())])
        };
        let work = self.playing.work();
        let t = &mut self.telemetry;
        let raise = |to: &mut [f32], by: &[f32]| {
            to.iter_mut().zip(by).for_each(|(to, by)| *to = to.max(*by));
        };
        let played = peaks(input);
        raise(&mut t.input, &played);
        raise(&mut t.output, &peaks(out));
        raise(&mut t.used, &work.used);
        for (reach, now) in t.reach.iter_mut().zip(work.reach) {
            raise(reach, &now);
        }
        t.levelling_db.iter_mut().zip(work.levelling).for_each(|(to, by)| *to = to.min(by));
        t.make_up_db = work.make_up;
        t.live = *live;

        let loudest = |v: [f32; 2]| v[0].max(v[1]);
        let fall = (-AMP_RELEASE * input.len() as f32 / self.playing.setup.sample_rate).exp();
        self.heard = Heard {
            amp: (self.heard.amp * fall).max(loudest(played)).min(1.0),
            levelling: loudest(work.levelling.map(|db| db / DEEPEST_DB)).clamp(0.0, 1.0),
            used: loudest(work.used).min(1.0),
        };
    }

    /// What the last block was like.
    #[must_use]
    pub fn heard(&self) -> Heard {
        self.heard
    }

    /// What there is to show, about every hundredth of a second.
    pub fn report(&mut self) -> Telemetry {
        let t = self.telemetry;
        let fall = |v: [f32; 2], by: f32| v.map(|v| v * by);
        self.telemetry = Telemetry {
            input: fall(t.input, PEAK_FALL),
            output: fall(t.output, PEAK_FALL),
            used: fall(t.used, PEAK_FALL),
            reach: t.reach.map(|v| v.map(|v| v * PEAK_FALL)),
            levelling_db: fall(t.levelling_db, GAIN_FALL),
            ..t
        };
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{first_setup, start};

    const SR: f32 = 48_000.0;

    fn setup() -> Setup {
        first_setup(SR)
    }

    fn sine(frames: usize) -> Vec<Frame> {
        (0..frames)
            .map(|i| {
                let v = (i as f32 * std::f32::consts::TAU * 220.0 / SR).sin() * 0.5;
                [v, v * 0.5]
            })
            .collect()
    }

    fn play(p: &mut Processor, live: &Live, input: &[Frame]) -> Vec<Frame> {
        let mut out = vec![[0.0; 2]; input.len()];
        for (x, y) in input.chunks(64).zip(out.chunks_mut(64)) {
            p.process(live, x, y);
        }
        out
    }

    #[test]
    fn it_is_the_library_and_nothing_else() {
        let input = sine(4800);
        let mut live = start();
        live.voices[0][DRIVE] = VOICE[DRIVE].map.norm(18.0);
        live.voices[1][EVEN] = 0.9;
        for channels in [Channels::Stereo, Channels::MidSide] {
            let setup = Setup { channels, ..setup() };
            let out = play(&mut Processor::new(Box::new(Engine::new(setup, &live))), &live, &input);
            let (mut left, mut right): (Vec<f32>, Vec<f32>) = input.iter().map(|x| (x[0], x[1])).unzip();
            let (config, [a, b]) = (setup.config(), [live.params(0), live.params(1)]);
            match channels {
                Channels::Stereo => Stereo::new(config, a).process_block(&mut left, &mut right),
                Channels::MidSide => MidSide::new(config, a, b).process_block(&mut left, &mut right),
            }
            let want: Vec<Frame> = left.into_iter().zip(right).map(|(l, r)| [l, r]).collect();
            assert_eq!(out, want, "{channels:?}");
        }
    }

    #[test]
    fn tanh_is_the_library_too() {
        let input = sine(4800);
        let mut live = start();
        live.voices[0][DRIVE] = VOICE[DRIVE].map.norm(18.0);
        live.voices[0][HIGH] = 0.8;
        live.voices[1][LOW] = 0.9;
        for (kind, rate) in [(Kind::Tanh, Rate::X4), (Kind::Bands, Rate::X8)] {
            let setup = Setup { kind, rate, ..setup() };
            let play = |channels| {
                let engine = Engine::new(Setup { channels, ..setup }, &live);
                play(&mut Processor::new(Box::new(engine)), &live, &input)
            };
            let make = |voice| TanhSaturator::new(setup.tanh(), live.tanh(voice, kind));
            let [mut left, mut right] = [make(0), make(0)];
            let [mut mid, mut side] = [make(0), make(1)];
            let (stereo, split) = (play(Channels::Stereo), play(Channels::MidSide));
            for (i, x) in input.iter().enumerate() {
                let [l, r] = x.map(f64::from);
                assert_eq!(stereo[i], [left.process(l) as f32, right.process(r) as f32]);
                let (m, s) = (mid.process(f64::midpoint(l, r)), side.process(0.5 * (l - r)));
                assert_eq!(split[i], [(m + s) as f32, (m - s) as f32]);
            }
        }
    }

    #[test]
    fn auto_level_gives_back_what_tanh_takes() {
        let input = sine(9600);
        let peak = |out: &[Frame]| out[4800..].iter().fold(0.0_f32, |m, x| m.max(x[0].abs()));
        for drive in [0.0, 12.0, 30.0] {
            for balance in [0.4, 1.0] {
                let mut live = Live { auto_level: true, ..start() };
                live.voices[0][DRIVE] = VOICE[DRIVE].map.norm(drive);
                live.voices[0][BALANCE] = balance;
                let setup = Setup { kind: Kind::Tanh, ..setup() };
                let engine = Engine::new(setup, &live);
                let loudest = peak(&play(&mut Processor::new(Box::new(engine)), &live, &input));
                // A flat top rings a little between the filters.
                assert!((0.47..0.62).contains(&loudest), "{loudest} at {drive} dB");
            }
        }
    }

    #[test]
    fn bypass_is_the_input_delayed() {
        let input = sine(2000);
        let live = Live { bypass: true, output: 0.9, ..start() };
        let kinds = [Kind::Polynomial, Kind::Tanh, Kind::Bands];
        for (kind, channels) in
            kinds.into_iter().flat_map(|k| [(k, Channels::Stereo), (k, Channels::MidSide)])
        {
            let setup = Setup { kind, channels, ..setup() };
            let out = play(&mut Processor::new(Box::new(Engine::new(setup, &live))), &live, &input);
            let late = setup.latency() as usize;
            for (i, y) in out.iter().enumerate().skip(late) {
                let x = input[i - late];
                assert!((y[0] - x[0]).abs() < 1e-6 && (y[1] - x[1]).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn a_change_of_the_saturator_does_not_click() {
        let input = sine(24_000);
        let mut live = start();
        live.voices[0][DRIVE] = VOICE[DRIVE].map.norm(24.0);
        live.auto_level = true;
        let mut p = Processor::new(Box::new(Engine::new(setup(), &live)));
        let steepest = |out: &[Frame]| out.windows(2).fold(0.0_f32, |m, w| m.max((w[1][0] - w[0][0]).abs()));
        let before = steepest(&play(&mut p, &live, &input)[12_000..]);
        let next = Setup { hardness: Hardness::Fifteen, window: WINDOW.map.norm(20.0), ..setup() };
        assert!(p.is_settled());
        p.change(Box::new(Engine::new(next, &live)), &live);
        let old = p.latency();
        let out = play(&mut p, &live, &input);
        assert!(steepest(&out) < before * 1.5, "{} after {before}", steepest(&out));
        assert!(!p.is_settled(), "the old one waits to be freed");
        assert_eq!(p.take_spent().expect("the old one").setup(), &setup());
        assert!(p.is_settled() && p.latency() > old);
        assert_eq!(p.latency(), next.latency());
    }

    #[test]
    fn neither_does_a_change_to_another_kind() {
        let input = sine(24_000);
        let live = Live { auto_level: true, ..start() };
        let mut p = Processor::new(Box::new(Engine::new(setup(), &live)));
        let steepest = |out: &[Frame]| out.windows(2).fold(0.0_f32, |m, w| m.max((w[1][0] - w[0][0]).abs()));
        let before = steepest(&play(&mut p, &live, &input)[12_000..]);
        for kind in [Kind::Tanh, Kind::Bands, Kind::Polynomial] {
            let next = Setup { kind, ..setup() };
            p.change(Box::new(Engine::new(next, &live)), &live);
            let out = play(&mut p, &live, &input);
            assert!(steepest(&out) < before * 1.5, "{kind:?}: {} after {before}", steepest(&out));
            assert!(p.take_spent().is_some());
            assert_eq!(p.latency(), next.latency());
        }
    }

    #[test]
    fn the_meters_show_the_work() {
        let mut live = start();
        live.voices[0][DRIVE] = VOICE[DRIVE].map.norm(36.0);
        live.auto_level = true;
        let mut p = Processor::new(Box::new(Engine::new(setup(), &live)));
        play(&mut p, &live, &sine(24_000));
        let t = p.report();
        assert!((t.input[0] - 0.5).abs() < 0.01 && (t.input[1] - 0.25).abs() < 0.01);
        assert!(t.levelling_db[0] < -20.0, "{t:?}");
        assert!((0.5..=1.0).contains(&t.used[0]), "{t:?}");
        assert!(t.make_up_db[0] > 10.0, "{t:?}");
        let heard = p.heard();
        assert!(heard.levelling > 0.4 && heard.amp > 0.45 && heard.used > 0.5, "{heard:?}");
    }

    #[test]
    fn offsets_move_the_knobs_within_their_range() {
        let live = start();
        assert_eq!(live.moved(&Offsets::default()), live);
        let mut by = Offsets { output: 2.0, ..Offsets::default() };
        by.voices[1][BALANCE] = -0.25;
        let moved = live.moved(&by);
        assert_eq!((moved.output, moved.voices[1][BALANCE]), (1.0, 0.75));
        assert_eq!(moved.voices[0], live.voices[0]);
    }
}
