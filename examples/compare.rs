//! Compares polysat with the usual ways to saturate, on the same halfband filters and the same
//! signal: `tanh` at 2x to 16x, the same with first-order antiderivative anti-aliasing, and a hard
//! clipper. `docs/comparison.csv` has its output.
//!
//! `cargo run --release --example compare > docs/comparison.csv`
//!
//! The signal is 40 sines up to 18 kHz at 48 kHz on bins that are multiples of 7, with a peak of 1
//! before the drive. Aliasing is the power below 20 kHz on the other bins. Distortion is the power
//! on multiples of 7 that the input does not have. Both are relative to all the power below 20 kHz.

#[allow(dead_code)]
#[path = "../src/halfband.rs"]
mod halfband;
#[allow(dead_code)]
#[path = "../src/ring.rs"]
mod ring;

use halfband::{Down2, STAGES, Up2};
use polysat::{Config, Order, Params, Saturator};
use std::{f64::consts::TAU, time::Instant};

const N: usize = 16384;
const RATE: f64 = 48_000.0;

fn multisine() -> (Vec<f64>, Vec<usize>) {
    let mut seed = 11_u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 11) as f64 / (1_u64 << 53) as f64
    };
    let top = (18_000.0 / RATE * N as f64 / 7.0) as usize;
    let parts: Vec<(usize, f64, f64)> = (0..40)
        .map(|_| {
            let m = 5 + (next() * (top - 5) as f64) as usize;
            (7 * m, 1.0 / (m as f64).sqrt(), TAU * next())
        })
        .collect();
    let mut x: Vec<f64> = (0..N)
        .map(|n| parts.iter().map(|&(b, a, p)| a * (TAU * (b * n % N) as f64 / N as f64 + p).sin()).sum())
        .collect();
    let peak = x.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    for v in &mut x {
        *v /= peak;
    }
    (x, parts.iter().map(|p| p.0).collect())
}

/// Aliasing, distortion and crest factor of `y`, in dB.
fn measure(y: &[f64], tones: &[usize]) -> [f64; 3] {
    let (mut alias, mut distortion, mut all) = (0.0, 0.0, 0.0);
    for bin in 1..(20_000.0 / RATE * N as f64) as usize {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, v) in y.iter().enumerate() {
            let (s, c) = (TAU * (bin * n % N) as f64 / N as f64).sin_cos();
            re += v * c;
            im += v * s;
        }
        let power = re * re + im * im;
        all += power;
        if bin % 7 != 0 {
            alias += power;
        } else if !tones.contains(&bin) {
            distortion += power;
        }
    }
    let peak = y.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    let rms = (y.iter().map(|v| v * v).sum::<f64>() / N as f64).sqrt();
    [10.0 * (alias / all).log10(), 10.0 * (distortion / all).log10(), 20.0 * (peak / rms).log10()]
}

/// A memoryless curve between polysat's own filters, at `1 << stages` times the rate.
struct Oversampled {
    up: Vec<Up2>,
    down: Vec<Down2>,
}

impl Oversampled {
    fn new(stages: usize) -> Self {
        Self {
            up: STAGES[..stages].iter().map(|&(m, beta)| Up2::new(m, beta)).collect(),
            down: STAGES[..stages].iter().rev().map(|&(m, beta)| Down2::new(m, beta)).collect(),
        }
    }

    fn process(&mut self, x: f64, curve: &mut impl FnMut(f64) -> f64) -> f64 {
        let mut buf = [0.0; 16];
        buf[0] = x;
        let mut len = 1;
        for up in &mut self.up {
            // In time order: the filter has a state.
            let before = buf;
            for (i, &v) in before[..len].iter().enumerate() {
                let [a, b] = up.process(v);
                buf[2 * i] = a;
                buf[2 * i + 1] = b;
            }
            len *= 2;
        }
        for v in &mut buf[..len] {
            *v = curve(*v);
        }
        for down in &mut self.down {
            len /= 2;
            for i in 0..len {
                buf[i] = down.process([buf[2 * i], buf[2 * i + 1]]);
            }
        }
        buf[0]
    }
}

fn timed(x: &[f64], mut process: impl FnMut(f64) -> f64) -> (Vec<f64>, f64) {
    let start = Instant::now();
    let mut y = Vec::new();
    for _ in 0..4 {
        y = x.iter().map(|&v| process(v)).collect();
    }
    (y, start.elapsed().as_secs_f64() / (4 * N) as f64 * 1e9)
}

fn main() {
    let (x, tones) = multisine();
    let row = |name: &str, ratio: usize, drive_db: f64, y: &[f64], ns: f64| {
        let [alias, distortion, crest] = measure(y, &tones);
        println!("{name},{ratio},{drive_db:.0},{alias:.1},{distortion:.1},{crest:.1},{ns:.0}");
    };
    println!("method,oversampling,drive dB,aliasing (dB),distortion (dB),crest factor (dB),ns/sample");
    let drives = [6.0, 12.0, 24.0, 36.0];
    for stages in 1..=4 {
        for drive_db in drives {
            let drive = 10_f64.powf(drive_db / 20.0);
            let mut over = Oversampled::new(stages);
            let (y, ns) = timed(&x, |v| over.process(v, &mut |u| (drive * u).tanh()));
            row("tanh", 1 << stages, drive_db, &y, ns);

            // First-order antiderivative anti-aliasing of tanh: the antiderivative is ln cosh.
            let ln_cosh = |u: f64| u.abs() + (-2.0 * u.abs()).exp().ln_1p() - std::f64::consts::LN_2;
            let (mut last, mut last_f) = (0.0_f64, ln_cosh(0.0));
            let mut over = Oversampled::new(stages);
            let (y, ns) = timed(&x, |v| {
                over.process(v, &mut |u| {
                    let (now, now_f) = (drive * u, ln_cosh(drive * u));
                    let out = if (now - last).abs() > 1e-6 {
                        (now_f - last_f) / (now - last)
                    } else {
                        (0.5 * (now + last)).tanh()
                    };
                    (last, last_f) = (now, now_f);
                    out
                })
            });
            row("tanh with ADAA 1", 1 << stages, drive_db, &y, ns);

            let mut over = Oversampled::new(stages);
            let (y, ns) = timed(&x, |v| over.process(v, &mut |u| (drive * u).clamp(-1.0, 1.0)));
            row("hard clip", 1 << stages, drive_db, &y, ns);
        }
    }
    for order in [Order::Three, Order::Seven, Order::Fifteen] {
        for (name, leveller_db) in
            [("polysat with ceiling alone", None), ("polysat with leveller", Some(3.0))]
        {
            for drive_db in drives {
                let config = Config { order, leveller_db, ..Config::new(RATE) };
                let mut sat = Saturator::new(config, Params { drive_db, ..Params::default() });
                let (y, ns) = timed(&x, |v| sat.process(v));
                row(name, order.n() + 1, drive_db, &y, ns);
            }
        }
    }
}
