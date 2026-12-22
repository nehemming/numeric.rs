//! The 16-byte decimal: 18 digits before the decimal point and 18 after it.
//!
//! Its two words are the whole part and the decimals, with the flags above
//! them as in every other type, so the words are also its binary form.
//!
//! Its arithmetic is that of the 24-byte type, with eighteen zeros after the
//! digits, and the result cut to eighteen places. Cutting short twice toward
//! zero gives the same digits as cutting short once.
//!
//! `round` and `quantize` need the original scale. A truncated value stands
//! for its digits and something more, less than a unit in its own last
//! place, which for this type is the eighteenth and not the thirty-sixth. So
//! for a truncated value they are run on the digits moved down eighteen
//! places, where a unit in the last place is the same thing for both types.

use super::{
    INEXACT, INEXACT_BIT, NAN, NAN_BIT, OVER, OVER_BIT, R, canonical, flags, mag, nan, overflow,
    quantize as quantize_wide, round as round_wide, truncated, with_flags,
};
use crate::{Error, RoundMode};

/// The words of the type.
pub(crate) type Words = [u64; 2];

/// The words of the type its arithmetic is done in.
pub(crate) type Wide = [u64; 3];

/// Fraction words of the wide type.
pub(crate) const WF: usize = 2;

/// The same digits with eighteen zeros after them, and the same flags.
#[inline(always)]
pub(crate) fn wide(n: &Words) -> Wide {
    [n[0], n[1], 0]
}

/// `v` cut short at the eighteenth decimal place. If that dropped digits the
/// result is inexact; it is approximate only if `v` was.
#[inline(always)]
pub(crate) fn narrow(v: &Wide) -> Words {
    let mut w1 = v[1];
    if v[0] & NAN_BIT == 0 && v[1] & OVER_BIT == 0 && v[2] != 0 {
        w1 |= INEXACT_BIT;
    }
    [v[0], w1]
}

/// The digits of a finite `n` moved down eighteen places: `n * 10^-18`, with
/// the flags of `n`.
fn shifted(n: &Words) -> Wide {
    let m = mag(n);
    with_flags([0, m[0], m[1]], flags(n))
}

/// The reverse of `shifted`: `z * 10^18`. A value of one or more is out of
/// range, and is an overflow with the flags of `z`.
fn unshift(z: &Wide) -> Words {
    let f = flags(z);
    let m = mag(z);
    if f & NAN != 0 {
        nan()
    } else if f & OVER != 0 || m[0] != 0 {
        overflow(f)
    } else {
        with_flags([m[1], m[2]], f)
    }
}

/// `n` rounded to `places` decimal places, with eighteen as the most there
/// are.
pub(crate) fn round(n: &Words, places: i64, mode: RoundMode) -> Words {
    if places >= 18 && truncated(flags(n)) && flags(n) & (NAN | OVER) == 0 {
        // Every digit is kept and only what was lost is in question, which
        // is less than a unit in the eighteenth place.
        return unshift(&round_wide::<3, WF>(&shifted(n), 36, mode));
    }
    // Below the last place what was lost never decides: the digits dropped
    // are a whole number of units, as is half a step, and less than a unit
    // more cannot take them from one side of it to the other.
    narrow(&round_wide::<3, WF>(&wide(n), places, mode))
}

/// The multiple of `quantum` nearest to `n` under `mode`.
pub(crate) fn quantize(n: &Words, quantum: &Words, mode: RoundMode) -> Words {
    let (fn_, fq) = (flags(n), flags(quantum));
    if truncated(fn_) && fn_ & (NAN | OVER) == 0 && fq & (NAN | OVER) == 0 {
        // With a step of an odd number of units the half-way point lies
        // among the digits n lost, and which they are depends on the place.
        return unshift(&quantize_wide::<3, WF>(
            &shifted(n),
            &shifted(quantum),
            mode,
        ));
    }
    narrow(&quantize_wide::<3, WF>(&wide(n), &wide(quantum), mode))
}

/// The value with the given words, if they are ones a value can have: digits
/// in range, no bit set where none lives, and the special values in the one
/// form each has.
pub(crate) fn from_words(w: Words) -> Result<Words, Error> {
    let m = mag(&w);
    if (w[0] | w[1]) & (1 << 60) != 0 || w[0] & (1 << 61) != 0 || m[0] >= R || m[1] >= R {
        return Err(Error::InvalidBinary);
    }
    canonical(m, flags(&w))
}

/// The strict reading of text, applied to the value as narrowed.
pub(crate) fn exact(n: Words) -> Result<Words, Error> {
    if flags(&n) & (NAN | OVER | INEXACT) != 0 {
        return Err(Error::NotExact);
    }
    Ok(n)
}
