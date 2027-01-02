# Changelog

This project follows [semantic versioning](https://semver.org). Before 1.0, a new minor version may break
the API.

## Unreleased

- `auto_level` keeps the level at high drive. At 60 dB it was up to 8 dB too quiet.
- `auto_level` follows a drive that is turned while drums play. The level could fall by 20 dB and take many
  seconds to come back.
- Plugin: a CLAP host that loads a project on another thread while the editor is open no longer crashes.
- Plugin: on Windows the host gets the keys that the editor does not use, such as its shortcuts.

## 0.1.4

- Plugin: on macOS 11, 12 and 13 opening the editor no longer ends the host.
- Plugin: on macOS file dialogs open on the host's window.
- Plugin: on Linux closing the editor no longer crashes hosts.
- Plugin: the VST3 no longer crashes in hosts that handle window messages while the editor changes a parameter.
- Plugin: the window stays still while its corner is held.

## 0.1.3

- Plugin: on macOS a window that opens again after a resize fills the host's window.
- Plugin: the header and the tab bar lie on bands of a slightly different colour, with one line at each.
- Plugin: no window opens at a size that the host refused.

## 0.1.2

- Plugin: every Polysat opens at the window size you chose last, in any project. Dragging the edge of the window counts too.

## 0.1.1

- Plugin: on macOS the editor no longer stops moving until the pointer does.

## 0.1.0

- The plugin in `plugin`: the three saturators as a CLAP, VST3 and Audio Unit effect.
- First version: `Saturator`, `Stereo`, `MidSide`, `Config`, `Params`, `Curve` and `Order`. Curves of
  order 3, 7 and 15 at 4x, 8x and 16x; a leveller that keeps the signal in the curve's range; a one-pole
  crossover; a dry path delayed to match.
- The leveller is a gain made from the eighth power of the signal, with a polynomial for a detector. It
  keeps every input in range, and a signal driven 6 to 36 dB over the range aliases at -148 to -158 dB,
  whatever the drive. `Config::margin_db` sets where a loud sine is held and `Config::window_ms` the
  window that it averages over.
- **Removed:** the look-ahead ceiling that earlier builds had, with `Params::release_ms`,
  `Config::lookahead_ms` and `Config::leveller_db`. `take_ceiling_db` is now `take_levelling_db`, and
  `verify_targets::ceiling_delay` is `aligned_delay`. The latency at 48 kHz went from 158, 161 and 163
  samples to 110, 113 and 115. `MATH_SPEC.md`, section 9, says what the ceiling measured.
- `Config` holds what fixes the latency (sample rate, order, window) and `Params` the knobs.
  `Config::latency` gives the latency before anything is made.
- `set_params` changes every knob while the sound runs. The settings glide over `Config::smoothing_ms`.
  The drive and the bias travel with the audio through the leveller's delay, so its bound holds while
  they move.
- `process_block` takes `f32` or `f64` in place. `reset` forgets the sound. `take_levelling_db` is for a
  gain-reduction meter.
- `Params::auto_level` gives back the level that the curve and the leveller take. It compares the power
  before and behind the curve, and calculates what a new drive, `odd` or `even` will do. `make_up_db`
  reads the gain.
- `Stereo` has one leveller for both channels, so a loud side does not move the stereo image.
- Nothing allocates after `new`, and `tests/no_alloc.rs` checks it. Silence in gives exact zeros out, so
  no state is left with numbers that are slow to compute with.
- Any sample rate. Nothing aliases below 0.425 of it, which is 20.4 kHz at 48 kHz.
- Settings out of range are clamped, and one that is not a number becomes the default.
- Lean proofs, over the rationals and on Lean's core library, of the leveller's bound, the theorems on
  detectors, the arithmetic of the band limit, the bias and the leveller's delay, and of the running sums
  and the ring on models written from the code. Lean proofs on Mathlib of the analysis behind section
  11, in `proofs/analysis`.
- `verify_targets::aligned_delay`, with an Anneal specification and proof that have not been run yet.
- `examples/aliasing.rs` makes `docs/aliasing_by_order.csv`, `examples/compare.rs` sets polysat against
  `tanh`, `tanh` with ADAA and a hard clipper on the same filters, and `examples/cost.rs` measures the
  time per sample.
- Delay lines step without a division and write once, and the moving averages resync from a sum kept on
  the way, so no sample costs more than another.
- `polysat::tanh`: two classic saturators beside the polynomial one. `TanhConfig::new` is `tanh` at 2x to
  16x, and `TanhConfig::bands` is `tanh` on three bands of a Linkwitz-Riley crossover that sums to an
  all-pass. They alias as `tanh` does; `examples/tanh.rs` makes `docs/tanh.csv`.
- `take_peak` reads how much of the curve's range is in use and starts measuring afresh, for a display.
  `TanhSaturator::take_peaks` does so for the `tanh` of each band.
- `plugin/`: Polysat as a CLAP, VST3 and Audio Unit effect with an editor, all three
  saturators, 26 presets, undo and XMOD.
- **Fixed:** `reset` no longer forgets the level that `auto_level` has learnt. The make-up gain used to
  start again from 0 dB and rise by all of its size within the first milliseconds of the next note, which
  cracked when a host's transport started.
