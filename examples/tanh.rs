//! Measures the aliasing and the cost of the `tanh` saturators, as `docs/tanh.csv` has them.
//!
//! `cargo run --release --example tanh > docs/tanh.csv`
//!
//! The signal is that of `examples/aliasing.rs`: 40 sines up to 18 kHz at 48 kHz on bins that are
//! multiples of 7, with a peak of 1. The drive is the gain into `tanh`.

use polysat::tanh::{Oversampling, TanhConfig, TanhParams, TanhSaturator};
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
    println!("bands,oversampling,drive dB,aliasing below 20 kHz (dB),ns/sample");
    for (bands, base) in [(1, TanhConfig::new(RATE)), (3, TanhConfig::bands(RATE))] {
        for oversampling in [Oversampling::X4, Oversampling::X8, Oversampling::X16] {
            for drive_db in [0.0, 12.0, 24.0, 36.0] {
                let config = TanhConfig { oversampling, ..base };
                let mut sat = TanhSaturator::new(config, TanhParams { drive_db, ..TanhParams::default() });
                let start = Instant::now();
                let mut y = Vec::new();
                for _ in 0..4 {
                    y = x.iter().map(|&v| sat.process(v)).collect();
                }
                let ns = start.elapsed().as_secs_f64() / (4 * N) as f64 * 1e9;
                println!("{bands},{},{drive_db:.0},{:.1},{ns:.0}", oversampling.ratio(), alias_db(&y));
            }
        }
    }
}
