//! The properties that `MATH_SPEC.md` claims, checked on the shipped code.

use polysat::{Config, Curve, MidSide, Order, Params, Saturator, Stereo};
use std::f64::consts::TAU;

const N: usize = 16384;
const RATE: f64 = 48_000.0;
const ORDERS: [Order; 3] = [Order::Three, Order::Seven, Order::Fifteen];

fn config(order: Order) -> Config {
    Config { order, ..Config::new(RATE) }
}

/// Numbers in `0.0..1.0` that are the same in every run.
fn noise(mut seed: u64) -> impl FnMut() -> f64 {
    move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 11) as f64 / (1_u64 << 53) as f64
    }
}

/// 40 sines on bins that are multiples of 7, up to `top_hz`, with a peak of 1.
/// Harmonics and sums of such sines fall on multiples of 7. Aliases do not, because the
/// rates that they fold around are not multiples of 7 bins.
fn multisine(top_hz: f64) -> Vec<f64> {
    let mut next = noise(11);
    let top = (top_hz / RATE * N as f64 / 7.0) as usize;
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

fn steady_state(sat: &mut Saturator, x: &[f64], periods: usize) -> Vec<f64> {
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

/// Power on the bins below 20 kHz that are not multiples of 7, over the power on those that are.
fn alias_db(y: &[f64]) -> f64 {
    let top = (20_000.0 / RATE * N as f64) as usize;
    let (mut alias, mut signal) = (0.0, 0.0);
    for bin in 1..top {
        *(if bin % 7 == 0 { &mut signal } else { &mut alias }) += bin_power(y, bin);
    }
    10.0 * (alias / signal).log10()
}

#[test]
fn nothing_aliases_inside_the_range() {
    let x = multisine(18_000.0);
    for order in ORDERS {
        for even in [0.0_f64, 0.2] {
            // 1 dB below the top of the range, so that the ceiling stays out of it.
            let drive_db = 20.0 * (1.0 - even).log10() - 1.0;
            let mut sat = Saturator::new(config(order), Params { drive_db, even, ..Params::default() });
            let y = steady_state(&mut sat, &x, 3);
            assert!(sat.ceiling_db() > -1e-9, "{order:?}: the ceiling moved");
            let alias = alias_db(&y);
            assert!(alias < -110.0, "{order:?}, even {even}: {alias:.1} dB of aliasing");
        }
    }
}

#[test]
fn the_ceiling_keeps_every_peak_in_range() {
    let x = multisine(18_000.0);
    for order in ORDERS {
        for (drive_db, even) in [(12.0, 0.0), (36.0, 0.0), (36.0, 0.3), (36.0, -0.5)] {
            let mut sat = Saturator::new(config(order), Params { drive_db, even, ..Params::default() });
            let y = steady_state(&mut sat, &x, 2);
            assert!(sat.peak() <= 1.0 + 1e-12, "{order:?}: the curve was given {}", sat.peak());
            assert!(sat.peak() > 0.999, "{order:?}: the ceiling stopped at {}", sat.peak());
            assert!(y.iter().all(|v| v.is_finite()));
        }
    }
}

#[test]
fn a_straight_curve_only_delays() {
    let x = multisine(15_000.0);
    for order in ORDERS {
        for cutoff_hz in [0.0, 300.0] {
            let p = Params { odd: 0.0, drive_db: -6.0, cutoff_hz, ..Params::default() };
            let mut sat = Saturator::new(config(order), p);
            let latency = sat.latency();
            let y = steady_state(&mut sat, &x, 3);
            let (mut err, mut power) = (0.0, 0.0);
            for n in 0..N {
                let want = x[(n + N - latency % N) % N];
                err += (y[n] - want).powi(2);
                power += want * want;
            }
            let db = 10.0 * (err / power).log10();
            assert!(db < -100.0, "{order:?}, cutoff {cutoff_hz}: differs from a delay by {db:.1} dB");
        }
    }
}

#[test]
fn balance_zero_is_the_delayed_input() {
    let x = multisine(18_000.0);
    let mut sat =
        Saturator::new(Config::new(RATE), Params { balance: 0.0, drive_db: 20.0, ..Params::default() });
    let latency = sat.latency();
    let y: Vec<f64> = x.iter().map(|&v| sat.process(v)).collect();
    assert!((latency..N).all(|n| y[n].to_bits() == x[n - latency].to_bits()));
}

#[test]
fn the_curve_is_monotonic_and_bounded() {
    for order in ORDERS {
        for odd in [0.0, 0.3, 0.7, 1.0] {
            for even in [-0.5, -0.2, 0.0, 0.1, 0.5] {
                let curve = Curve::new(order, odd, even);
                let range = curve.range();
                let at = |i: i32| curve.eval(range * f64::from(i) / 1000.0);
                assert!(at(0).abs() < 1e-15);
                assert!(
                    (-1000..1000).all(|i| at(i + 1) >= at(i) - 1e-12),
                    "{order:?}, odd {odd}, even {even}"
                );
                assert!(at(1000).abs() <= 2.0 && at(-1000).abs() <= 2.0);
            }
        }
    }
}

#[test]
fn mid_side_with_a_straight_curve_keeps_the_stereo_image() {
    let p = Params { odd: 0.0, drive_db: -6.0, ..Params::default() };
    let mut ms = MidSide::new(Config::new(RATE), p, p);
    let latency = ms.latency();
    let x = multisine(10_000.0);
    let frames: Vec<[f64; 2]> = (0..N).map(|n| ms.process([x[n], 0.3 * x[(n + 100) % N]])).collect();
    let worst = (latency + 2000..N)
        .map(|n| {
            (frames[n][0] - x[n - latency]).abs().max((frames[n][1] - 0.3 * x[(n - latency + 100) % N]).abs())
        })
        .fold(0.0, f64::max);
    assert!(worst < 1e-4, "stereo error {worst}");
}

/// The settings of a host that automates everything at once, a new set for every block.
fn automation(next: &mut impl FnMut() -> f64, odd: f64, even: f64) -> Params {
    Params {
        drive_db: -30.0 + 70.0 * next(),
        odd,
        even,
        cutoff_hz: if next() < 0.3 { 0.0 } else { 2000.0 * next() },
        sat_gain_db: 0.0,
        balance: 1.0,
        output_db: 0.0,
        release_ms: 200.0 * next(),
        auto_level: next() < 0.5,
    }
}

#[test]
fn the_ceiling_keeps_every_peak_in_range_while_the_settings_move() {
    let x = multisine(18_000.0);
    for order in ORDERS {
        for smoothing_ms in [0.0, 1.0, 20.0] {
            let mut next = noise(5);
            let mut sat = Saturator::new(Config { smoothing_ms, ..config(order) }, Params::default());
            for block in x.repeat(3).chunks(48) {
                let (odd, even) = (next(), next() - 0.5);
                sat.set_params(automation(&mut next, odd, even));
                assert!(block.iter().all(|&v| sat.process(v).is_finite()));
            }
            assert!(sat.peak() <= 1.0 + 1e-12, "{order:?}: the curve was given {}", sat.peak());
            assert!(sat.ceiling_db() < -20.0, "{order:?}: the ceiling was not tried");
        }
    }
}

#[test]
fn a_straight_curve_only_delays_while_the_settings_move() {
    let x = multisine(15_000.0);
    for order in ORDERS {
        let mut next = noise(7);
        let mut sat = Saturator::new(config(order), Params { odd: 0.0, ..Params::default() });
        let latency = sat.latency();
        let mut y = Vec::new();
        for block in x.repeat(2).chunks(64) {
            // The drive stays below the range, so that the ceiling is at rest.
            let drive_db = -40.0 + 34.0 * next();
            sat.set_params(Params { drive_db, ..automation(&mut next, 0.0, 0.0) });
            y.extend(block.iter().map(|&v| sat.process(v)));
        }
        assert!(sat.ceiling_db() > -1e-9, "{order:?}: the ceiling moved");
        let (mut err, mut power) = (0.0, 0.0);
        for n in N..2 * N {
            let want = x[(n - latency) % N];
            err += (y[n] - want).powi(2);
            power += want * want;
        }
        let db = 10.0 * (err / power).log10();
        assert!(db < -100.0, "{order:?}: differs from a delay by {db:.1} dB");
    }
}

#[test]
fn new_settings_arrive_without_a_jump_and_sound_as_if_they_had_always_been_there() {
    let x = multisine(18_000.0);
    let from = Params { drive_db: -20.0, ..Params::default() };
    let to = Params { drive_db: -3.0, odd: 0.7, cutoff_hz: 200.0, output_db: -6.0, balance: 0.8, ..from };
    let mut moved = Saturator::new(Config::new(RATE), from);
    let mut fresh = Saturator::new(Config::new(RATE), to);
    let before: Vec<f64> = x.iter().map(|&v| moved.process(v)).collect();
    moved.set_params(to);
    assert_eq!(moved.params(), to);
    let after: Vec<f64> = x.iter().map(|&v| moved.process(v)).collect();
    // The largest step of the output is no larger across the change than away from it.
    let step = |y: &[f64]| y.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    let across = (after[0] - before[N - 1]).abs();
    assert!(across <= step(&before).max(step(&after)), "a jump of {across}");

    let _ = steady_state(&mut fresh, &x, 2);
    let (a, b) = (steady_state(&mut moved, &x, 4), steady_state(&mut fresh, &x, 3));
    let worst = a.iter().zip(&b).map(|(p, q)| (p - q).abs()).fold(0.0, f64::max);
    assert!(worst < 1e-9, "differs by {worst}");
}

#[test]
fn reset_is_a_new_saturator() {
    let x = multisine(18_000.0);
    let p = Params { drive_db: 18.0, even: 0.2, cutoff_hz: 120.0, ..Params::default() };
    for order in ORDERS {
        let p = Params { auto_level: order == Order::Seven, ..p };
        let mut used = Saturator::new(config(order), Params::default());
        used.set_params(p);
        let _ = steady_state(&mut used, &x, 1);
        used.reset();
        assert!(used.peak() == 0.0 && used.ceiling_db() == 0.0);
        let mut fresh = Saturator::new(config(order), p);
        assert!(x.iter().all(|&v| used.process(v).to_bits() == fresh.process(v).to_bits()), "{order:?}");
    }
}

#[test]
fn silence_comes_out_as_exact_zeros() {
    let x = multisine(18_000.0);
    let p = Params { drive_db: 12.0, even: 0.3, cutoff_hz: 150.0, ..Params::default() };
    let mut sat = Saturator::new(config(Order::Three), p);
    let _ = steady_state(&mut sat, &x, 1);
    // The slowest state is the 5 Hz high-pass behind a shifted curve.
    for _ in 0..20 * RATE as usize {
        sat.process(0.0);
    }
    assert!((0..1000).all(|_| sat.process(0.0) == 0.0));
}

#[test]
fn blocks_of_f32_and_f64_are_the_samples_one_by_one() {
    let x = multisine(18_000.0);
    let p = Params { drive_db: 9.0, even: 0.1, ..Params::default() };
    let mut one = Saturator::new(Config::new(RATE), p);
    let want: Vec<f64> = x.iter().map(|&v| one.process(v)).collect();

    let mut block = x.clone();
    Saturator::new(Config::new(RATE), p).process_block(&mut block);
    assert!(block.iter().zip(&want).all(|(a, b)| a.to_bits() == b.to_bits()));

    let mut left: Vec<f32> = x.iter().map(|&v| v as f32).collect();
    let mut right = left.clone();
    let mut stereo = Stereo::new(Config::new(RATE), p);
    for (l, r) in left.chunks_mut(100).zip(right.chunks_mut(100)) {
        stereo.process_block(l, r);
    }
    assert!(left.iter().zip(&right).all(|(l, r)| l.to_bits() == r.to_bits()));
    let worst = left.iter().zip(&want).map(|(a, b)| (f64::from(*a) - b).abs()).fold(0.0, f64::max);
    assert!(worst < 1e-5, "f32 differs by {worst}");
}

#[test]
fn the_latency_is_known_before_anything_is_made() {
    for (rate, order, lookahead_ms, want) in [
        (48_000.0, Order::Three, 2.0, Some(158)),
        (48_000.0, Order::Seven, 2.0, Some(161)),
        (48_000.0, Order::Fifteen, 2.0, Some(163)),
        (44_100.0, Order::Seven, 2.0, None),
        (96_000.0, Order::Seven, 0.5, None),
        (192_000.0, Order::Three, 5.0, None),
    ] {
        let config = Config { order, lookahead_ms, ..Config::new(rate) };
        let mut sat = Saturator::new(config, Params { odd: 0.0, drive_db: -6.0, ..Params::default() });
        assert_eq!(sat.latency(), config.latency());
        assert!(want.is_none_or(|samples| samples == config.latency()));
        // An impulse comes out that many samples later.
        let y: Vec<f64> =
            (0..2 * config.latency()).map(|n| sat.process(f64::from(u8::from(n == 0)))).collect();
        let at = (0..y.len()).max_by(|&a, &b| y[a].abs().total_cmp(&y[b].abs()));
        assert_eq!(at, Some(config.latency()), "{rate} Hz, {order:?}");
    }
}

#[test]
fn settings_out_of_range_do_no_harm() {
    let wild = Params {
        drive_db: f64::INFINITY,
        odd: f64::NAN,
        even: -7.0,
        cutoff_hz: f64::INFINITY,
        sat_gain_db: f64::NAN,
        balance: 3.0,
        output_db: f64::NEG_INFINITY,
        release_ms: -1.0,
        auto_level: true,
    };
    let mut sat =
        Saturator::new(Config { lookahead_ms: f64::NAN, smoothing_ms: -3.0, ..Config::new(RATE) }, wild);
    assert_eq!(sat.params(), wild.sanitized());
    assert!((0..2000).all(|n| sat.process(f64::from(n % 7) - 3.0) == 0.0));
    sat.set_params(Params { output_db: 0.0, ..wild });
    assert!((0..2000).all(|n| sat.process(f64::from(n % 7) - 3.0).is_finite()));
    assert!(sat.peak() <= 1.0 + 1e-12);
}

/// Notes that differ in level, crest and decay, one after the other.
fn notes(level: f64) -> Vec<f64> {
    let mut next = noise(3);
    (0..4 * RATE as usize)
        .map(|n| {
            let t = n as f64 / RATE;
            let note = (t * 2.0).fract();
            let tone: f64 = (1..12).map(|h| (TAU * 110.0 * f64::from(h) * t).sin() / f64::from(h)).sum();
            level * (-3.0 * note).exp() * (0.4 * tone + 0.05 * next())
        })
        .collect()
}

fn rms_db(x: &[f64]) -> f64 {
    10.0 * (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).log10()
}

#[test]
fn auto_level_keeps_the_level() {
    for order in ORDERS {
        for level in [0.05, 0.3, 1.0] {
            for (drive_db, even, cutoff_hz) in
                [(6.0, 0.0, 0.0), (18.0, 0.2, 0.0), (36.0, 0.0, 0.0), (24.0, 0.0, 200.0)]
            {
                let x = notes(level);
                let p = Params { drive_db, even, cutoff_hz, auto_level: true, ..Params::default() };
                let mut sat = Saturator::new(config(order), p);
                let y: Vec<f64> = x.iter().map(|&v| sat.process(v)).collect();
                let (start, latency) = (RATE as usize, sat.latency());
                let change = rms_db(&y[start..]) - rms_db(&x[start - latency..x.len() - latency]);
                assert!(change.abs() < 1.0, "{order:?}, {level}, {drive_db} dB: {change:+.2} dB");
            }
        }
    }
}

#[test]
fn auto_level_meets_a_new_drive_at_once() {
    // A steady tone, so that every difference is the change's.
    let x: Vec<f64> = (0..3 * RATE as usize).map(|n| 0.3 * (n as f64 * 0.03).sin()).collect();
    for (from, to) in [(6.0, 24.0), (30.0, 3.0)] {
        let p = Params { drive_db: from, auto_level: true, ..Params::default() };
        let mut sat = Saturator::new(Config::new(RATE), p);
        let (before, after) = x.split_at(2 * RATE as usize);
        for &v in before {
            sat.process(v);
        }
        sat.set_params(Params { drive_db: to, ..p });
        let y: Vec<f64> = after.iter().map(|&v| sat.process(v)).collect();
        // 50 to 150 ms after the change.
        let change = rms_db(&y[2400..7200]) - rms_db(&x);
        assert!(change.abs() < 2.5, "{from} to {to} dB: {change:+.2} dB");
    }
}

#[test]
fn auto_level_does_not_turn_up_what_is_nearly_silent() {
    let p = Params { drive_db: 36.0, auto_level: true, ..Params::default() };
    let mut sat = Saturator::new(Config::new(RATE), p);
    for n in 0..RATE as usize {
        sat.process(1e-4 * (n as f64 * 0.05).sin());
    }
    assert!(sat.make_up_db().abs() < 0.5, "{} dB", sat.make_up_db());
}

#[test]
fn auto_level_does_not_alias() {
    let x = multisine(18_000.0);
    for order in ORDERS {
        let alias = |auto_level| {
            let p = Params { drive_db: 12.0, auto_level, ..Params::default() };
            alias_db(&steady_state(&mut Saturator::new(config(order), p), &x, 40))
        };
        let (with, without) = (alias(true), alias(false));
        assert!(with < without + 3.0, "{order:?}: {with:.1} dB, {without:.1} dB without");
    }
}

#[test]
fn a_loud_side_does_not_move_the_stereo_image() {
    let x = notes(1.0);
    for auto_level in [false, true] {
        let p = Params { drive_db: 24.0, odd: 0.0, auto_level, ..Params::default() };
        let mut stereo = Stereo::new(Config::new(RATE), p);
        for &v in &x {
            let [l, r] = stereo.process([v, 0.25 * v]);
            assert!((r - 0.25 * l).abs() < 1e-12);
        }
        assert!(stereo.ceiling_db() < -10.0 && stereo.peak() <= 1.0 + 1e-12);
    }
}

fn levelled(order: Order) -> Config {
    Config { leveller_db: Some(3.0), ..config(order) }
}

/// Section 11: with a leveller in front, the ceiling stays at rest and a driven signal aliases no
/// more than one inside the range does.
#[test]
fn a_leveller_keeps_a_driven_signal_from_aliasing() {
    let x = multisine(18_000.0);
    for order in ORDERS {
        for drive_db in [6.0, 24.0] {
            let p = Params { drive_db, ..Params::default() };
            let with = alias_db(&steady_state(&mut Saturator::new(levelled(order), p), &x, 4));
            let without = alias_db(&steady_state(&mut Saturator::new(config(order), p), &x, 4));
            assert!(with < -140.0, "{order:?} at {drive_db} dB: aliasing at {with:.1} dB");
            assert!(with < without - 30.0, "{order:?} at {drive_db} dB: {with:.1} against {without:.1} dB");
        }
    }
}

/// The leveller's delay is part of the latency: far below the range, where its gain is 1, a
/// straight curve is a pure delay, with or without a crossover.
#[test]
fn a_leveller_far_below_the_range_only_delays() {
    let x = multisine(15_000.0);
    for order in ORDERS {
        for cutoff_hz in [0.0, 300.0] {
            let p = Params { odd: 0.0, drive_db: -60.0, cutoff_hz, ..Params::default() };
            let mut sat = Saturator::new(levelled(order), p);
            let latency = sat.latency();
            assert!(latency > Saturator::new(config(order), p).latency());
            let y = steady_state(&mut sat, &x, 3);
            let (mut err, mut power) = (0.0, 0.0);
            for n in 0..N {
                let want = x[(n + N - latency % N) % N];
                err += (y[n] - want).powi(2);
                power += want * want;
            }
            let db = 10.0 * (err / power).log10();
            assert!(db < -100.0, "{order:?}, cutoff {cutoff_hz}: differs from a delay by {db:.1} dB");
        }
    }
}

/// The ceiling behind the leveller still bounds every peak.
#[test]
fn the_ceiling_behind_a_leveller_keeps_every_peak_in_range() {
    let mut next = noise(5);
    for order in ORDERS {
        let p = Params { drive_db: 30.0, even: 0.3, ..Params::default() };
        let mut sat = Saturator::new(Config { leveller_db: Some(0.0), ..config(order) }, p);
        for n in 0..40_000 {
            // Bursts, clicks and silence: what a mean over a window reads too low.
            let x = if n % 977 < 3 {
                1.0
            } else if n % 5000 < 2500 {
                0.2 * (2.0 * next() - 1.0)
            } else {
                0.0
            };
            sat.process(x);
        }
        assert!(sat.peak() <= 1.0 + 1e-12, "{order:?}: peak {}", sat.peak());
    }
}
