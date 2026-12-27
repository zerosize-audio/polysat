//! Measures the aliasing and the cost of every order, as `docs/aliasing_by_order.csv` has them.
//!
//! `cargo run --release --example aliasing > docs/aliasing_by_order.csv`
//!
//! An argument is the margin of a leveller, `Config::leveller_db`: `... --example aliasing 3`.
//!
//! The signal is 40 sines up to 18 kHz at 48 kHz on bins that are multiples of 7. Harmonics and
//! sums of such sines fall on multiples of 7, and aliases do not. The drive is relative to the top
//! of the curve's range.

use polysat::{Config, Order, Params, Saturator};
use std::{f64::consts::TAU, time::Instant};

const N: usize = 16384;
const RATE: f64 = 48_000.0;

fn multisine() -> Vec<f64> {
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
    x
}

/// Power below 20 kHz on the bins that are not multiples of 7, over the power on those that are.
fn alias_db(y: &[f64]) -> f64 {
    let (mut alias, mut signal) = (0.0, 0.0);
    for bin in 1..(20_000.0 / RATE * N as f64) as usize {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, v) in y.iter().enumerate() {
            let (s, c) = (TAU * (bin * n % N) as f64 / N as f64).sin_cos();
            re += v * c;
            im += v * s;
        }
        *(if bin % 7 == 0 { &mut signal } else { &mut alias }) += re * re + im * im;
    }
    10.0 * (alias / signal).log10()
}

fn main() {
    let x = multisine();
    let leveller_db: Option<f64> = std::env::args().nth(1).map(|a| a.parse().expect("a margin in dB"));
    println!("order,drive dB,aliasing below 20 kHz (dB),gain (dB),ns/sample");
    for order in [Order::Three, Order::Seven, Order::Fifteen] {
        for drive_db in [-6.0, 0.0, 6.0, 12.0, 24.0] {
            let config = Config { order, leveller_db, ..Config::new(RATE) };
            let mut sat = Saturator::new(config, Params { drive_db, ..Params::default() });
            let start = Instant::now();
            let mut y = Vec::new();
            for _ in 0..4 {
                y = x.iter().map(|&v| sat.process(v)).collect();
            }
            let ns = start.elapsed().as_secs_f64() / (4 * N) as f64 * 1e9;
            println!("{},{drive_db:.1},{:.1},{:.1},{ns:.0}", order.n(), alias_db(&y), sat.ceiling_db());
        }
    }
}
