# Changelog

This project follows [semantic versioning](https://semver.org). Before 1.0, a new minor version may break
the API.

## Unreleased

- First version: `Saturator`, `Stereo`, `MidSide`, `Config`, `Params`, `Curve` and `Order`. Curves of
  order 3, 7 and 15 at 4x, 8x and 16x; a look-ahead ceiling; a one-pole crossover; a dry path delayed to
  match.
- `Config` holds what fixes the latency (sample rate, order, look-ahead) and `Params` the knobs.
  `Config::latency` gives the latency before anything is made.
- `set_params` changes every knob while the sound runs. The settings glide over `Config::smoothing_ms`.
  The drive and the bias travel with the audio through the ceiling's delay, so the bound of the ceiling
  holds while they move, and a straight curve stays a pure delay.
- `process_block` takes `f32` or `f64` in place. `reset` forgets the sound. `take_ceiling_db` is for a
  gain-reduction meter.
- `Params::auto_level` gives back the level that the curve and the ceiling take. It compares the power before
  and behind the curve, and calculates what a new drive, `odd` or `even` will do. `make_up_db` reads the gain.
- `Stereo` has one ceiling for both channels, so a loud side does not move the stereo image. Its meters are
  methods of its own, and `channels` is gone.
- Nothing allocates after `new`, and `tests/no_alloc.rs` checks it. Silence in gives exact zeros out, so
  no state is left with numbers that are slow to compute with.
- Any sample rate. Nothing aliases below 0.425 of it, which is 20.4 kHz at 48 kHz.
- Settings out of range are clamped, and one that is not a number becomes the default.
- Lean proofs, over the rationals and on Lean's core library, of the bound of the ceiling for a threshold
  that moves, and of the arithmetic of the band limit, the bias and the ceiling's delay.
- `verify_targets::ceiling_delay`, with an Anneal specification and proof that have not been run yet.
- `examples/aliasing.rs` makes `docs/aliasing_by_order.csv`.
- Lean proofs that the ceiling's queue gives the minimum of the last `D` release values, that its running
  sums are the sums of their windows, and that the ring returns the value stored `len` pushes ago, on
  models written from the code.
- `Config::leveller_db` replaces the ceiling by a leveller: a gain made from the eighth power of the
  signal, with a polynomial for a detector. It keeps every input in range, and a signal driven 24 dB over
  the range aliases at -148 to -158 dB instead of -77 to -101 dB, at any drive. It has 48 samples less
  latency than the ceiling at 48 kHz. Off by default.
- Lean proofs on Mathlib of the analysis behind section 11, in `proofs/analysis`.
- `examples/compare.rs` sets polysat against `tanh`, `tanh` with ADAA and a hard clipper on the same
  filters.
- Faster: delay lines step without a division and write once, and the moving averages resync from a sum
  kept on the way, so no sample costs more than another. `examples/cost.rs` measures the time per sample.
