//! Integer helper of the audio path, verified by Google Anneal on the compiler's own intermediate
//! code (`proofs/anneal`).
//!
//! Anneal takes this file on its own, so it uses nothing else of the crate.

/// The leveller's delay at the top rate: the smallest one, not below `shortest`, that makes the
/// delay of the whole chain a whole number of samples at the base rate. `fractional` is what the
/// halfband filters add at the top rate and `mask` is the oversampling ratio less one.
///
/// Proved for `shortest`, `fractional` below 2⁶² and `mask = 2ᵏ - 1` with `k ≤ 62`: nothing
/// overflows, and the result `d` has `shortest ≤ d < shortest + 2ᵏ` and `d + fractional` a
/// multiple of `2ᵏ`.
#[inline]
#[must_use]
pub const fn aligned_delay(shortest: usize, fractional: usize, mask: usize) -> usize {
    shortest + (mask - ((shortest + fractional + mask) & mask))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_the_smallest_delay_that_fits() {
        for ratio in [1_usize, 2, 4, 8, 16, 32] {
            for shortest in 0..70 {
                for fractional in 0..70 {
                    let delay = aligned_delay(shortest, fractional, ratio - 1);
                    let by_search =
                        (shortest..shortest + ratio).find(|d| (d + fractional).is_multiple_of(ratio));
                    assert_eq!(Some(delay), by_search);
                }
            }
        }
    }
}
