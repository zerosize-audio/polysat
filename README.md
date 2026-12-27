![polysat: Alias-Free Polynomial Saturator. The title beside an abstract painting in orange, violet and blue](docs/banner.jpg)

# polysat

[![CI](https://github.com/zerosize-audio/polysat/actions/workflows/ci.yml/badge.svg)](https://github.com/zerosize-audio/polysat/actions/workflows/ci.yml)
[![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue.svg)](#license)

polysat is a saturator, written in Rust, that cannot alias below 20 kHz. It is made to sit in the output of
a synthesizer or on a voice: every knob can be automated, it works on the host's blocks, and its audio path
never allocates.

Most saturators pick a curve for its sound, such as $\tanh$, and then oversample until the aliasing is
low enough. This one picks the curve so that there is nothing to remove:

1. **The curve is a polynomial of degree $2M-1$ and runs at $M$ times the sample rate.** Its highest
   harmonic of a 24 kHz input folds back to exactly 24 kHz and no lower.
2. **A look-ahead ceiling keeps the signal inside the curve's range.** A polynomial is not bounded, so the
   level is turned down before a peak would leave the range, and never after.
3. **Everything else is linear**: a crossover that keeps the low end out of the curve, a dry path delayed
   to match, and mid/side.

The curve is the integral of $(1-u^2)^n$, an error-function shape that arrives flat at the top.
[`MATH_SPEC.md`](MATH_SPEC.md) has the maths, the measurements and what is not proved.

**Listen:** [polysat-demo.mp3](docs/audio/polysat-demo.mp3) plays two bars of a live drum kit at a time: dry
(0:00), 6 dB of drive (0:05), 18 dB (0:09), 30 dB with a release of 30 ms (0:14), 12 dB with `even` at 0.3
(0:18), 18 dB above a crossover at 200 Hz (0:23), 24 dB mixed half and half with the dry drums (0:27), and
dry again (0:32). Every part is at order 7 and brought to the loudness of the dry drums. The drums are
[106 BPM Drum Loop 1](https://freesound.org/people/esares/sounds/431874/) by esares, CC0, from
Freesound's MP3 preview, and each part went through [`examples/render.rs`](examples/render.rs).

## Use

```toml
[dependencies]
polysat = { git = "https://github.com/zerosize-audio/polysat" }
```

There are no dependencies. A `Config` is what fixes the latency, and `Params` are the knobs:

```rust
use polysat::{Config, Order, Params, Stereo};

// When the host gives the sample rate. This is the only place that allocates.
let config = Config { order: Order::Seven, ..Config::new(48_000.0) };
let latency = config.latency(); // 161 samples: report it to the host
let mut sat = Stereo::new(config, Params::default());

// For every block, on the audio thread.
let (mut left, mut right) = ([0.0_f32; 512], [0.0_f32; 512]);
sat.set_params(Params { drive_db: 9.0, even: 0.1, cutoff_hz: 150.0, ..Params::default() });
sat.process_block(&mut left, &mut right);

// For a gain-reduction meter: the lowest gain of the ceiling since the last look, in dB.
let reduction_db = sat.take_ceiling_db();
assert!(reduction_db <= 0.0 && latency == sat.latency());
```

One channel, one sample at a time, for a voice:

```rust
use polysat::{Config, Params, Saturator};

let mut sat = Saturator::new(Config::new(48_000.0), Params { drive_db: 6.0, ..Params::default() });
let y: f64 = sat.process(0.5);
sat.reset(); // before the voice plays another note
```

In a debug build, optimise at least the dependencies, or it is many times slower:

```toml
[profile.dev.package."*"]
opt-level = 3
```

### The parts

| type | what it is for |
|---|---|
| `Saturator` | one channel |
| `Stereo` | left and right with the same settings, one ceiling and one make-up gain |
| `MidSide` | mid and side with settings of their own |
| `Config` | the sample rate, the order, the look-ahead and the smoothing: fixed for the life of a saturator |
| `Params` | the knobs |
| `Curve` | the curve by itself, for drawing it |

All three saturators have these methods:

| method | |
|---|---|
| `new(config, params)` | allocates everything that will ever be needed |
| `set_params(params)` | new settings, at any time. They glide there over `Config::smoothing_ms` (20 ms) without a click. Settings that are already in force cost a comparison, so call it for every block |
| `process(x)` | one sample or frame of `f64` |
| `process_block(..)` | a block of `f32` or `f64`, in place |
| `reset()` | forgets all sound |
| `take_ceiling_db()`, `make_up_db()` | what the ceiling takes and `auto_level` gives, for meters. `MidSide` has them on each of its `channels()` |
| `latency()` | the delay in samples. It is the same as `Config::latency()` and never changes |

### The knobs

| `Params` | range | default | |
|---|---|---|---|
| `drive_db` | ±120 | 0 | gain into the curve. At 0 dB a full-scale peak just reaches the top of the range, and above that the ceiling holds it there. The same gain is taken off behind the curve, so quiet signals keep their level |
| `odd` | 0 to 1 | 1 | from a straight line to the full curve |
| `even` | ±0.5 | 0 | even harmonics. The sign is their polarity |
| `cutoff_hz` | from 0 | 0 | only what is above it is saturated. 0 saturates everything |
| `sat_gain_db` | up to 120 | 0 | gain of the saturated band |
| `balance` | 0 to 1 | 1 | from the dry signal, delayed to match, to the saturated one |
| `output_db` | up to 120 | 0 | gain of the output |
| `release_ms` | from 0 | 80 | how quickly the ceiling lets go after a peak |
| `auto_level` | on or off | off | gives back the level that the curve and the ceiling take ([section 7](MATH_SPEC.md#7-the-level)) |

Values out of range are clamped, and one that is not a number becomes the default.

| `Config` | default | |
|---|---|---|
| `sample_rate` | | any. Nothing aliases below 0.425 of it: 20.4 kHz at 48 kHz, 18.7 kHz at 44.1 kHz |
| `order` | `Seven` | how hard the curve saturates and what it costs: see below |
| `lookahead_ms` | 2 | look-ahead of the ceiling. A longer one is smoother and adds latency |
| `smoothing_ms` | 20 | how long a change of the knobs takes |

To change any of these, make a new saturator, as for a new sample rate.

### Which order

| `Order` | rate | gain at the top | latency at 48 kHz | time per sample |
|---|---|---|---|---|
| `Three` | 4x | −6.8 dB | 158 | 0.22 to 0.25 µs |
| `Seven` (default) | 8x | −9.9 dB | 161 | 0.45 to 0.50 µs |
| `Fifteen` | 16x | −13.0 dB | 163 | 1.0 to 1.1 µs |

A higher order has a sharper knee and less residue when it is driven over its range. The times are for one
channel on one core of a cloud server, in scalar code. At 48 kHz, order 7 takes 2.3 % of that core.

## Aliasing

40 sines up to 18 kHz at 48 kHz, aliasing below 20 kHz relative to the signal
([`docs/aliasing_by_order.csv`](docs/aliasing_by_order.csv), made by
[`examples/aliasing.rs`](examples/aliasing.rs)):

| drive | order 3 | order 7 | order 15 |
|---|---|---|---|
| 6 dB below the top of the range | −177 dB | −171 dB | −166 dB |
| 6 dB over | −80 dB | −99 dB | −114 dB |
| 24 dB over | −77 dB | −91 dB | −101 dB |
| 6 dB over, with the leveller | −152 dB | −158 dB | −155 dB |
| 24 dB over, with the leveller | −148 dB | −158 dB | −155 dB |

Inside the range it is at the floor of the filters. Over the range the ceiling is moving, and the residue
is its own, not the curve's ([section 4](MATH_SPEC.md#4-the-ceiling)). For comparison, $\tanh$ with the
same filters at 8x measured −158 dB at 12 dB of drive, −88 dB at 24 dB and −46 dB at 36 dB on such a
signal: it is cleaner at low drive and gets worse without limit.

The residue of a moving ceiling comes from its detector. `abs`, a maximum and a minimum are not polynomials,
and only a polynomial detector has no images around the multiples of the rate, which no smoothing removes.
`Config::leveller_db` replaces the ceiling by a leveller: a gain made from the eighth power of the signal,
which keeps every input in range. Its residue does not depend on the drive, where that of $\tanh$ grows
with it: at 24 dB over, $\tanh$ needs 16x to be as clean as order 3 is at 4x, and at 36 dB over it is at
−69 dB at 16x. The leveller has 48 samples less latency than the ceiling and takes about a quarter more
time. It is off by default, and at a drive where $\tanh$ is still clean, $\tanh$ is cheaper
([section 11](MATH_SPEC.md#11-the-leveller)).

## Status

A first version.

- **The sound has not been judged by ear.**
- **No SIMD**, and the filters do not use their symmetry.
- **Proofs cover the maths, not yet the code.** The bound of the ceiling, also while the settings move, and
  the arithmetic of the band limit and of the latency are checked by Lean over the rationals. The Anneal
  proof of the one integer helper is written and has not been run. [`proofs/README.md`](proofs/README.md)
  lists what is and is not proved.
- **What moving settings add to the spectrum is not measured** ([section 6](MATH_SPEC.md#6-settings-that-move)).

## Layout

- `src/lib.rs`: `Saturator`, `Stereo`, `MidSide`, `Config`, `Params`.
- `src/curve.rs`: the curve and its orders.
- `src/ceiling.rs`: the look-ahead ceiling.
- `src/leveller.rs`: the leveller, which can take the ceiling's place.
- `src/level.rs`: the make-up gain.
- `src/halfband.rs`: the 2x stages.
- `src/verify_targets.rs`: the integer helper that Anneal takes.
- `tests/properties.rs`: the claims of `MATH_SPEC.md` on the shipped code.
- `tests/no_alloc.rs`: the audio path never touches the heap.
- `examples/render.rs` runs a raw file through it, `examples/aliasing.rs` makes the measurements, and
  `examples/compare.rs` sets it against `tanh`, and `examples/cost.rs` times it.
- `proofs/`: the Lean proofs, those on Mathlib in `proofs/analysis`, and the Anneal specification and proof.

## Credits

The painting on the banner and the social card is by **Anatoliy Griaznov**.

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), as you prefer.
