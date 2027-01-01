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
2. **A leveller keeps the signal inside the curve's range.** A polynomial is not bounded, so a gain
   holds loud passages just below the top of the range. That gain is made from a polynomial of the
   signal as well, the eighth power, so it adds no aliasing of its own, and it is proved to keep every
   input in range.
3. **Everything else is linear**: a crossover that keeps the low end out of the curve, a dry path delayed
   to match, and mid/side.

The curve is the integral of $(1-u^2)^n$, an error-function shape that arrives flat at the top.
[`MATH_SPEC.md`](MATH_SPEC.md) has the maths, the measurements and what is not proved.

**Listen:** [polysat-demo.mp3](docs/audio/polysat-demo.mp3) plays two bars of a live drum kit at a time: dry
(0:00), 6 dB of drive (0:05), 18 dB (0:09), 30 dB (0:14), 12 dB with `even` at 0.3
(0:18), 18 dB above a crossover at 200 Hz (0:23), 24 dB mixed half and half with the dry drums (0:27), and
dry again (0:32). Every part is at order 7 and brought to the level of the dry drums. The drums are
[106 BPM Drum Loop 1](https://freesound.org/people/esares/sounds/431874/) by esares, CC0, from
Freesound's MP3 preview, and each part went through [`examples/render.rs`](examples/render.rs).

## The plugin

[![Polysat, the plugin: the curve and its harmonics, the meters and the knobs, over a drawing of the unit with its lid off](plugin/docs/sound.png)](https://zerosize-audio.github.io/polysat/)

Polysat is also an effect for your DAW, with all three saturators in it: the polynomial that cannot alias,
[`tanh`, and `tanh` on three bands](#other-curves). It is a CLAP and VST3 plugin for macOS, Windows and Linux, and
an Audio Unit on macOS.

**[User guide](https://zerosize-audio.github.io/polysat/)** · [Install](https://zerosize-audio.github.io/polysat/#start) · [Listen](https://zerosize-audio.github.io/polysat/#listen) · [Presets](https://zerosize-audio.github.io/polysat/#presets) · [Build it](plugin/README.md#building)

- **You see what it does.** The curve is lit as far as your sound reaches, beside the harmonics it makes.
- **Mid and side** can have knobs of their own, and **AUTO LEVEL** keeps the loudness while you turn up the drive.
- **26 presets**, from a mix bus to a fuzz box.
- **XMOD:** other Zerosize plugins can move its knobs, and follow its sound.

| TANH 3-BAND: a curve for each band | SETUP, and the back of the unit |
| --- | --- |
| [![The SOUND page with three curves](plugin/docs/sound-bands.png)](https://zerosize-audio.github.io/polysat/#tanh-3-band) | [![The SETUP page](plugin/docs/setup.png)](https://zerosize-audio.github.io/polysat/#setup) |

Get it with [Zerosize Audio Manager](https://github.com/zerosize-audio/manager#install), or from the
[latest release](https://github.com/zerosize-audio/polysat/releases/latest). No DAW has been tried yet:
[say](https://github.com/zerosize-audio/polysat/issues) what you find. The plugin is in
[`plugin`](plugin/README.md), a workspace of its own, so the library stays without dependencies.

## Use the library

```toml
[dependencies]
polysat = { git = "https://github.com/zerosize-audio/polysat" }
```

There are no dependencies. A `Config` is what fixes the latency, and `Params` are the knobs:

```rust
use polysat::{Config, Order, Params, Stereo};

// When the host gives the sample rate. This is the only place that allocates.
let config = Config { order: Order::Seven, ..Config::new(48_000.0) };
let latency = config.latency(); // 113 samples: report it to the host
let mut sat = Stereo::new(config, Params::default());

// For every block, on the audio thread.
let (mut left, mut right) = ([0.0_f32; 512], [0.0_f32; 512]);
sat.set_params(Params { drive_db: 9.0, even: 0.1, cutoff_hz: 150.0, ..Params::default() });
sat.process_block(&mut left, &mut right);

// For a gain-reduction meter: the lowest gain of the leveller since the last look, in dB.
let reduction_db = sat.take_levelling_db();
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
| `Stereo` | left and right with the same settings, one leveller and one make-up gain |
| `MidSide` | mid and side with settings of their own |
| `Config` | the sample rate, the order, the leveller's window and margin, and the smoothing: fixed for the life of a saturator |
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
| `take_levelling_db()`, `make_up_db()` | what the leveller takes and `auto_level` gives, for meters. `MidSide` has them on each of its `channels()` |
| `take_peak()` | how much of the curve's range is in use, from 0 to 1, for a display |
| `latency()` | the delay in samples. It is the same as `Config::latency()` and never changes |

### The knobs

| `Params` | range | default | |
|---|---|---|---|
| `drive_db` | ±120 | 0 | gain into the curve. At 0 dB a full-scale peak would just reach the top of the range. The leveller starts to turn loud passages down some 10 dB below that and holds them `margin_db` below the top however high the drive. The same gain is taken off behind the curve, so quiet signals keep their level |
| `odd` | 0 to 1 | 1 | from a straight line to the full curve |
| `even` | ±0.5 | 0 | even harmonics. The sign is their polarity |
| `cutoff_hz` | from 0 | 0 | only what is above it is saturated. 0 saturates everything |
| `sat_gain_db` | up to 120 | 0 | gain of the saturated band |
| `balance` | 0 to 1 | 1 | from the dry signal, delayed to match, to the saturated one |
| `output_db` | up to 120 | 0 | gain of the output |
| `auto_level` | on or off | off | gives back the level that the curve and the leveller take ([section 7](MATH_SPEC.md#7-the-level)) |

Values out of range are clamped, and one that is not a number becomes the default.

| `Config` | default | |
|---|---|---|
| `sample_rate` | | any. Nothing aliases below 0.425 of it: 20.4 kHz at 48 kHz, 18.7 kHz at 44.1 kHz |
| `order` | `Seven` | how hard the curve saturates and what it costs: see below |
| `window_ms` | 2 | the window that the leveller averages over. A longer one is cleaner on dense material, and half of it is latency |
| `margin_db` | 3 | how far below the top of the range a loud sine is held, 0 to 24 dB. Less is louder and harder, more is cleaner, most of all at order 3 |
| `smoothing_ms` | 20 | how long a change of the knobs takes |

To change any of these, make a new saturator, as for a new sample rate.

### Which order

| `Order` | rate | gain at the top | latency at 48 kHz | time per sample |
|---|---|---|---|---|
| `Three` | 4x | −6.8 dB | 110 | 0.19 to 0.20 µs |
| `Seven` (default) | 8x | −9.9 dB | 113 | 0.39 to 0.41 µs |
| `Fifteen` | 16x | −13.0 dB | 115 | 0.87 to 0.92 µs |

A higher order has a sharper knee. The times are for one channel on one core of a cloud server, in scalar
code ([`examples/cost.rs`](examples/cost.rs)). At 48 kHz, order 7 takes 1.9 % of that core.

## Aliasing

40 sines up to 18 kHz at 48 kHz, aliasing below 20 kHz relative to the signal
([`docs/aliasing_by_order.csv`](docs/aliasing_by_order.csv), made by
[`examples/aliasing.rs`](examples/aliasing.rs)):

| drive | order 3 | order 7 | order 15 |
|---|---|---|---|
| 6 dB below the top of the range | −177 dB | −171 dB | −166 dB |
| 6 dB over | −152 dB | −158 dB | −155 dB |
| 12 to 36 dB over | −148 dB | −158 dB | −155 dB |

Far inside the range it is at the floor of the filters, and over the range it stays where it is however
hard the curve is driven. For comparison, $\tanh$ between the same filters at 8x measured −160 dB at 12 dB
of drive, −93 dB at 24 dB and −47 dB at 36 dB on this signal: it is as clean at low drive, for about half
the time per sample, and gets worse without limit. At 24 dB over, $\tanh$ needs 16x to be as clean as
order 3 is at 4x, at about twice the time, and at 36 dB over it is at −69 dB at 16x
([`docs/comparison.csv`](docs/comparison.csv), [section 11.5](MATH_SPEC.md#115-against-tanh)).

A limiter in front of the curve would keep it in range too, and the first version had one. Its residue
was −77 to −114 dB, because a peak detector is made of `abs`, a maximum and a minimum, and only a
polynomial detector has no images around the multiples of the rate, which no smoothing removes
([section 11](MATH_SPEC.md#11-why-the-detector-is-a-polynomial)).

It does not sound like $\tanh$. The level at the curve is held, so the distortion stays where the order
puts it whatever the drive, and the moving gain is part of the sound.

## Other curves

The crate has two classic saturators beside the polynomial one, for an instrument that offers a choice
([`polysat::tanh`](src/tanh.rs)):

```rust
use polysat::tanh::{TanhConfig, TanhParams, TanhSaturator};

let one = TanhConfig::new(48_000.0);     // tanh over everything, at 8x
let three = TanhConfig::bands(48_000.0); // tanh on three bands, split at 300 Hz and 2.5 kHz
let mut sat = TanhSaturator::new(three, TanhParams { drive_db: 12.0, ..TanhParams::default() });
let y: f64 = sat.process(0.5);
assert_eq!(sat.latency(), 66);
```

| | polysat, order 7 | `tanh` at 8x | `tanh` on three bands at 8x |
|---|---|---|---|
| aliasing at 12 / 24 / 36 dB of drive | −158 / −158 / −158 dB | −159 / −93 / −47 dB | −163 / −96 / −51 dB |
| 3.5 kHz under a loud 111 Hz at 12 dB: sidebands against the treble | | +1.6 dB | −69.6 dB |
| the same treble against the bass (−19.1 dB going in) | | −24.4 dB | −10.4 dB |
| latency at 48 kHz | 113 | 66 | 66 |
| time per sample | 0.41 µs | 0.20 to 0.26 µs | 0.45 to 0.68 µs |

`tanh` distorts more the harder it is driven, and it aliases more too: nothing holds it in a range. On
three bands a loud bass no longer modulates or buries what plays above it, at three times the `tanh`.
`TanhConfig::oversampling` goes from 2x to 16x and `TanhParams::band_db` drives each band more or less
([`docs/tanh.csv`](docs/tanh.csv), [section 12](MATH_SPEC.md#12-the-tanh-saturators)).

## Status

A first version.

- **The polynomial saturator is in use in an instrument.** The `tanh` saturators are new and have been
  heard only as prototypes.
- **No SIMD**, and the filters do not use their symmetry.
- **Proofs cover the maths, not yet the code.** The bound of the leveller, also while the settings move,
  the theorems on detectors, and the arithmetic of the band limit and of the latency are checked by Lean. The Anneal
  proof of the one integer helper is written and has not been run. [`proofs/README.md`](proofs/README.md)
  lists what is and is not proved.
- **What moving settings add to the spectrum is not measured** ([section 6](MATH_SPEC.md#6-settings-that-move)).

## Layout

- `src/lib.rs`: `Saturator`, `Stereo`, `MidSide`, `Config`, `Params`.
- `src/curve.rs`: the curve and its orders.
- `src/leveller.rs`: the leveller.
- `src/average.rs`: its moving averages.
- `src/level.rs`: the make-up gain.
- `src/tanh.rs`: `tanh`, on everything or on three bands.
- `src/halfband.rs`: the 2x stages.
- `src/verify_targets.rs`: the integer helper that Anneal takes.
- `tests/properties.rs`: the claims of `MATH_SPEC.md` on the shipped code.
- `tests/tanh.rs`: the same for the `tanh` saturators.
- `tests/no_alloc.rs`: the audio path never touches the heap.
- `examples/render.rs` runs a raw file through it, `examples/aliasing.rs` makes the measurements,
  `examples/compare.rs` sets it against `tanh`, `examples/cost.rs` times it, and `examples/tanh.rs`
  measures the `tanh` saturators.
- `plugin/`: the plugin, in a workspace of its own.
- `docs/index.html`: the user guide of the plugin, which `.github/workflows/pages.yml` puts on GitHub Pages.
- `proofs/`: the Lean proofs, those on Mathlib in `proofs/analysis`, and the Anneal specification and proof.

## Credits

The painting on the banner and the social card is by **Anatoliy Griaznov**.

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), as you prefer.
