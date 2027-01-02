# The maths of polysat

Frequencies in kHz are for a sample rate of 48 kHz unless a formula says otherwise. At another rate
$f_s$, read 20 kHz as $0.425 f_s$: 18.7 kHz at 44.1 kHz and 40.8 kHz at 96 kHz. Section 10 says which
statements are checked by Lean and which are not.

## 1. Why it cannot alias

Let the input be sampled at $f_s$ and interpolated to $M f_s$. An ideal interpolator leaves it
band-limited to $B = f_s/2$.

**A polynomial widens the band by its degree.** A product of two signals has the convolution of their
spectra, so $x^k$ is band-limited to $kB$, and a polynomial of degree $D$ to $DB$.

**Sampling folds what is above half the rate.** At the rate $M f_s$ a component at $f \le M f_s$ comes
out at $\min(f, M f_s - f)$. The lowest place that anything above $M f_s/2$ can land is therefore
$M f_s - DB$.

Take $D = 2M - 1$:

$$M f_s - (2M-1)\frac{f_s}{2} = \frac{f_s}{2}.$$

So a polynomial of degree $2M-1$, evaluated at $M$ times the sample rate, puts nothing below $f_s/2$
that was not meant to be there. The decimator then removes what is above $f_s/2$.

With the order $n = M - 1$ the curve has degree $2n+1$:

| `Order` | $n$ | degree | rate |
|---|---|---|---|
| `Three` | 3 | 7 | 4x |
| `Seven` | 7 | 15 | 8x |
| `Fifteen` | 15 | 31 | 16x |

The filters are not ideal, which changes two things:

- The first halfband (section 5) passes up to $0.425 f_s$ and stops from $0.575 f_s$. What the curve
  folds into $[0.5, 0.575] f_s$ is only partly removed and lands in $[0.425, 0.5] f_s$. The claim is
  therefore *nothing below 20 kHz*, not *nothing below 24 kHz*.
- Their stop-bands are designed for about 125 dB, so that is the floor.

Measured on 40 sines up to 18 kHz with the peak 6 dB below the top of the curve's range, the aliasing
below 20 kHz is −177, −171 and −166 dB for orders 3, 7 and 15 (`docs/aliasing_by_order.csv`). Driven
36 dB over the range it is −148, −158 and −155 dB (section 11.4). The test
`nothing_aliases_at_any_drive` holds every order below −140 dB from 6 dB below the range to 48 dB over.

## 2. The curve

$$F_n(u) = \int_0^u (1-t^2)^n\,dt = \sum_{k=0}^{n} \binom{n}{k}\frac{(-1)^k}{2k+1}\,u^{2k+1}.$$

On $|u| \le 1$:

- it is odd, and its slope $(1-u^2)^n$ is never negative, so it is monotonic;
- the slope is 1 at the origin: small signals pass unchanged;
- the slope and its next $n-1$ derivatives are zero at $u = \pm 1$: it arrives flat at the top;
- $F_n(1) = \dfrac{(2n)!!}{(2n+1)!!}$.

| $n$ | $F_n(1)$ | gain at the top | 3rd | 5th | 7th |
|---|---|---|---|---|---|
| 3 | 0.4571 | −6.8 dB | −14.0 dB | −28.0 dB | −47.8 dB |
| 7 | 0.3183 | −9.9 dB | −11.7 dB | −20.6 dB | −30.4 dB |
| 15 | 0.2233 | −13.0 dB | −10.6 dB | −17.2 dB | −23.5 dB |

The harmonics are of a sine that just fills the range, relative to its fundamental.

Since $(1-t^2)^n \approx e^{-nt^2}$,

$$F_n(u) \approx \frac{\sqrt{\pi}}{2\sqrt{n}}\,\operatorname{erf}(\sqrt{n}\,u).$$

The family is an error-function saturator cut off where its harmonics would alias. A higher order has a
sharper knee and costs twice the rate.

The controls blend and shift it:

$$T(v) = (1-o)\,v + o\,F_n(v), \qquad S(u) = T(u + b) - T(b).$$

$o$ is `odd` and $b$ is `even`. $T$ is monotonic for $0 \le o \le 1$, so $S$ is too. A non-zero $b$
moves the signal off the centre of an odd curve, which adds even harmonics without raising the degree:
with $b = 0.1$ a sine that fills the range has its 2nd harmonic at −21, −20 and −19 dB for orders 3, 7
and 15. $S$ is valid for $|u| \le 1 - |b|$.

A shifted curve turns part of the signal into DC. While $b \ne 0$ a first-order high-pass at 5 Hz
follows the curve. It is linear and at the top rate, so it adds nothing to section 1.

A polynomial is not bounded outside that range. Section 4 keeps the signal inside it.

## 3. The crossover

At the top rate, a one-pole low-pass $L$ splits the signal:

$$x_\text{low} = Lx, \qquad x_\text{high} = x - Lx.$$

The two always sum to $x$. Only $x_\text{high}$ is driven into the curve; $x_\text{low}$ is delayed by
the leveller's delay and added back. With `cutoff_hz = 0` there is no split: $x_\text{low}$ drains to
zero with a 20 Hz pole, and the two still sum to $x$ while it does.

With a straight curve ($o = 0$) the whole chain is a pure delay. The test
`a_straight_curve_far_below_the_range_only_delays` holds the difference below −100 dB with and without
the split.

One pole is the simplest split whose two halves sum back to the input exactly.

## 4. The leveller

A polynomial is not bounded, so something in front of the curve has to keep the signal inside
$[-\theta, \theta]$, where $\theta = 1 - |b|$. Here it is a gain whose detector is a polynomial too.
Section 11 says why that matters. Section 6 lets $b$, and with it $\theta$, move: $\theta[n]$ is the
threshold that belongs to the sample $x[n]$.

With $p = 4$, a positive kernel $K$ of sum 1 (four moving averages, $4L-3$ samples long, delay
$\Delta = 2(L-1)$) and a constant $c$, let $u[n] = (x[n]/\theta[n])^{2p}$ and

$$g[n] = \Big(1 + u[n - \Delta] + c \sum_k K[k]\,u[n-k]\Big)^{-1/2p},\qquad y[n] = g[n]\;x[n - \Delta].$$

$c = 10^{2p\mu/20}\cdot\frac{128}{35}$, where $\mu$ is `Config::margin_db` and $\frac{35}{128}$ is the
mean of $\sin^8$: a loud sine comes out $\mu$ dB below $\theta$, at any level. The test
`a_loud_sine_lands_at_the_margin` holds that within 0.1 dB at 20 and 60 dB of drive.

**Theorem 3.** For every input, $0 < g[n] \le 1$ and $|y[n]| < \theta[n-\Delta]$.

*Proof.* $(y/\theta)^{2p} = u[n-\Delta]\,g^{2p} = u[n-\Delta] / (1 + u[n-\Delta] + cS)$ with
$S \ge 0$. ∎ (Lean: `leveller_bound_always`, `leveller_pos`, `leveller_le_one`.)

The sample's own power in the sum is what makes this hold without a hypothesis. Without it the
bound needs the mean power over the window to be at least the power, which a click violates. The
test `the_leveller_keeps_every_peak_in_range` drives it up to 120 dB over at every order, with a
margin of 0 and of 3 dB, and on clicks and bursts.

**The detector has no image at 8x and 16x.** It is the polynomial $u^{2p}$, of degree 8. By the
corollary of section 11.2 it has none where $8B \le R/2$ at the top rate $R$, which is the whole band
$B = f_s/2$ at $M = 8$ and 16. At 4x it holds up to $f_s/4$. Above that the images of the mean are at
$R - 8B$ or higher, where four averages of 2 ms are more than 140 dB down, but the sample's own
power is not filtered, and the residue at order 3 is higher for it (section 11.4).

**What it does to the level.** The gain is below 1 for every sound and close to 1 for quiet ones.
By the formula, with a margin of 3 dB, a sine 10 dB below $\theta$ loses 0.002 dB, one 6 dB below it
0.07 dB, and one at $\theta$ comes out 3 dB below it. From there on the output stays where it is and
the gain falls with the drive. A sound with a higher crest than a sine has a lower mean power for
its peak, so it lands closer to $\theta$, and the margin is what keeps its peaks out of the flattest
part of the curve.

**What it costs.** Half the window is latency: $\Delta$ at the top rate, which with the filters
gives 110, 113 and 115 samples at 48 kHz for orders 3, 7 and 15 and the default window of 2 ms. The
window is its only time constant, so there is no release time to set. And the gain is not
band-limited: section 11.3 says what is known about that, and section 11.4 what was measured.

## 5. The filters

Each 2x stage is a halfband: a Kaiser-windowed sinc with $2m$ taps on the odd samples,

$$c_k = \operatorname{sinc}(d_k)\,\frac{I_0\big(\beta\sqrt{1-(d_k/m)^2}\big)}{I_0(\beta)}, \qquad
d_k = k - m + \tfrac12,\quad k = 0,\dots,2m-1,$$

with $\beta = 13$ and $m = 28, 8, 6, 5$ from the sample rate upwards. The interpolator passes the input
through on the even samples and makes the odd ones with $c$. The decimator is the same filter.

The interpolator delays by $m$ input samples and the decimator by $m-1$ output samples. With $S$ stages
and the leveller's delay $\Delta$ at the top rate, the latency in samples is

$$2m_0 - 1 + \frac{1}{2^S}\Big(\Delta + \sum_{i=1}^{S-1} (2m_i - 1)\,2^{S-i}\Big).$$

$\Delta$ is the smallest value, not below $2(L-1)$, that makes this a whole number; the few samples
more leave the window that much off centre. At 48 kHz with a window of 2 ms the latency is 110, 113
and 115 samples for orders 3, 7 and 15. The dry path is delayed by the same
number, so `balance` mixes two signals that are in phase. The latency depends on the sample rate, the
order and the window only, which is why those three are fixed when a saturator is made
(`Config`) and everything else may move (`Params`).

The filters are designed relative to the sample rate. At any rate the first one passes up to
$0.425 f_s$, so that is where the claim of section 1 ends.

## 6. Settings that move

`Saturator::set_params` sends every setting to a new value along a straight line of
`Config::smoothing_ms`. The drive $d$, the bias $b$, `odd`, the gain behind the curve and the
coefficient of the crossover move at the top rate; `balance` and the gain of the output at the sample
rate. Gains in dB move in straight lines of the gain itself.

Two of them are used twice, $\Delta$ samples apart, and the second use takes the value of the first:

- **The drive.** The sample $x[n-\Delta]$ went into the leveller as $d[n-\Delta]\,x_\text{high}[n-\Delta]$.
  Behind the curve it is divided by $d[n-\Delta]$, the drive that it was measured with. With a
  straight curve and far below the range, where the gain is 1, the saturated band is then
  $x_\text{high}[n-\Delta]$ exactly, whatever the drive does. The test
  `a_straight_curve_far_below_the_range_only_delays_while_the_settings_move` holds that below −100 dB
  while the drive and the crossover jump every 64 samples.
- **The bias.** The leveller measured $x[n-\Delta]$ against $\theta[n-\Delta] = 1 - |b[n-\Delta]|$, and
  Theorem 3 is $|g[n]\,x[n-\Delta]| < \theta[n-\Delta]$. So the curve at time $n$ uses $b[n-\Delta]$, and
  its argument $g[n]\,x[n-\Delta] + b[n-\Delta]$ stays in $[-1, 1]$. The test
  `the_leveller_keeps_every_peak_in_range_while_the_settings_move` drives it up to 40 dB over while
  everything moves, with and without smoothing.

The crossover's two halves sum to $x$ for any sequence of coefficients, because the low band that is
subtracted is the one that is added back.

A moving drive or bias is one more signal that multiplies or shifts the input of the curve, so, like
the leveller's gain, it widens the band by its own. A line of 20 ms has next to nothing above a few
hundred Hz. This is not measured.

## 7. The level

The curve and the leveller take level: once a passage is loud enough to be levelled, more drive no
longer makes it louder at the curve, and the drive is taken off again behind it.
`Params::auto_level` gives the level back in two parts.

**The follower.** Let $x_h$ be the saturated band before the drive and $s$ the same band behind the curve,
with the drive taken off again. Both are at the top rate and at the same delay. Their powers are averaged
with a time constant of 3 s,

$$P_x \leftarrow P_x + \kappa\,(x_h^2 - P_x), \qquad P_s \leftarrow P_s + \kappa\,(s^2 - P_s),$$

and the make-up gain is

$$m = \sqrt{\frac{P_x^2 + \varepsilon^2}{P_x P_s + \varepsilon^2}}.$$

Both averages start from zero, so their quotient is the quotient of the energies so far and needs no time
to settle. $\varepsilon = 5 \cdot 10^{-8}$, a level of −73 dB of full scale: where $P_x$ is far above it
$m = \sqrt{P_x/P_s}$, and below it $m$ goes to 1, so silence is not turned up. Only the sound before the
curve is held against $\varepsilon$. At 60 dB of drive a full-scale sound leaves a $P_s$ near $10^{-8}$,
and $\sqrt{(P_x + \varepsilon)/(P_s + \varepsilon)}$, which earlier versions had, fell 4.5 to 7.6 dB
short of it on drums.

**The prediction.** After a change of the drive, `odd` or `even`, $P_s$ still remembers the old settings.
So $P_s$ is multiplied by the factor that the change is expected to put on it, over the time that the
settings take to arrive. It comes from a closed form for the power behind the curve. For the drive $d$
and a peak $A$, let $\lambda = dA/\theta$ and $a = \theta\,\min\big(1,\ \lambda\,(1 + c\,\mu_8\lambda^8)^{-1/8}\big)$,
which is what the leveller of section 4 lets through of a steady signal. Write the curve as a polynomial of the
normalised signal $w = u/a$, $S(aw) = \sum_j c_j w^j$. Then

$$\frac{P_s}{P_x} = \frac{\nu}{(dA)^2}\Big(\sum_{i,j} c_i c_j\,\mu_{i+j} - \big(\sum_i c_i\,\mu_i\big)^2\Big),
\qquad \mu_{2k} = \prod_{j=0}^{k-1}\frac{2j+1}{\nu + 2j},\quad \mu_{2k+1} = 0.$$

$\mu_i$ are the moments of an amplitude on $[-1, 1]$ with the density $\propto (1-w^2)^{(\nu-3)/2}$, whose
peak power is $\nu$ times its mean power. A sine is $\nu = 2$, for which the form is exact; the test
`the_formula_is_the_average_over_a_sine` holds it within 0.001 dB of a direct average. The shipped value is
$\nu = 4$, or 6 dB. The square of the mean is what the high-pass of section 2 takes out.

One $A$ does not describe drums: the hits are pressed where their tails are not, and a knob is often turned
between two hits. So the follower keeps the energy before the curve of the last 3 s in 16 levels, 6 dB
apart. Every millisecond what came is filed under the level of the last 10 ms, split between the two
nearest levels. With $E_k$ the energy in the level whose peak is $A_k$, and $r(d, A)$ the quotient above,
the factor is

$$\frac{\sum_k E_k\, r(d_{\text{new}}, A_k)}{\sum_k E_k\, r(d_{\text{old}}, A_k)}.$$

The test `auto_level_keeps_the_level` holds the change of level within 1 dB on decaying notes at
three levels and 6 to 36 dB of drive, at every order, and `auto_level_meets_a_new_drive_at_once`
within 2.5 dB from 50 ms after a jump of the drive. `auto_level_keeps_the_level_of_drums_at_any_drive`
holds it within 1 dB on short hits at 24 to 60 dB, and
`auto_level_follows_a_drive_that_is_turned_during_drums` within 2.5 dB in every second while the drive is
turned by 24 or 42 dB. On six drum recordings and patterns at −20 dB, at order 7, with the drive turned over
2.5 s from 18 to 42, 36 to 60, 60 to 18 and 36 to 6 dB, the largest change of level was 1.4 dB in the first
1.5 s after the turn and 0.7 dB from 5.5 s after it. It was 7.9 and 7.0 dB with the earlier $m$ and one $A$
from the last 50 ms.

What is left is the compression itself: the follower matches energy over seconds, so a quiet tail is
louder than it was and an attack softer.

`reset` forgets the sound and keeps $P_x$ and $P_s$. Emptied, they would be found again from the first
milliseconds of the next sound, and $m$ would move by all of its size while they play: at 24 dB of
drive it rose from 0 to 15.6 dB within a millisecond of a note's start and reached 21 of its 22.4 dB
after 10 ms. A host resets when its transport starts, so that was heard at the start of playback. A new
saturator still has the level to learn. The test `reset_keeps_the_level_that_auto_level_has_learnt` holds
$m$ within 0.5 dB through the first note after a reset.

$m$ multiplies the signal at the top rate, before the decimators. The test `auto_level_does_not_alias`
holds the aliasing below −140 dB with it. At order 7 and 12 dB of drive it measured −153 dB with it
and −158 dB without.

## 8. Two channels

`Stereo` runs left and right through one leveller. The powers $u$ of section 4 are added over the
channels, so the sum is at least each channel's own and Theorem 3 holds for both. The gain is the same
for both, and so is the make-up gain, which compares the sum of their powers. Only the curve treats the
channels differently. A sound in both channels has twice the power of the same sound in one, so it is
held up to 0.75 dB lower.

`MidSide` runs one `Saturator` on $(L+R)/2$ and one on $(L-R)/2$ and returns their sum and difference.
Both are made from the same `Config`, so they have the same latency. Each has a leveller and a make-up gain
of its own, so with `auto_level` the width stays about what it was.

## 9. What was tried and dropped

**Cancelling complex-time poles.** The out-of-band energy of $\tanh(x(t))$ comes from its poles at the
complex times $t_p$ where $x(t_p) = \pm i(k - \tfrac12)\pi$. The part of the pole term
$1/\big(x'(t_p)(t - t_p)\big)$ above a Gaussian band edge of width $\sigma$ at Nyquist has a closed form,
and subtracting it from the naive samples gives

$$y[n] = \tanh x[n] - \sum_p 2\operatorname{Re}\frac{e^{-i\pi u - \sigma^2u^2/2}}{x'(t_p)\,u},
\qquad u = n - t_p.$$

With the poles of a sine known analytically this matches the ideal low-pass to −149 dB at the sample
rate, and a finder that takes all roots of a local polynomial reaches −100 dB on signals below 8 kHz.
On broadband signals it failed: a loud signal up to 18 kHz has 15 to 43 poles per sample, each costing
about 750 ns, and the poles found from samples were wrong (−32 to −54 dB against −127 to −144 dB for 8x
oversampling). It remains exact and cheap where the input is a known analytic signal, such as an
oscillator's sine.

**A look-ahead ceiling.** The first version kept the signal in range with a peak limiter: the level
of each sample (with a parabola through a peak and its neighbours), the gain that it needs, an instant
attack and an exponential release, a minimum over the look-ahead, and four moving averages. Its bound
$|g[n]\,x[n-D]| \le \theta$ was proved, and at rest it left the curve exact. While it moved it left a
residue: on 40 sines driven 6 to 24 dB over the range, −77 to −80 dB at order 3, −91 to −99 dB at
order 7 and −101 to −114 dB at order 15. With the curve behind it, it also sounded much like any
limiter in front of a soft clipper: on a drum loop at 24 dB of drive, its output and that of $\tanh$
at 8x differed by −29 dB. The leveller of section 4 took its place, with 44 to 48 samples less latency.

**A band-limited kernel for that ceiling's gain.** A Dolph-Chebyshev kernel of the same length as the
four moving averages, 140 dB down beyond 2.7 kHz, in their place. It cost one multiplication per tap
(5 µs per sample at order 7) and the residue did not move by 0.1 dB, at any order or drive. Section 11
says why.

**A fourth power for the detector.** Cheaper by one square root per sample, and worse: −134 dB where
the eighth power has −148 dB at order 3, and 1 to 2 dB worse at orders 7 and 15.

**A degree-7 curve alone.** With nothing in front, a curve clamped at the top of its range aliases as
badly as $\tanh$ once the signal is 6 dB over (−106 dB against −102 dB at 4x).

## 10. What is proved

[`proofs/`](proofs/README.md) holds Lean proofs, over the rationals, of:

- Theorem 3 of section 4: the leveller's gain is above 0, at most 1, and keeps every input below
  $\theta$, for a threshold that moves; and that a filtered power is at least the power under a
  dominating kernel;
- the arithmetic of the band limit of section 1: $M f_s - (2M-1)B \ge f_s/2$ for $B \le f_s/2$;
- that the blend $T$ of section 2 is monotonic if $F_n$ is, and that the bias keeps the signal in
  $[-1, 1]$;
- that the running sums and the ring of the moving averages, as models written from the code,
  compute the means of section 4;
- for section 11: Theorem 1 for any finite sum of components; both directions of Theorem 2, on
  coefficients and with the Chebyshev polynomials given by their recurrence; that nothing then folds
  into the control's band; and the arithmetic of the two fold budgets;
- on Mathlib ([`proofs/analysis/`](proofs/analysis/PolysatAnalysis.lean)): $\cos kt = T_k(\cos t)$ and with it
  Theorem 2, (a) ⇒ (b), for real polynomials; that an image has the same samples; and that the
  frequency of the corollary exists;
- that the leveller's delay is the smallest that is long enough and makes the latency of section 5 a
  whole number.

The last is also specified for Google Anneal on the compiled code of `aligned_delay`. That proof is
written and has not been run.

Not proved: anything about `f64` rounding; that the Lean models of the running sums and the ring are
the compiled code; that $F_n$ is monotonic; the band limit as a statement about signals, with the
shipped filters; the assembly of the corollary of section 11.2 from its proved pieces; Theorem 4;
and how fast the spectrum of the leveller's gain falls, which is measured.

## 11. Why the detector is a polynomial

The leveller of section 4 reads the level with a polynomial, where a limiter reads peaks. This section
says why a peak detector leaves a residue when its gain moves, and proves which detectors cannot.

Throughout, $R = M f_s$ is the top rate, and a signal $x_c(t)$ is a finite sum of sinusoids with
frequencies up to $B$. Its samples are $x[n] = x_c(n/R)$. A *detector* is a function $\phi$ applied
to each sample, and a *smoother* is a filter $h$ on the result, with the frequency response
$H(\nu) = \sum_k h[k]\,e^{-2\pi i \nu k / R}$, which has the period $R$. Together they give the control
signal $c[n] = \sum_k h[k]\,\phi(x[n-k])$ that a gain is made from.

### 11.1 Images pass the smoother

**Theorem 1.** Write the detector's output in continuous time as a sum of exponentials,
$\phi(x_c(t)) = \sum_m D_m\,e^{2\pi i \nu_m t}$ with $\sum |D_m| < \infty$. Then

$$c[n] = \sum_m H(\nu_m)\,D_m\,e^{2\pi i \nu_m n / R}.$$

A component at $\nu_m$ is heard in the samples at $\nu_m - qR$, the nearest image, and its gain is
$H(\nu_m) = H(\nu_m - qR)$: the gain that the smoother has *there*, in its pass band, not the gain
that a continuous-time filter would have at $\nu_m$.

*Proof.* $c[n] = \sum_k h[k] \sum_m D_m e^{2\pi i \nu_m (n-k)/R}
= \sum_m D_m e^{2\pi i \nu_m n/R} \sum_k h[k] e^{-2\pi i \nu_m k/R}$, and the sums may be exchanged
because both converge absolutely. $H$ has the period $R$. ∎ (Lean, for any finite sum of components: `smoother_on_sum`, `images_coincide`; for one component
in any commutative ring, so in the complex numbers: `smoother_on_component_ring`.)

So a smoother at the rate $R$ cannot remove what the detector puts near a multiple of $R$. This is
why a Dolph-Chebyshev kernel in the look-ahead ceiling changed nothing (section 9).

*Checked.* A 12.03 kHz sine at 384 kHz through $\phi = |\cdot|$ and four moving averages of 2 ms.
The harmonics $2k$ of $|\sin|$ have the amplitude $4 / (\pi(4k^2-1))$; the theorem folds each and
weighs it with $H$. Predicted aliased control: −77.9 dB. Measured: −77.9 dB. With the Chebyshev
kernel: −72.3 dB predicted and measured. With $\phi(u) = u^8$: −274 dB, the floor
([`docs/detector_theorem_check.csv`](docs/detector_theorem_check.csv)).

### 11.2 Only a polynomial detects without images

**Theorem 2.** Let $\phi$ be a function on $[-A_0, A_0]$ and $N \ge 0$. These are equivalent:

- (a) for every $A \le A_0$, $\phi(A\cos t)$ has no harmonic above the $N$-th: there are $c_0, \dots, c_N$
  with $\phi(A \cos t) = \sum_{k \le N} c_k \cos kt$ for all $t$;
- (b) $\phi$ is a polynomial of degree at most $N$ on $[-A_0, A_0]$.

*Proof.* (b) ⇒ (a): $\cos^k t$ has no harmonic above the $k$-th (Lean, on coefficients: `power_band`).
(a) ⇒ (b): $\cos kt = T_k(\cos t)$ with the Chebyshev polynomial $T_k$, of degree $k$. So (a) for
$A = A_0$ says $\phi(A_0 u) = \sum_{k \le N} c_k T_k(u)$ for every $u = \cos t$, that is, on $[-1, 1]$,
and the right side is a polynomial of degree at most $N$. ∎ (Lean: `no_high_harmonic_is_polynomial`,
with $T_k$ defined by its recurrence. On Mathlib, for the real cosine and real polynomials:
`PolysatAnalysis.no_high_harmonic_is_polynomial`, with `cos_nat_mul_eq_cheb` for
$\cos kt = T_k(\cos t)$.)

If "no harmonic above the $N$-th" is read instead as "the Fourier coefficients beyond $N$ vanish",
the two readings agree for continuous $\phi$ by Fejér's theorem. The proof here does not need it.

**Corollary (the dichotomy).**

1. *A polynomial detector of degree $d$ has no image where $dB \le R/2$,* and for $dB > R/2$ its images
   lie at $R - dB$ or above in the samples, where they meet the gain $H$ has there. For any
   sum of sinusoids up to $B$, $\phi(x_c)$ has frequencies up to $dB$ only; apply Theorem 1. (Lean:
   `power_band`, `no_image`.)
2. *Every other detector has images that no smoother removes.* Let $\phi$ not be a polynomial on
   $[-A_0, A_0]$, and let $\phi(A \cos t)$ be a cosine series $\sum_k c_k \cos kt$ with
   $\sum |c_k| < \infty$ for each $A \le A_0$, as Theorem 1 assumes. Let $B > 0$, $W > 0$, and let $H$
   be continuous with $H(0) \ne 0$. Then there is a sine $A\cos(2\pi f t)$ with $A \le A_0$ and
   $f \le B$ whose control signal has a component at a frequency $\delta$, $0 < |\delta| \le W$, that
   is not a harmonic of $f$.

   *Proof.* Let $N \ge R/B$. $\phi$ is not a polynomial of degree at most $N$, so by Theorem 2
   there is an $A \le A_0$ for which $\phi(A \cos t)$ is not a sum of $\cos kt$ with $k \le N$: its
   series has a $c_m \ne 0$ with $m > N \ge R/B$. Take $\delta \ne 0$ with $|\delta| \le W$,
   $H(\delta) \ne 0$, $\delta / R$ irrational and $(R + \delta)/m \le B$, and let $f = (R+\delta)/m$.
   Harmonic $m$ lies at $R + \delta$, so by Theorem 1 it is in the samples at $\delta$ with the
   amplitude $|H(\delta)\,c_m| / 2 \ne 0$. No other harmonic $m'$ lands at $\pm\delta$:
   $m' f - q R = \pm\delta$ gives $R\,(m' - qm) = \delta\,(\pm m - m')$, and $\delta / R$ is irrational,
   so $m' = \pm m$. ∎ (Lean: `image_unique`, `image_unique_neg`; that such a
   $\delta$ exists: `PolysatAnalysis.image_frequency_exists`.)

   The series of a Lipschitz detector such as `abs` converges absolutely (Bernstein), and for `abs`
   it is explicit: $|\cos t| = \frac{2}{\pi} + \frac{4}{\pi}\sum_{k \ge 1} \frac{(-1)^{k+1}}{4k^2 - 1}\cos 2kt$.

`abs`, a maximum, a minimum, a division by the level and a comparison with a threshold are not
polynomials. So every peak detector made of them aliases in its control path at every rate, and
smoothing does not help. That was the residue of the look-ahead ceiling (section 9).

**Theorem 4 (a bounded curve aliases at every rate).** Let $\phi$ be a memoryless curve, not
constant, with $|\phi(u)| \le \theta$ for all $u$, and with a cosine series as in the corollary. Then
for every $N$ there is a sine $A \cos t$ for which $\phi(A\cos t)$ has a harmonic above the $N$-th.
So for every oversampling factor $M$ there is a sine below $B$ that aliases.

*Proof.* A polynomial that is bounded on the whole line is constant, so $\phi$ is not a polynomial
of any degree on the line, and so not on $[-A_0, A_0]$ for $A_0$ large enough. Theorem 2 gives the
sine, and the corollary the alias. ∎

This is why the design has two parts. A curve that keeps a band limit is a polynomial, and a
polynomial is not bounded: it needs something in front that keeps the signal in its range. That
something is bounded, so it cannot be a polynomial either, and its spectrum does not end. What can
be chosen is where the unbounded spectrum sits. In $\tanh$ it sits in the curve, at the speed of the
signal. Here it sits in a gain that moves at the speed of a 2 ms window.

### 11.3 What is not proved

The gain is not band-limited. It is an analytic function of band-limited signals, so the spectrum of
$y$ falls quickly and does not end, as that of $\tanh$ does not. What folds below 20 kHz is what the
curve's output still holds beyond $R - 20\,\text{kHz}$. The difference from $\tanh$ is that the fast
part of the gain, the sample's own power, is small against the mean except on a peak far above it,
so the spectrum falls fast at any drive. That is measured, not proved. A bound from the part of the
gain beyond $(R - f_c)/d - B$ holds and is far from sharp (−96 dB where −245 dB was measured).

### 11.4 Measured

40 sines up to 18 kHz at 48 kHz, as in section 1, with the shipped filters; aliasing below 20 kHz
against the signal, at the default margin of 3 dB
([`docs/aliasing_by_order.csv`](docs/aliasing_by_order.csv), made by
`cargo run --release --example aliasing`):

| drive | order 3 | order 7 | order 15 |
|---|---|---|---|
| −6 dB | −177.2 dB | −171.1 dB | −166.2 dB |
| 0 dB | −167.1 dB | −162.3 dB | −158.5 dB |
| +6 dB | −152.4 dB | −158.0 dB | −154.7 dB |
| +12 to +36 dB | −147.8 dB | −157.7 dB | −154.5 dB |

Far inside the range it is at the floor of the filters. The margin matters most at order 3: with no
margin the three orders measured −112.9, −154.5 and −151.5 dB at +24 dB, and with 9 dB −168.4, −165.0
and −161.1 dB.

On a drum loop with content up to 22 kHz, at order 7, a prototype with ideal resampling and without
the sample's own power in the sum was run at 8x and at 32x, and the difference below 20 kHz taken as
the aliasing of the 8x run. It gave −130, −121 and −114 dB at +6, +12 and +24 dB of drive with a
window of 2 ms, and −143, −138 and −138 dB with 8 ms. A shorter window is worse (0.5 ms: −114, −105,
−95 dB), because the gain is then wider. The look-ahead ceiling of section 9 gave −94, −90 and −81 dB.

### 11.5 Against tanh

The same signal through $\tanh$, and through $\tanh$ with first-order antiderivative anti-aliasing,
between the same halfband filters ([`docs/comparison.csv`](docs/comparison.csv), made by
`cargo run --release --example compare`). Aliasing below 20 kHz:

| | at 4x | at 8x | at 16x |
|---|---|---|---|
| $\tanh$, +12 dB | −126 dB | −160 dB | −160 dB |
| $\tanh$ with ADAA, +12 dB | −153 dB | −160 dB | −160 dB |
| $\tanh$, +24 dB | −56 dB | −93 dB | −146 dB |
| $\tanh$ with ADAA, +24 dB | −80 dB | −123 dB | −147 dB |
| $\tanh$, +36 dB | −33 dB | −47 dB | −69 dB |
| $\tanh$ with ADAA, +36 dB | −56 dB | −77 dB | −106 dB |
| polysat, +12 to +36 dB | −148 dB (order 3) | −158 dB (order 7) | −155 dB (order 15) |

What polysat has that $\tanh$ has not is a residue that does not depend on the drive. To be as clean
at +24 dB as order 3 is at 4x, $\tanh$ needs 16x, at about twice the time per sample (about 400 ns
against 195 ns in that run, on a shared machine); at +36 dB it does not get there at 16x.

What it has not: at a drive where $\tanh$ is still clean, $\tanh$ is as good for less. At +12 dB and
8x it measured −160 dB in about 230 ns, where order 7 took about 400 ns for −158 dB.

And the two do not sound alike. $\tanh$ distorts more the harder it is driven (distortion −12, −7 and
−6 dB of the output at +12, +24 and +36 dB). The leveller holds the level at the curve, so the
distortion stays where the order puts it (−12, −10 and −9 dB for orders 3, 7 and 15), whatever the
drive. On a sine the curve's harmonics fall away faster than those of $\tanh$ and end at the 15th at
order 7: at equal total distortion the third and fifth agree within 1 dB and the 13th is 24 dB lower.
On a drum loop the moving gain adds more than that takes away: at 24 dB of drive and equal level, the
output had 5.7 dB more between 500 Hz and 2 kHz than $\tanh$ at 8x and 3.3 dB more above 12 kHz, and
the two differed by −18 dB. That is one loop, measured and not yet judged by ear.

### 11.6 What is known

Detectors made of a power and an average are old (the RMS detector is $p = 1$), and so is the mean
of a high power as a smooth maximum. That a polynomial of degree $d$ widens a band by $d$ is
textbook, and the 2K−1 rule with the remark that a limiter in front of a polynomial fixes its range
was made on the KVR forum in 2008 (mystran, "Polynomial shapers and oversampling insanity"). The
argument of Theorem 2 is the classical change of variable $u = \cos t$. That limiters and compressors alias through their detector is known too. P. H. Kraght, "Aliasing in
Digital Clippers and Compressors" (AES Convention 109, 2000) discusses the origin of that aliasing
and names soft limiting, a longer detector time constant and higher-order detectors as remedies.
J. Sierra, "Is oversampling always the solution? Alternative strategies to minimize aliasing in
dynamic processors" (AES, 2023) measures it. Detectors that square the signal and filter it are in
patents (for example US 6757396). We have read the abstracts of the two papers, not the papers.

So the observation of section 11.1 is not new. What we did not find stated is the characterisation:
that a detector is free of images exactly when it is a polynomial, with the exact amount for any
other (Theorem 1), and the bounded gain of Theorem 3 built on a polynomial one, with their proofs
checked by machine. The search was a few hours and is not exhaustive.

## 12. The tanh saturators

`polysat::tanh` holds two saturators that make no claim about aliasing. They are there for their
sound, beside the polynomial one.

**One tanh.** At $M$ times the sample rate, between the halfband filters of section 5,

$$y = \frac{1}{d}\tanh(d\,x),$$

with the drive $d$ taken off again, as in section 2. $M$ is 2, 4, 8 or 16. There is no leveller: $\tanh$
is bounded, so before the decimator $|y| \le 1/d$. By Theorem 4 it aliases at every $M$.

**Three bands.** At the top rate, two fourth-order Linkwitz-Riley splits at $f_1 < f_2$ make a low, a
middle and a high band. Each split is two Butterworth low-passes in a row on one side and two high-passes
on the other, and its two sides sum to the second-order all-pass
$A_f(s) = \dfrac{s^2 - \sqrt2\,s + 1}{s^2 + \sqrt2\,s + 1}$ at $s = i\omega/2\pi f$. The input is split at
$f_2$, what is below is split at $f_1$, and the high band passes through $A_{f_1}$, so the three sum to
$A_{f_1} A_{f_2}\,x$: every frequency keeps its level, and only the phase turns. The filters are
state-variable filters in their trapezoidal form. Then

$$y = \sum_{j=1}^{3} \frac{1}{d_j}\tanh(d_j\,b_j),$$

and `balance` mixes $y$ with $\sum_j b_j$, which has the same phase. Before the decimator
$|y| \le \sum_j 1/d_j$. The test `far_below_the_curve_the_bands_sum_to_the_input_but_for_its_phase` holds
the level of a sine within 0.01 dB at and around the splits.

**Measured** ([`docs/tanh.csv`](docs/tanh.csv), made by `cargo run --release --example tanh`, on the 40
sines of section 1; aliasing below 20 kHz):

| drive | one, 4x | one, 8x | one, 16x | bands, 4x | bands, 8x | bands, 16x |
|---|---|---|---|---|---|---|
| 0 dB | −176 dB | −176 dB | −176 dB | −182 dB | −182 dB | −182 dB |
| +12 dB | −126 dB | −159 dB | −159 dB | −127 dB | −163 dB | −163 dB |
| +24 dB | −56 dB | −93 dB | −146 dB | −59 dB | −96 dB | −148 dB |
| +36 dB | −33 dB | −47 dB | −69 dB | −36 dB | −51 dB | −73 dB |

The bands alias as one $\tanh$ does, to within 4 dB. What they change is intermodulation between
bands. A sine at 3.5 kHz, 19.1 dB below one at 111 Hz, at 8x:

| drive | one: sidebands against the treble | bands | one: treble against the bass | bands |
|---|---|---|---|---|
| +6 dB | −3.0 dB | −81.4 dB | −22.6 dB | −14.9 dB |
| +12 dB | +1.6 dB | −69.6 dB | −24.4 dB | −10.4 dB |
| +24 dB | +2.9 dB | −44.9 dB | −25.0 dB | −1.8 dB |

One $\tanh$ buries the treble under the bass and modulates it. On bands the treble keeps its level
and the bass, once it saturates, gives way to it, so the balance of a mix moves towards the quiet
bands as the drive rises. Tones inside one band meet the same $\tanh$ as before. The latency is 55,
63, 66 and 67 samples at 2x, 4x, 8x and 16x and does not count the phase of the all-passes. At 8x one
$\tanh$ took about 200 to 260 ns per sample and the bands 450 to 680 ns, where order 7 of the
polynomial took about 410 ns.

Multiband distortion is old (broadcast processors have clipped in bands since the 1980s), and nothing
here is new. A cascade of cubics with filters between them was tried as a cleaner engine for one
$\tanh$ (−125 dB at +36 dB of drive in a prototype) and left out for now: it is close to US 6,504,935
(Jackson, filed 1998), whose term has run out by its dates, and it has not been written in Rust.

