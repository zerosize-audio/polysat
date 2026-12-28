# Proofs

| Where | About | Checked by | State |
|---|---|---|---|
| `PolysatProofs.lean` | the maths of `MATH_SPEC.md`, over the rationals | Lean 4.37.1, core library only | checks, no `sorry` |
| `anneal/` | `src/verify_targets.rs`, the shipped Rust code | [Google Anneal](https://github.com/google/anneal) 0.2.0-alpha.19 | **written, not yet run** |
| `analysis/PolysatAnalysis.lean` | the analysis behind section 11: the cosine, sampled exponentials, the corollary's frequency | Lean 4.37.1 with Mathlib 4.37.1 | checks, no `sorry` |

## The Lean proofs

```sh
cd proofs
lake build
```

It takes a few seconds. There is no Mathlib, so there is nothing to download but Lean itself.

| Theorem | Says | `MATH_SPEC.md` |
|---|---|---|
| `box_le`, `box_ge` | a mean lies between the bounds of its values | section 4 |
| `sumRun_eq`, `boxSum_ones` | the running sum is the sum of the window, however often it is computed afresh, from the state after `new` | section 4 |
| `ring_old`, `ring_fill` | a push returns the value stored `len` pushes ago, and the fill before that | section 4 |
| `majorant`, `kernelSum_mono` | a filtered power is at least the power, if the kernel dominates one that reproduces it | section 4 |
| `leveller_bound_always`, `leveller_pos`, `leveller_le_one`, `kernelSum_nonneg` | Theorem 3: the leveller's gain is above 0, at most 1, and keeps every input below θ, for a θ that may move with the settings | sections 4 and 6 |
| `leveller_bound` | the same bound without the sample's own power, where the filtered power is at least the power | section 4 |
| `smoother_on_sum`, `smoother_on_component`, `images_coincide` | Theorem 1 for any finite sum of components: a smoother multiplies the sampled component `D zⁿ` by `H(1/z)`, and two components with the same `z` cannot be told apart | section 11.1 |
| `power_band`, `conv_band` | Theorem 2, (b) ⇒ (a): the `d`-th power of a signal with frequencies up to `A` has none beyond `dA` | section 11.2 |
| `no_high_harmonic_is_polynomial`, `cheb_isPoly`, `chebSum_isPoly` | Theorem 2, (a) ⇒ (b): a detector whose output on `A cos t` is a sum of `cos kt` for `k ≤ N` is a polynomial of degree at most `N` | section 11.2 |
| `smoother_on_component_ring` | Theorem 1 for one component in any commutative ring, so in the complex numbers | section 11.1 |
| `cosine_is_chebyshev`, `cosine_is_cheb` | `cos kt = T_k (cos t)`, from `cos 0 = 1` and the cosine's addition theorem alone, in any commutative ring | section 11.2 |
| `image_unique`, `image_unique_neg` | in the corollary, no other harmonic lands where harmonic `m` is heard | section 11.2 |
| `no_image` | with nothing beyond `D` and `D + W < N`, nothing folds into the band `W` of the control | section 11.2 |
| `power_fold`, `curve_fold` | the fold budgets of the power and of the curve | sections 4 and 11.3 |
| `alignedDelay_spec` | the delay is the smallest that is long enough and makes the latency a whole number | section 5 |
| `fold_floor`, `fold_floor_exact` | degree `2M - 1` at `M` times the rate folds nothing below `fs / 2` | section 1 |
| `blend_mono` | the blend of a line and a monotonic curve is monotonic | section 2 |
| `shift_in_range` | a signal within `1 - \|b\|` stays in the curve's domain after the bias | section 2 |

`leveller_bound_always` is about one sample: with `G (1 + X + S) = 1`, `X` the sample's own power and
`S ≥ 0` the rest of the sum, `G X < 1`. Nothing in it refers to time, so it holds for a threshold that
moves, as long as the curve is given the bias of the sample that the power was taken with (section 6).
`sumRun_eq` shows that the sum a moving average keeps is `boxSum`, so what it returns is `box`.

The look-ahead ceiling of earlier builds, with its theorems (`ceiling_bound`, the queue of its sliding
minimum), is gone from the code and from this file. They are in the history of the repository.

Every theorem depends on Lean's three standard axioms only (`propext`, `Classical.choice`,
`Quot.sound`).

## The analysis proofs

```sh
cd proofs/analysis
lake exe cache get   # Mathlib's prebuilt files
lake build
```

These need Mathlib, as the proofs of EXCO do. They were checked here by building the needed 4,360
modules of Mathlib from source, which took about an hour on two cores; with the cache it is minutes.

| Theorem | Says | `MATH_SPEC.md` |
|---|---|---|
| `cos_nat_mul_eq_cheb`, `cos_add_two` | `cos kt = T_k (cos t)` for the real cosine, from its addition theorem | section 11.2 |
| `no_high_harmonic_is_polynomial` | Theorem 2, (a) ⇒ (b), in full: if `φ (A cos t)` is a sum of `cos kt` for `k ≤ N`, then on `[-A, A]` `φ` is a real polynomial of degree at most `N` | section 11.2 |
| `image_same_samples` | the exponential of frequency `ν + R` has the same samples at the rate `R` as that of frequency `ν` | section 11.1 |
| `samples_are_powers`, `cosine_is_two_exponentials` | the samples of an exponential are the powers `zⁿ`, and a cosine is half the sum of two exponentials | section 11.1 |
| `image_frequency_exists` | the corollary's frequency: for a continuous `H` with `H 0 ≠ 0` there is a `δ ≠ 0` within `W`, with `H δ ≠ 0` and `δ / R` irrational, that keeps the sine below `B` | section 11.2 |

## The Anneal proof

Anneal verifies the compiler's intermediate code (MIR) of `aligned_delay`, which `Saturator::new`
calls. The contract (`anneal/helpers/Spec.lean`): for `shortest`, `fractional` below 2⁶² and
`mask = 2ᵏ - 1` with `k ≤ 62`, the function returns, and its result `d` has

- `shortest ≤ d`,
- `d < shortest + 2ᵏ`,
- `(d + fractional) mod 2ᵏ = 0`.

```sh
cd proofs/anneal
cargo anneal verify --request helpers/request.json --artifacts /tmp/anneal \
  --overwrite-artifacts --receipt-out receipt_helpers.json
python3 check_receipt.py receipt_helpers.json
```

**This has not been run, and there is no receipt.** The specification and every part of the proof
that does not mention the captured MIR type-check against Anneal's own Lean libraries: the
arithmetic of the result (`delayR_eq`, `delay_math`), the typing lemmas and the soundness wrapper.
The three parts that need the capture (`delayExec`, `delay_exact`, `verify`) have not been checked.
`delayTree` was written from the shape of the source, and it has to equal what Anneal's symbolic
execution of the captured MIR returns; if the compiler orders the reads differently, `delayExec`
fails and the list of obligations in `delayTree` and in `delay_exact` has to be reordered to match.
A wrong guess cannot pass.

## Not proved

- **Floating point.** The Lean proofs are over the rationals. `f64` rounds, so the bound of the
  leveller holds for the shipped code up to rounding; the test
  `the_leveller_keeps_every_peak_in_range` covers that, and `Curve::eval` clamps its argument.
- **That the models are the code.** `sumRun` and `ringRun` are written in Lean from the running sum
  of `src/average.rs` and the ring of `src/ring.rs`, statement by statement. Lean checks the models,
  not the compiled Rust. `sumRun` lets the sum be replaced by the true sum of the window at any step;
  that the second sum which the code keeps for that is the sum of the window is not modelled. The
  ring's second, mirrored half, which gives `window` its contiguous slice, is not modelled either.
- **That the code computes the gain of section 4.** `Leveller::process` is short, and it is read
  off the code: three square roots and a reciprocal for the power −1/8.
- **That the curve is monotonic.** `blend_mono` assumes it of `F`. It follows from the slope
  `(1 - u²)ⁿ ≥ 0` on [-1, 1], which needs calculus.
- **The band limit as a statement about signals.** `fold_floor` is its arithmetic. That a
  polynomial of degree `d` widens a band by `d` needs Fourier analysis, and the shipped halfband
  filters are not ideal (section 5 gives their stop band).
- **That the code hands the curve the bias of the sample it is given.** `Core::shape` in
  `src/lib.rs` keeps the bias in a delay line for that. This is read off the code and covered by the
  test `the_leveller_keeps_every_peak_in_range_while_the_settings_move`.
- **The residue of the leveller's gain** (section 11.3) and of moving settings (section 6). The first
  is measured, not bounded. The second is not measured.
- **The two files are not one development.** `PolysatProofs.lean` proves Theorem 1's algebra over
  the rationals and over any commutative ring, and `analysis/PolysatAnalysis.lean` proves that sampled
  exponentials are such powers `zⁿ` in the complex numbers. Nothing instantiates the one with the
  other; they meet in `MATH_SPEC.md`.
- **The corollary of section 11.2 as one theorem.** Its pieces are proved: the frequency exists
  (`image_frequency_exists`), the harmonic is heard there (`image_same_samples`), and no other
  harmonic lands there (`image_unique`). That the detector has a harmonic above `N` to begin with,
  and the assembly of the pieces, are on paper.
- **Theorem 4.** That a polynomial bounded on the line is constant is classical and is not
  formalised.
- **The Anneal proof**, until it is run.
