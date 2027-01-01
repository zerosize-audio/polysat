//! The `tanh` saturators: what `MATH_SPEC.md`, section 12, says of them.

use polysat::tanh::{Oversampling, TanhConfig, TanhParams, TanhSaturator};
use std::f64::consts::TAU;

const N: usize = 16384;
const RATE: f64 = 48_000.0;
const RATES: [Oversampling; 4] = [Oversampling::X2, Oversampling::X4, Oversampling::X8, Oversampling::X16];

fn tones(parts: &[(usize, f64)]) -> Vec<f64> {
    (0..N)
        .map(|n| parts.iter().map(|&(bin, a)| a * (TAU * (bin * n % N) as f64 / N as f64).sin()).sum())
        .collect()
}

fn steady_state(sat: &mut TanhSaturator, x: &[f64], periods: usize) -> Vec<f64> {
    let mut y = Vec::new();
    for _ in 0..periods {
        y = x.iter().map(|&v| sat.process(v)).collect();
    }
    y
}

fn bin_power(y: &[f64], bin: usize) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (n, v) in y.iter().enumerate() {
        let (s, c) = (TAU * (bin * n % N) as f64 / N as f64).sin_cos();
        re += v * c;
        im += v * s;
    }
    re * re + im * im
}

#[test]
fn the_latency_is_where_an_impulse_comes_out() {
    for oversampling in RATES {
        for config in [TanhConfig::new(RATE), TanhConfig::new(44_100.0)] {
            let config = TanhConfig { oversampling, ..config };
            let quiet = TanhParams { drive_db: -60.0, ..TanhParams::default() };
            let mut sat = TanhSaturator::new(config, quiet);
            assert_eq!(sat.latency(), config.latency());
            let y: Vec<f64> =
                (0..2 * config.latency()).map(|n| sat.process(f64::from(u8::from(n == 0)))).collect();
            let at = (0..y.len()).max_by(|&a, &b| y[a].abs().total_cmp(&y[b].abs()));
            assert_eq!(at, Some(config.latency()), "{oversampling:?}");
        }
    }
}

#[test]
fn far_below_the_curve_one_tanh_only_delays() {
    let x = tones(&[(37, 0.3), (700, 0.3), (5000, 0.3)]);
    for oversampling in RATES {
        let config = TanhConfig { oversampling, ..TanhConfig::new(RATE) };
        let mut sat = TanhSaturator::new(config, TanhParams { drive_db: -100.0, ..TanhParams::default() });
        let latency = sat.latency();
        let y = steady_state(&mut sat, &x, 2);
        let (mut err, mut power) = (0.0, 0.0);
        for n in 0..N {
            let want = x[(n + N - latency) % N];
            err += (y[n] - want).powi(2);
            power += want * want;
        }
        let db = 10.0 * (err / power).log10();
        assert!(db < -100.0, "{oversampling:?}: differs from a delay by {db:.1} dB");
    }
}

/// The three bands sum to an all-pass: every frequency keeps its level.
#[test]
fn far_below_the_curve_the_bands_sum_to_the_input_but_for_its_phase() {
    for splits in [[300.0, 2500.0], [80.0, 9000.0], [1000.0, 1100.0]] {
        let config = TanhConfig { splits_hz: Some(splits), ..TanhConfig::bands(RATE) };
        let quiet = TanhParams { drive_db: -100.0, ..TanhParams::default() };
        for bin in [10, 60, 102, 103, 340, 360, 853, 854, 2000, 3072, 6000] {
            let x = tones(&[(bin, 0.5)]);
            let y = steady_state(&mut TanhSaturator::new(config, quiet), &x, 3);
            let change = 10.0 * (bin_power(&y, bin) / bin_power(&x, bin)).log10();
            assert!(change.abs() < 0.01, "{splits:?}, bin {bin}: level changed by {change:.4} dB");
        }
    }
}

/// What the bands are for: a loud bass modulates a quiet treble far less.
#[test]
fn on_bands_a_loud_bass_leaves_the_treble_alone() {
    let (bass, treble) = (38, 1195); // 111 Hz and 3.5 kHz
    let x = tones(&[(bass, 0.9), (treble, 0.1)]);
    let sidebands = |config: TanhConfig| {
        let p = TanhParams { drive_db: 12.0, ..TanhParams::default() };
        let y = steady_state(&mut TanhSaturator::new(config, p), &x, 3);
        let beside = bin_power(&y, treble - 2 * bass) + bin_power(&y, treble + 2 * bass);
        (
            10.0 * (beside / bin_power(&y, treble)).log10(),
            10.0 * (bin_power(&y, treble) / bin_power(&x, treble)).log10(),
        )
    };
    let (one, one_level) = sidebands(TanhConfig::new(RATE));
    let (three, three_level) = sidebands(TanhConfig::bands(RATE));
    assert!(three < one - 40.0, "sidebands at {three:.1} dB on bands, {one:.1} dB on one tanh");
    assert!(one_level < -6.0 && three_level > -1.0, "treble at {one_level:.1} and {three_level:.1} dB");
}

#[test]
fn balance_zero_takes_tanh_out() {
    let x = tones(&[(38, 0.9), (1195, 0.3)]);
    let p = TanhParams { drive_db: 30.0, balance: 0.0, ..TanhParams::default() };
    let mut sat = TanhSaturator::new(TanhConfig::new(RATE), p);
    let latency = sat.latency();
    let y = steady_state(&mut sat, &x, 2);
    let worst = (0..N).map(|n| (y[n] - x[(n + N - latency) % N]).abs()).fold(0.0, f64::max);
    assert!(worst < 1e-5, "differs by {worst}");
}

#[test]
fn settings_move_without_a_jump_and_out_of_range_ones_do_no_harm() {
    let x = tones(&[(38, 0.5), (1195, 0.2)]);
    let wild = TanhParams {
        drive_db: f64::INFINITY,
        band_db: [f64::NAN, -1e9, 1e9],
        balance: 7.0,
        output_db: f64::NAN,
    };
    let config =
        TanhConfig { splits_hz: Some([f64::NAN, -5.0]), smoothing_ms: f64::NAN, ..TanhConfig::bands(RATE) };
    let mut sat = TanhSaturator::new(config, TanhParams::default());
    let before: Vec<f64> = x.iter().map(|&v| sat.process(v)).collect();
    sat.set_params(wild);
    assert_eq!(sat.params(), wild.sanitized());
    let after: Vec<f64> = x.iter().map(|&v| sat.process(v)).collect();
    assert!(after.iter().all(|v| v.is_finite()));
    let step = |y: &[f64]| y.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    assert!((after[0] - before[N - 1]).abs() <= step(&before).max(step(&after)));
}

#[test]
fn reset_is_a_new_saturator_and_silence_comes_out_as_zeros() {
    let x = tones(&[(38, 0.9), (1195, 0.3)]);
    for config in [TanhConfig::new(RATE), TanhConfig::bands(RATE)] {
        let p = TanhParams { drive_db: 18.0, band_db: [3.0, 0.0, -3.0], ..TanhParams::default() };
        let mut used = TanhSaturator::new(config, TanhParams::default());
        used.set_params(p);
        let _ = steady_state(&mut used, &x, 1);
        used.reset();
        let mut fresh = TanhSaturator::new(config, p);
        assert!(x.iter().all(|&v| used.process(v).to_bits() == fresh.process(v).to_bits()));
        for _ in 0..RATE as usize {
            used.process(0.0);
        }
        assert!((0..1000).all(|_| used.process(0.0) == 0.0));
    }
}

#[test]
fn blocks_of_f32_are_the_samples_one_by_one() {
    let x = tones(&[(38, 0.9), (1195, 0.3)]);
    let p = TanhParams { drive_db: 9.0, ..TanhParams::default() };
    let mut one = TanhSaturator::new(TanhConfig::bands(RATE), p);
    let want: Vec<f64> = x.iter().map(|&v| one.process(f64::from(v as f32))).collect();
    let mut block: Vec<f32> = x.iter().map(|&v| v as f32).collect();
    let mut sat = TanhSaturator::new(TanhConfig::bands(RATE), p);
    block.chunks_mut(100).for_each(|chunk| sat.process_block(chunk));
    assert!(block.iter().zip(&want).all(|(a, b)| a.to_bits() == (*b as f32).to_bits()));
}

/// Each band has its own, with its drive, and each reading covers what came after the one before.
#[test]
fn the_peaks_are_what_each_tanh_was_given() {
    let params = TanhParams { drive_db: 20.0, band_db: [0.0, 6.0, 0.0], ..TanhParams::default() };
    let sine = |n: i32, hz: f64| 0.25 * (f64::from(n) * std::f64::consts::TAU * hz / 48_000.0).sin();
    let mut one = TanhSaturator::new(TanhConfig::new(48_000.0), params);
    let mut bands = TanhSaturator::new(TanhConfig::bands(48_000.0), params);
    for n in 0..9_600 {
        one.process(sine(n, 900.0));
        bands.process(sine(n, 900.0));
        if n == 4_800 {
            one.take_peaks();
            bands.take_peaks();
        }
    }
    let [all, none, _] = one.take_peaks();
    assert!((all - 2.5).abs() < 0.01 && none == 0.0, "{all}");
    let [low, middle, high] = bands.take_peaks();
    assert!((4.5..5.1).contains(&middle) && low < 0.2 && high < 0.2, "{low} {middle} {high}");
    assert_eq!(bands.take_peaks(), [0.0; 3]);
}
