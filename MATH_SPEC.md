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
below 20 kHz is −177, −171 and −166 dB for orders 3, 7 and 15 (`docs/aliasing_by_order.csv`). The test
`nothing_aliases_inside_the_range` holds every order below −110 dB.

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
the ceiling's delay and added back. With `cutoff_hz = 0` there is no split: $x_\text{low}$ drains to
zero with a 20 Hz pole, and the two still sum to $x$ while it does.

With a straight curve ($o = 0$) the whole chain is a pure delay. The test
`a_straight_curve_only_delays` holds the difference below −100 dB with and without the split.

One pole is the simplest split whose two halves sum back to the input exactly.

## 4. The ceiling

The ceiling is a gain $g[n] \le 1$ with $|g[n]\,x[n-D]| \le \theta$, where $\theta = 1 - |b|$.
Section 6 lets $b$, and with it $\theta$, move. The steps below are written for that: $\theta[n]$ is
the threshold that belongs to the sample $x[n]$.

1. **Level.** $\ell[n] \ge |x[n-1]|$. At a local peak it is the vertex of the parabola through the
   peak and its two neighbours, which is never below the peak sample.
2. **Need.** $r[n] = \min(1,\ \theta[n-1]/\ell[n])$, the threshold of the sample that $\ell[n]$ measures.
3. **Release.** $e[n] = \min\big(r[n],\ e[n-1] + \rho\,(1 - e[n-1])\big)$. So $e[n] \le r[n]$.
4. **Hold.** $m[n] = \min_{0 \le i < D} e[n-i]$.
5. **Smooth.** $g[n] = \sum_{j=0}^{4K-4} w_j\,m[n-j]$, where $w$ is four moving averages of length $K$
   in a row: $w_j \ge 0$ and $\sum w_j = 1$.

**The bound.** Let $D \ge 4K-3$. For every $j$ in the sum, the window of $m[n-j]$ covers the indices
$n-j-D+1$ to $n-j$. It contains $n-D+1$, because $0 \le j \le D-1$. Hence

$$m[n-j] \le e[n-D+1] \le r[n-D+1] \le \frac{\theta[n-D]}{\ell[n-D+1]} \le \frac{\theta[n-D]}{|x[n-D]|},$$

and $g[n]$, a weighted mean of such values, is no larger. So $|g[n]\,x[n-D]| \le \theta[n-D]$. ∎

The test `the_ceiling_keeps_every_peak_in_range` drives it 36 dB over at every order.

**What the ceiling costs.** Section 1 needs the signal that enters the curve to be band-limited to
$f_s/2$. That signal is now $g \cdot x$, whose band is that of $x$ plus that of $g$.

- While $g$ is constant, in particular while it is 1, nothing changes and section 1 holds exactly.
- For programme material below 20 kHz, $g$ may contain up to
  $\dfrac{M f_s - 20\text{ kHz}}{2M-1} - 20\text{ kHz}$, which is 4.6, 4.3 and 4.1 kHz for orders 3, 7 and
  15. The spectrum of $w$ is $\operatorname{sinc}^4$ with nulls at multiples of 2 kHz for the default
  look-ahead of 2 ms, and its envelope is about 69 dB down at 4.6 kHz.
- The level detector works on samples, and a sampled peak depends on where the samples fall. That makes
  $g$ differ slightly from one period of a periodic signal to the next, which is the largest residue
  measured.

Measured on 40 sines up to 18 kHz, driven 6 to 24 dB over the range, the residue below 20 kHz is −77 to
−80 dB at order 3, −91 to −99 dB at order 7 and −101 to −114 dB at order 15. A higher order runs the
detector at a higher rate. In an earlier build at order 3, adding the parabola improved the worst case
from −59 to −73 dB.

So the exact statement is: **no aliasing while the ceiling is at rest; a small, measured residue while it
moves.**

## 5. The filters

Each 2x stage is a halfband: a Kaiser-windowed sinc with $2m$ taps on the odd samples,

$$c_k = \operatorname{sinc}(d_k)\,\frac{I_0\big(\beta\sqrt{1-(d_k/m)^2}\big)}{I_0(\beta)}, \qquad
d_k = k - m + \tfrac12,\quad k = 0,\dots,2m-1,$$

with $\beta = 13$ and $m = 28, 8, 6, 5$ from the sample rate upwards. The interpolator passes the input
through on the even samples and makes the odd ones with $c$. The decimator is the same filter.

The interpolator delays by $m$ input samples and the decimator by $m-1$ output samples. With $S$ stages
and the ceiling's delay $D$ at the top rate, the latency in samples is

$$2m_0 - 1 + \frac{1}{2^S}\Big(D + \sum_{i=1}^{S-1} (2m_i - 1)\,2^{S-i}\Big).$$

$D$ is the smallest value, not below $4K-2$, that makes this a whole number. At 48 kHz with a look-ahead
of 2 ms it is 158, 161 and 163 samples for orders 3, 7 and 15. The dry path is delayed by the same
number, so `balance` mixes two signals that are in phase. The latency depends on the sample rate, the
order and the look-ahead only, which is why those three are fixed when a saturator is made
(`Config`) and everything else may move (`Params`).

The filters are designed relative to the sample rate. At any rate the first one passes up to
$0.425 f_s$, so that is where the claim of section 1 ends.

## 6. Settings that move

`Saturator::set_params` sends every setting to a new value along a straight line of
`Config::smoothing_ms`. The drive $d$, the bias $b$, `odd`, the gain behind the curve and the
coefficient of the crossover move at the top rate; `balance` and the gain of the output at the sample
rate. Gains in dB move in straight lines of the gain itself.

Two of them are used twice, $D$ samples apart, and the second use takes the value of the first:

- **The drive.** The sample $x[n-D]$ went into the ceiling as $d[n-D]\,x_\text{high}[n-D]$. Behind the
  curve it is divided by $d[n-D]$, not by $d[n]$. With a straight curve the saturated band is then
  $x_\text{high}[n-D]$ exactly, whatever the drive does. The test
  `a_straight_curve_only_delays_while_the_settings_move` holds that below −100 dB while the drive,
  the crossover and the release jump every 64 samples.
- **The bias.** The ceiling measured $x[n-D]$ against $\theta[n-D] = 1 - |b[n-D]|$, and the bound of
  section 4 is $|g[n]\,x[n-D]| \le \theta[n-D]$. So the curve at time $n$ uses $b[n-D]$, and its
  argument $g[n]\,x[n-D] + b[n-D]$ stays in $[-1, 1]$. The test
  `the_ceiling_keeps_every_peak_in_range_while_the_settings_move` drives it up to 40 dB over while
  everything moves, with and without smoothing.

The crossover's two halves sum to $x$ for any sequence of coefficients, because the low band that is
subtracted is the one that is added back.

A moving drive or bias is one more signal that multiplies or shifts the input of the curve, so, like
a moving ceiling, it widens the band by its own. A line of 20 ms has next to nothing above a few
hundred Hz. This is not measured.

`release_ms` is not smoothed: it only changes how the ceiling recovers, and the bound holds for any
release.

## 7. The level

The curve and the ceiling take level: at 18 dB of drive, notes of a synthesizer come out about 9 dB
quieter. `Params::auto_level` gives it back in two parts.

**The follower.** Let $x_h$ be the saturated band before the drive and $s$ the same band behind the curve,
with the drive taken off again. Both are at the top rate and at the same delay. Their powers are averaged
with a time constant of 3 s,

$$P_x \leftarrow P_x + \kappa\,(x_h^2 - P_x), \qquad P_s \leftarrow P_s + \kappa\,(s^2 - P_s),$$

and the make-up gain is $m = \sqrt{(P_x + \varepsilon)/(P_s + \varepsilon)}$. Both averages start from
zero, so their quotient is the quotient of the energies so far and needs no time to settle.
$\varepsilon = 5 \cdot 10^{-8}$, a level of −73 dB of full scale: below it $m$ rests at 1, and silence is
not turned up.

**The prediction.** After a change of the drive, `odd` or `even`, $P_s$ still remembers the old settings.
So $P_s$ is multiplied by the factor that the change is expected to put on it, over the time that the
settings take to arrive. The factor is a quotient of two values of a closed form. With
$a = \min(1 - |b|,\ dA)$ for the drive $d$ and a peak $A$, write the curve as a polynomial of the
normalised signal $w = u/a$, $S(aw) = \sum_j c_j w^j$. Then

$$\frac{P_s}{P_x} = \frac{\nu}{(dA)^2}\Big(\sum_{i,j} c_i c_j\,\mu_{i+j} - \big(\sum_i c_i\,\mu_i\big)^2\Big),
\qquad \mu_{2k} = \prod_{j=0}^{k-1}\frac{2j+1}{\nu + 2j},\quad \mu_{2k+1} = 0.$$

$\mu_i$ are the moments of an amplitude on $[-1, 1]$ with the density $\propto (1-w^2)^{(\nu-3)/2}$, whose
peak power is $\nu$ times its mean power. A sine is $\nu = 2$, for which the form is exact; the test
`the_formula_is_the_average_over_a_sine` holds it within 0.001 dB of a direct average. The shipped value is
$\nu = 5.2$, or 7.2 dB, and $A$ comes from the power of the last 50 ms. The square of the mean is what the
high-pass of section 2 takes out.

Measured on chords of 256 synthesizer programs, 1.2 s each and from silence, `Stereo` at order 7:

| drive | median change of level | 90 % of the programs |
|---|---|---|
| 6 dB | +0.1 dB | −1.1 to +1.5 dB |
| 18 dB | +0.1 dB | −2.3 to +2.9 dB |
| 36 dB | 0.0 dB | −3.0 to +3.4 dB |

What is left is the compression itself: the follower matches energy over seconds, so a quiet tail is
louder than it was and an attack softer.

$m$ multiplies the signal at the top rate, before the decimators. The test `auto_level_does_not_alias`
finds no more aliasing with it than without.

## 8. Two channels

`Stereo` runs left and right through one ceiling. The level of section 4 is the larger of the two, so
$\ell[n] \ge |x_c[n-1]|$ for each channel $c$ and the bound holds for both. The gain is the same for both,
and so is the make-up gain, which compares the sum of their powers. Only the curve treats the channels
differently.

`MidSide` runs one `Saturator` on $(L+R)/2$ and one on $(L-R)/2$ and returns their sum and difference.
Both are made from the same `Config`, so they have the same latency. Each has a ceiling and a make-up gain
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

**A degree-7 curve alone.** Without the ceiling, a curve clamped at the top of its range aliases as
badly as $\tanh$ once the signal is 6 dB over (−106 dB against −102 dB at 4x).

## 10. What is proved

[`proofs/`](proofs/README.md) holds Lean proofs, over the rationals, of:

- the bound of section 4, from its five steps and for a threshold that moves, together with the facts those steps use about the
  need, the release, the parabola and four moving averages in a row;
- the arithmetic of the band limit of section 1: $M f_s - (2M-1)B \ge f_s/2$ for $B \le f_s/2$;
- that the blend $T$ of section 2 is monotonic if $F_n$ is, and that the bias keeps the signal in
  $[-1, 1]$;
- that the queue, the running sums and the ring of the ceiling, as models written from the code,
  compute the hold and the means of section 4;
- that the ceiling's delay is the smallest that is long enough and makes the latency of section 5 a
  whole number.

The last is also specified for Google Anneal on the compiled code of `ceiling_delay`. That proof is
written and has not been run.

Not proved: anything about `f64` rounding; that the Lean models of the queue, the running sums and the
ring are the compiled code; that $F_n$ is monotonic; the band limit as a statement about
signals, with the shipped filters; and the residue of a moving ceiling (section 4), which is
measured, not bounded.
