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

/// Sections 1 and 4: neither the curve nor the leveller's gain aliases, whatever the drive.
#[test]
fn nothing_aliases_at_any_drive() {
    let x = multisine(18_000.0);
    for order in ORDERS {
        for (drive_db, even) in [(-6.0, 0.0), (0.0, 0.2), (6.0, 0.0), (24.0, 0.0), (24.0, 0.2), (48.0, 0.0)] {
            let mut sat = Saturator::new(config(order), Params { drive_db, even, ..Params::default() });
            let alias = alias_db(&steady_state(&mut sat, &x, 4));
            assert!(alias < -140.0, "{order:?}, {drive_db} dB, even {even}: {alias:.1} dB of aliasing");
        }
    }
}

/// Theorem 3: the leveller bounds every peak, with no margin and on what a mean over a window
/// reads too low.
#[test]
fn the_leveller_keeps_every_peak_in_range() {
    let x = multisine(18_000.0);
    for order in ORDERS {
        for margin_db in [0.0, 3.0] {
            for (drive_db, even) in [(12.0, 0.0), (36.0, 0.0), (36.0, 0.3), (36.0, -0.5), (120.0, 0.0)] {
                let p = Params { drive_db, even, ..Params::default() };
                let mut sat = Saturator::new(Config { margin_db, ..config(order) }, p);
                let y = steady_state(&mut sat, &x, 2);
                assert!(sat.peak() <= 1.0 + 1e-12, "{order:?}: the curve was given {}", sat.peak());
                assert!(y.iter().all(|v| v.is_finite()));
            }
        }
        let mut next = noise(5);
        let p = Params { drive_db: 30.0, even: 0.3, ..Params::default() };
        let mut sat = Saturator::new(Config { margin_db: 0.0, ..config(order) }, p);
        for n in 0..40_000 {
            // Bursts, clicks and silence.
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

/// Each reading covers what came after the one before, and reading changes nothing else.
#[test]
fn a_taken_peak_starts_afresh() {
    let run = |takes: bool| {
        let mut sat = Saturator::new(config(Order::Seven), Params::default());
        let mut peaks = Vec::new();
        let out: Vec<f64> = (0..30_000)
            .map(|n| {
                if takes && n % 10_000 == 0 {
                    peaks.push(sat.take_peak());
                }
                sat.process(if n < 10_000 { 0.5 * (f64::from(n) * 0.05).sin() } else { 0.0 })
            })
            .collect();
        peaks.push(sat.take_peak());
        (out, peaks)
    };
    let (out, peaks) = run(true);
    assert_eq!(peaks[0], 0.0);
    assert!(peaks[1] > 0.3 && peaks[3] == 0.0, "{peaks:?}");
    assert_eq!(run(false).0, out);
}

/// A loud sine lands the margin below the top of the range, whatever the drive. A straight curve
/// shows where: its output is the levelled sine with the drive taken off.
#[test]
fn a_loud_sine_lands_at_the_margin() {
    for order in ORDERS {
        for margin_db in [3.0, 9.0] {
            for drive_db in [20.0, 60.0] {
                let p = Params { drive_db, odd: 0.0, ..Params::default() };
                let mut sat = Saturator::new(Config { margin_db, ..config(order) }, p);
                let y: Vec<f64> =
                    (0..20_000).map(|n| sat.process((TAU * 1000.0 * f64::from(n) / RATE).sin())).collect();
                let steady = y[15_000..].iter().fold(0.0_f64, |m, v| m.max(v.abs()));
                let got = 20.0 * steady.log10() + drive_db;
                assert!((got + margin_db).abs() < 0.1, "{order:?}, {drive_db} dB: at {got:.2} dB");
            }
        }
    }
}

/// Far below the range, where the leveller's gain is 1, a straight curve is a pure delay, with or
/// without a crossover.
#[test]
fn a_straight_curve_far_below_the_range_only_delays() {
    let x = multisine(15_000.0);
    for order in ORDERS {
        for cutoff_hz in [0.0, 300.0] {
            let p = Params { odd: 0.0, drive_db: -60.0, cutoff_hz, ..Params::default() };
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
        auto_level: next() < 0.5,
    }
}

#[test]
fn the_leveller_keeps_every_peak_in_range_while_the_settings_move() {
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
            assert!(sat.levelling_db() < -20.0, "{order:?}: the leveller was not tried");
        }
    }
}

#[test]
fn a_straight_curve_far_below_the_range_only_delays_while_the_settings_move() {
    let x = multisine(15_000.0);
    for order in ORDERS {
        let mut next = noise(7);
        let quiet = Params { odd: 0.0, drive_db: -80.0, ..Params::default() };
        let mut sat = Saturator::new(config(order), quiet);
        let latency = sat.latency();
        let mut y = Vec::new();
        for block in x.repeat(2).chunks(64) {
            // The drive stays far below the range, where the leveller's gain is 1.
            let drive_db = -80.0 + 34.0 * next();
            sat.set_params(Params { drive_db, ..automation(&mut next, 0.0, 0.0) });
            y.extend(block.iter().map(|&v| sat.process(v)));
        }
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

/// A host resets when its transport starts. The make-up gain must not be found again then: it
/// would rise by all of its size during the first note.
#[test]
fn reset_keeps_the_level_that_auto_level_has_learnt() {
    let note = |n: usize| {
        let t = n as f64 / RATE;
        0.3 * (t / 0.002).min(1.0) * ((TAU * 110.0 * t).sin() + 0.5 * (TAU * 331.0 * t).sin())
    };
    for order in ORDERS {
        for drive_db in [12.0, 24.0, 36.0] {
            let p = Params { drive_db, auto_level: true, ..Params::default() };
            let mut sat = Saturator::new(config(order), p);
            for n in 0..4 * RATE as usize {
                sat.process(note(n));
            }
            let learnt = sat.make_up_db();
            assert!(learnt > 6.0, "{order:?}: only {learnt:.1} dB to keep");
            sat.reset();
            assert!((sat.make_up_db() - learnt).abs() < 1e-9);
            for n in 0..RATE as usize / 10 {
                sat.process(note(n));
                let moved = sat.make_up_db() - learnt;
                assert!(moved.abs() < 0.5, "{order:?}, {drive_db} dB: moved by {moved:.2} dB at {n}");
            }
            // A reset that also brings new settings takes what they are expected to do.
            sat.set_params(Params { drive_db: drive_db - 12.0, ..p });
            sat.reset();
            let expected = sat.make_up_db();
            assert!(expected < learnt - 3.0, "{order:?}: {expected:.1} dB after {learnt:.1} dB");
            // And without auto level there is nothing to keep.
            sat.set_params(Params { auto_level: false, ..p });
            sat.reset();
            assert!(sat.make_up_db().abs() < 1e-12);
        }
    }
}

/// But for the level that `auto_level` has learnt, which the test above is about.
#[test]
fn reset_is_a_new_saturator() {
    let x = multisine(18_000.0);
    let p = Params { drive_db: 18.0, even: 0.2, cutoff_hz: 120.0, ..Params::default() };
    for order in ORDERS {
        let mut used = Saturator::new(config(order), Params::default());
        used.set_params(p);
        let _ = steady_state(&mut used, &x, 1);
        used.reset();
        assert!(used.peak() == 0.0 && used.levelling_db() == 0.0);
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
    // Two channels share one gain, made from the power of both, so the reference has two as well.
    let mut frames = Stereo::new(Config::new(RATE), p);
    let want: Vec<f64> = x.iter().map(|&v| frames.process([v, v])[0]).collect();
    let worst = left.iter().zip(&want).map(|(a, b)| (f64::from(*a) - b).abs()).fold(0.0, f64::max);
    assert!(worst < 1e-5, "f32 differs by {worst}");
}

#[test]
fn the_latency_is_known_before_anything_is_made() {
    for (rate, order, window_ms, want) in [
        (48_000.0, Order::Three, 2.0, Some(110)),
        (48_000.0, Order::Seven, 2.0, Some(113)),
        (48_000.0, Order::Fifteen, 2.0, Some(115)),
        (44_100.0, Order::Seven, 2.0, None),
        (96_000.0, Order::Seven, 0.5, None),
        (192_000.0, Order::Three, 5.0, None),
    ] {
        let config = Config { order, window_ms, ..Config::new(rate) };
        let mut sat = Saturator::new(config, Params { odd: 0.0, drive_db: -60.0, ..Params::default() });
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
        auto_level: true,
    };
    let mut sat = Saturator::new(
        Config { window_ms: f64::NAN, margin_db: f64::NAN, smoothing_ms: -3.0, ..Config::new(RATE) },
        wild,
    );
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

/// Short hits with next to nothing between them: a kick, and a snare on every other beat.
fn drums(level: f64, seconds: usize) -> Vec<f64> {
    let mut next = noise(5);
    (0..seconds * RATE as usize)
        .map(|n| {
            let beat = n as f64 / RATE * 2.0;
            let t = beat.fract() / 2.0;
            let kick = (-18.0 * t).exp() * (TAU * (50.0 * t + 3.0 * (1.0 - (-40.0 * t).exp()))).sin();
            let snare = if beat as usize % 2 == 1 { 0.5 * (-30.0 * t).exp() * next() } else { 0.0 };
            level * (kick + snare)
        })
        .collect()
}

#[test]
fn auto_level_keeps_the_level_of_drums_at_any_drive() {
    for order in ORDERS {
        for level in [0.1, 0.5] {
            for (drive_db, even) in [(24.0, 0.0), (48.0, 0.0), (60.0, 0.0), (60.0, 0.37)] {
                let x = drums(level, 4);
                let p = Params { drive_db, even, auto_level: true, ..Params::default() };
                let mut sat = Saturator::new(config(order), p);
                let y: Vec<f64> = x.iter().map(|&v| sat.process(v)).collect();
                let start = 2 * RATE as usize;
                let change = rms_db(&y[start..]) - rms_db(&x[start..]);
                assert!(change.abs() < 1.0, "{order:?}, {level}, {drive_db} dB: {change:+.2} dB");
            }
        }
    }
}

/// A hand turns the knob while drums play. What is between two hits must not count as the sound.
#[test]
fn auto_level_follows_a_drive_that_is_turned_during_drums() {
    const STEP: usize = 512;
    for order in ORDERS {
        for (from, to) in [(18.0, 42.0), (36.0, 60.0), (60.0, 18.0)] {
            let p = Params { drive_db: from, even: 0.2, auto_level: true, ..Params::default() };
            let mut sat = Saturator::new(config(order), p);
            let x = drums(0.5, 10);
            let second = RATE as usize;
            let mut y = Vec::with_capacity(x.len());
            for (i, block) in x.chunks(STEP).enumerate() {
                // From the third second to the sixth.
                let way = ((i * STEP) as f64 / RATE - 3.0).clamp(0.0, 3.0) / 3.0;
                sat.set_params(Params { drive_db: from + way * (to - from), ..p });
                y.extend(block.iter().map(|&v| sat.process(v)));
            }
            for (i, (x, y)) in x.chunks(second).zip(y.chunks(second)).enumerate().skip(2) {
                let change = rms_db(y) - rms_db(x);
                assert!(change.abs() < 2.5, "{order:?}, {from} to {to} dB, second {i}: {change:+.2} dB");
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
        assert!(with < -140.0, "{order:?}: {with:.1} dB, {without:.1} dB without");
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
        assert!(stereo.levelling_db() < -10.0 && stereo.peak() <= 1.0 + 1e-12);
    }
}
