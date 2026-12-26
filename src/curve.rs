//! The saturation curve: a flat-top polynomial. See `MATH_SPEC.md`, sections 1 and 2.

/// How hard the curve can saturate, and the oversampling it needs for that.
///
/// A curve of order `n` is a polynomial of degree `2n + 1` and runs at `n + 1` times the
/// sample rate, which is exactly enough for nothing to fold below 20 kHz.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// Degree 7 at 4x. Gain falls by up to 6.8 dB at the top of the range.
    Three,
    /// Degree 15 at 8x. Up to 9.9 dB.
    #[default]
    Seven,
    /// Degree 31 at 16x. Up to 13.0 dB.
    Fifteen,
}

impl Order {
    /// The order `n`.
    #[must_use]
    pub const fn n(self) -> usize {
        match self {
            Self::Three => 3,
            Self::Seven => 7,
            Self::Fifteen => 15,
        }
    }

    /// The oversampling factor, `n + 1`.
    #[must_use]
    pub const fn oversampling(self) -> usize {
        self.n() + 1
    }

    pub(crate) const fn stages(self) -> usize {
        self.oversampling().trailing_zeros() as usize
    }
}

/// `S(u) = T(u + bias) - T(bias)` with `T(v) = (1 - odd) v + odd F_n(v)` and
/// `F_n(v)` the integral of `(1 - t^2)^n` from 0 to `v`.
///
/// Valid for `|u| <= 1 - |bias|`, where it is monotonic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    odd: f64,
    bias: f64,
    /// `F_n(bias) / bias`, kept so that only a new bias costs a polynomial.
    flat_top_at_bias: f64,
    offset: f64,
    coeffs: [f64; 16],
    terms: usize,
}

impl Curve {
    /// `odd` in `0.0..=1.0` blends from a straight line to the full curve.
    /// `even` in `-0.5..=0.5` shifts the signal inside the curve, which adds even harmonics.
    #[must_use]
    pub fn new(order: Order, odd: f64, even: f64) -> Self {
        let n = order.n();
        let mut coeffs = [0.0; 16];
        let mut binomial = 1.0;
        for (k, c) in coeffs.iter_mut().enumerate().take(n + 1) {
            *c = if k % 2 == 0 { binomial } else { -binomial } / (2 * k + 1) as f64;
            binomial *= (n - k) as f64 / (k + 1) as f64;
        }
        let mut curve =
            Self { odd: 0.0, bias: 0.0, flat_top_at_bias: 1.0, offset: 0.0, coeffs, terms: n + 1 };
        curve.set(odd, even);
        curve
    }

    /// Moves the curve to another `odd` and `even` of the same order.
    pub fn set(&mut self, odd: f64, even: f64) {
        let (odd, bias) = (odd.clamp(0.0, 1.0), even.clamp(-0.5, 0.5));
        if odd.to_bits() == self.odd.to_bits() && bias.to_bits() == self.bias.to_bits() {
            return;
        }
        if bias.to_bits() != self.bias.to_bits() {
            self.bias = bias;
            self.flat_top_at_bias = self.flat_top(bias);
        }
        self.odd = odd;
        self.offset = bias * (1.0 - self.odd + self.odd * self.flat_top_at_bias);
    }

    /// The largest `|u|` for which the curve is valid.
    #[must_use]
    pub fn range(&self) -> f64 {
        1.0 - self.bias.abs()
    }

    /// `F_n(v) / v`.
    fn flat_top(&self, v: f64) -> f64 {
        let s = v * v;
        self.coeffs[..self.terms].iter().rev().fold(0.0, |acc, c| acc * s + c)
    }

    /// The curve at `u`. Its slope at zero signal is `1 - odd (1 - (1 - bias^2)^n)`.
    #[must_use]
    pub fn eval(&self, u: f64) -> f64 {
        let v = (u + self.bias).clamp(-1.0, 1.0);
        v * (1.0 - self.odd + self.odd * self.flat_top(v)) - self.offset
    }
}
