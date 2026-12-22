//! The fixed-point arithmetic every decimal type shares.
//!
//! A value is an array of `N` 64-bit words, most significant first. Each
//! word holds eighteen decimal digits, a number below 10^18, and the last
//! `F` words are the fraction: a type with `N = 4` and `F = 2` has 36 digits
//! before the decimal point and 36 after it.
//!
//! Eighteen digits need 60 bits, which leaves the top four bits of a word
//! spare. The top bits of the first two words carry the five flags, which is
//! what lets the all-zero array be the number zero:
//!
//! ```text
//! word 0   bit 63  negative
//!          bit 62  not a number
//! word 1   bit 63  out of range
//!          bit 62  inexact: digits were lost
//!          bit 61  approximate: and not merely cut short
//! ```
//!
//! Every routine takes the flags off first, works on the plain magnitude, and
//! puts the flags of the result back at the end.
//!
//! The rules for the special values are those of the Go module, whose
//! `internal/dec36` package this follows function by function:
//!
//! - NaN in, NaN out.
//! - Arithmetic is cut short toward zero at the last decimal place. If that
//!   dropped digits the result is truncated: inexact, and the true result cut
//!   short.
//! - A result computed from an operand that was not exact is approximate,
//!   apart from the few operations that keep a truncated value truncated.
//! - An overflow stands for a magnitude that is unknown but too large to
//!   hold. Where the result is still certain it is an overflow, and where it
//!   is not, NaN.
//! - An exact zero is never negative.
//!
//! Nothing here allocates.

pub(crate) mod api;
pub(crate) mod band;
pub(crate) mod limbs;
pub(crate) mod n128;
pub(crate) mod pow;
pub(crate) mod sum;
pub(crate) mod text;

use crate::RoundMode;

/// The value of one word position: 10^18.
pub(crate) const R: u64 = 1_000_000_000_000_000_000;

/// Decimal digits in a word.
pub(crate) const WORD_DIGITS: usize = 18;

/// The most words any type has.
pub(crate) const MAX_WORDS: usize = 8;

const NEG_BIT: u64 = 1 << 63; // word 0
const NAN_BIT: u64 = 1 << 62; // word 0
const OVER_BIT: u64 = 1 << 63; // word 1
const INEXACT_BIT: u64 = 1 << 62; // word 1
const DIGIT_MASK: u64 = (1 << 60) - 1;

/// The value is negative.
pub(crate) const NEG: u32 = 1;
/// The value is not a number.
pub(crate) const NAN: u32 = 2;
/// The magnitude went beyond the range of the type.
pub(crate) const OVER: u32 = 4;
/// Digits were lost: the value is not exact.
pub(crate) const INEXACT: u32 = 8;
/// Inexact, and not merely the true value cut short.
pub(crate) const APPROX: u32 = 16;
/// Both marks of a value that is not exact.
pub(crate) const MARKS: u32 = INEXACT | APPROX;

/// The powers of ten up to one word.
pub(crate) const POW10: [u64; 19] = {
    let mut t = [1u64; 19];
    let mut i = 1;
    while i < 19 {
        t[i] = t[i - 1] * 10;
        i += 1;
    }
    t
};

/// The flags of `x`.
#[inline(always)]
pub(crate) fn flags<const N: usize>(x: &[u64; N]) -> u32 {
    let (a, b) = (x[0], x[1]);
    ((a >> 63) | ((a >> 61) & 2) | ((b >> 61) & 4) | ((b >> 59) & 8) | ((b >> 57) & 16)) as u32
}

/// Whether `x` carries no flag at all: an exact value that is not negative.
#[inline(always)]
pub(crate) fn plain<const N: usize>(x: &[u64; N]) -> bool {
    (x[0] | x[1]) >> 60 == 0
}

/// The flags of `x` other than its sign, still in place: zero for an exact
/// value.
#[inline(always)]
pub(crate) fn marked<const N: usize>(x: &[u64; N]) -> u64 {
    (x[0] & NAN_BIT) | (x[1] & !DIGIT_MASK)
}

/// The magnitude of `x`: its words without the flags.
#[inline(always)]
pub(crate) fn mag<const N: usize>(x: &[u64; N]) -> [u64; N] {
    let mut m = *x;
    m[0] &= DIGIT_MASK;
    m[1] &= DIGIT_MASK;
    m
}

/// Sets the flags `f` on `m`, on top of any it has.
#[inline(always)]
pub(crate) fn with_flags<const N: usize>(mut m: [u64; N], f: u32) -> [u64; N] {
    let f = f as u64;
    m[0] |= (f & 1) << 63 | (f & 2) << 61;
    m[1] |= (f & 4) << 61 | (f & 8) << 59 | (f & 16) << 57;
    m
}

/// The one NaN: no magnitude, no sign, only the flag.
#[inline]
pub(crate) fn nan<const N: usize>() -> [u64; N] {
    let mut z = [0; N];
    z[0] = NAN_BIT;
    z
}

/// The overflow: every digit a nine, with whichever of the negative and
/// inexact flags are in `f`. An overflow has no digits to be truncated or
/// approximate; inexact on one says only that it was reached through a value
/// that was not exact.
#[inline]
pub(crate) fn overflow<const N: usize>(f: u32) -> [u64; N] {
    with_flags([R - 1; N], f & (NEG | INEXACT) | OVER)
}

/// Zero. An exact zero is never negative; an inexact zero keeps its sign, so
/// that a value too small to hold still shows which side of zero it was on.
#[inline]
pub(crate) fn zero<const N: usize>(f: u32) -> [u64; N] {
    if f & INEXACT == 0 {
        return [0; N];
    }
    with_flags([0; N], f & (NEG | MARKS))
}

/// Applies `f` to a magnitude, dropping the sign of an exact zero.
#[inline]
pub(crate) fn finish<const N: usize>(m: [u64; N], mut f: u32) -> [u64; N] {
    if f == 0 {
        return m;
    }
    if f & NEG != 0 && f & INEXACT == 0 && is_zero_mag(&m) {
        f &= !NEG;
    }
    with_flags(m, f)
}

/// One, as a magnitude.
#[inline]
pub(crate) fn unit<const N: usize, const F: usize>() -> [u64; N] {
    let mut z = [0; N];
    z[N - F - 1] = 1;
    z
}

/// The marks of a result computed from operands whose flags, or'd together,
/// are `f`: none if every operand was exact, and otherwise both.
#[inline(always)]
pub(crate) fn approx_of(f: u32) -> u32 {
    if f & INEXACT == 0 { 0 } else { MARKS }
}

/// Whether a value with flags `f` claims nothing about the value it stands
/// for: it is approximate, or an overflow reached through an inexact value.
#[inline(always)]
pub(crate) fn indefinite(f: u32) -> bool {
    f & APPROX != 0 || f & (OVER | INEXACT) == OVER | INEXACT
}

/// Whether `f` is the flags of a truncated value: inexact, not approximate.
#[inline(always)]
pub(crate) fn truncated(f: u32) -> bool {
    f & MARKS == INEXACT
}

#[inline(always)]
pub(crate) fn is_zero_mag<const N: usize>(m: &[u64; N]) -> bool {
    let mut acc = 0;
    for w in m {
        acc |= *w;
    }
    acc == 0
}

#[inline(always)]
fn cmp_mag<const N: usize>(x: &[u64; N], y: &[u64; N]) -> i32 {
    for i in 0..N {
        if x[i] != y[i] {
            return if x[i] > y[i] { 1 } else { -1 };
        }
    }
    0
}

/// `x + y` and whether it carried out of the top word.
#[inline(always)]
fn add_mag<const N: usize>(x: &[u64; N], y: &[u64; N]) -> ([u64; N], bool) {
    let mut z = [0; N];
    let mut carry = 0;
    for i in (0..N).rev() {
        let mut s = x[i] + y[i] + carry;
        carry = 0;
        if s >= R {
            s -= R;
            carry = 1;
        }
        z[i] = s;
    }
    (z, carry != 0)
}

/// `x - y`, for `x` not less than `y`.
#[inline(always)]
fn sub_mag<const N: usize>(x: &[u64; N], y: &[u64; N]) -> [u64; N] {
    let mut z = [0; N];
    let mut borrow = 0;
    for i in (0..N).rev() {
        let mut a = x[i];
        let b = y[i] + borrow;
        borrow = 0;
        if a < b {
            a += R;
            borrow = 1;
        }
        z[i] = a - b;
    }
    z
}

/// Takes one unit from word `at`, borrowing from the words above.
fn dec_mag<const N: usize>(z: &mut [u64; N], at: usize) {
    for i in (0..=at).rev() {
        if z[i] != 0 {
            z[i] -= 1;
            return;
        }
        z[i] = R - 1;
    }
}

/// Adds one unit at word `at` and reports whether the carry ran off the top.
fn inc_mag<const N: usize>(z: &mut [u64; N], at: usize) -> bool {
    for i in (0..=at).rev() {
        if z[i] != R - 1 {
            z[i] += 1;
            return false;
        }
        z[i] = 0;
    }
    true
}

/// floor(2^123 / 10^18), the reciprocal `div_r` multiplies by.
const BARRETT: u64 = 10_633_823_966_279_326_983;

/// Divides `n`, which must be below 2^123, by 10^18.
///
/// It is Barrett reduction. With n1 = floor(n / 2^59), the estimate
/// floor(n1 * BARRETT / 2^64) is never above the true quotient and falls
/// short of it by less than one, so one correction is enough.
#[inline(always)]
pub(crate) fn div_r(n: u128) -> (u64, u64) {
    debug_assert!(n >> 123 == 0);
    let q = (((n >> 59) as u64 as u128 * BARRETT as u128) >> 64) as u64;
    let r = (n as u64).wrapping_sub(q.wrapping_mul(R));
    if r >= R { (q + 1, r - R) } else { (q, r) }
}

/// The four words of the product of two values of two words each, most
/// significant first: `(a*R + b) * (c*R + d)` with `R` = 10^18.
///
/// The middle column `a*d + b*c` and its carry is below 2*R*R, so all three
/// reductions are within what `div_r` accepts.
#[inline(always)]
fn mul18(a: u64, b: u64, c: u64, d: u64) -> (u64, u64, u64, u64) {
    let (carry, z) = div_r(b as u128 * d as u128);
    let (carry, y) = div_r(a as u128 * d as u128 + b as u128 * c as u128 + carry as u128);
    let (w, x) = div_r(a as u128 * c as u128 + carry as u128);
    (w, x, y, z)
}

/// A divisor moved up until its top bit is set, with its reciprocal:
/// floor((2^128 - 1) / d) - 2^64.
///
/// A division has one divisor and several words to divide by it. Working
/// out the reciprocal costs about one division, and each word after that
/// costs two multiplications.
#[derive(Clone, Copy)]
pub(crate) struct Reciprocal {
    d: u64,
    v: u64,
    shift: u32,
}

/// The reciprocal of `d`, which must not be zero.
#[inline]
pub(crate) const fn reciprocal(d: u64) -> Reciprocal {
    let shift = d.leading_zeros();
    let d = d << shift;
    Reciprocal {
        d,
        v: reciprocal_word(d),
        shift,
    }
}

/// Divides the 128-bit number `hi:lo` by `y`, for `hi` below `y`.
///
/// It is Knuth's algorithm D on two digits of 32 bits, so two divisions of
/// 64 bits, which is what the machine has. A 128-bit division written as
/// such is a call to a general routine and takes about twice as long.
#[inline]
const fn div64(hi: u64, lo: u64, y: u64) -> (u64, u64) {
    const TWO32: u64 = 1 << 32;
    const MASK: u64 = TWO32 - 1;
    let s = y.leading_zeros();
    let y = y << s;
    let (yn1, yn0) = (y >> 32, y & MASK);
    let un32 = if s == 0 { hi } else { hi << s | lo >> (64 - s) };
    let un10 = lo << s;
    let (un1, un0) = (un10 >> 32, un10 & MASK);
    let mut q1 = un32 / yn1;
    let mut rhat = un32 - q1 * yn1;
    while q1 >= TWO32 || q1 * yn0 > TWO32 * rhat + un1 {
        q1 -= 1;
        rhat += yn1;
        if rhat >= TWO32 {
            break;
        }
    }
    let un21 = un32
        .wrapping_mul(TWO32)
        .wrapping_add(un1)
        .wrapping_sub(q1.wrapping_mul(y));
    let mut q0 = un21 / yn1;
    rhat = un21 - q0 * yn1;
    while q0 >= TWO32 || q0 * yn0 > TWO32 * rhat + un0 {
        q0 -= 1;
        rhat += yn1;
        if rhat >= TWO32 {
            break;
        }
    }
    let r = un21
        .wrapping_mul(TWO32)
        .wrapping_add(un0)
        .wrapping_sub(q0.wrapping_mul(y));
    (q1 * TWO32 + q0, r >> s)
}

/// floor((2^128 − 1) / d) − 2^64 for a `d` with its top bit set: the
/// reciprocal that the division of two words by one multiplies by.
///
/// It is one division of 128 bits by 64. Möller and Granlund also give a
/// way with no division, from a table and three steps of refinement. That
/// was measured and is faster alone, but no faster in place, where the
/// first step of the division waits for it. `benches/RESULTS.md` has the
/// figures.
#[inline]
pub(crate) const fn reciprocal_word(d: u64) -> u64 {
    div64(!d, !0, d).0
}

/// The reciprocal of a divisor of two words, `d1:d0`, whose top bit is set:
/// floor((2^192 − 1) / d) − 2^64. It is the reciprocal of the first word,
/// adjusted for the second (Möller and Granlund's algorithm 6).
#[inline]
pub(crate) const fn reciprocal_pair(d1: u64, d0: u64) -> u64 {
    let mut v = reciprocal_word(d1);
    let mut p = d1.wrapping_mul(v).wrapping_add(d0);
    if p < d0 {
        v = v.wrapping_sub(1);
        if p >= d1 {
            v = v.wrapping_sub(1);
            p = p.wrapping_sub(d1);
        }
        p = p.wrapping_sub(d1);
    }
    let t = v as u128 * d0 as u128;
    let (t1, t0) = ((t >> 64) as u64, t as u64);
    p = p.wrapping_add(t1);
    if p < t1 {
        v = v.wrapping_sub(1);
        if ((p as u128) << 64 | t0 as u128) >= ((d1 as u128) << 64 | d0 as u128) {
            v = v.wrapping_sub(1);
        }
    }
    v
}

/// Divides the three words `rem:next` by the two-word divisor `d`, whose
/// top bit is set, for `rem` below `d`. `v` is its `reciprocal_pair`. The
/// result is the quotient word and the two-word remainder (Möller and
/// Granlund's algorithm 4).
#[inline(always)]
pub(crate) const fn div_3_by_2(rem: u128, next: u64, d: u128, v: u64) -> (u64, u128) {
    let (u2, u1) = ((rem >> 64) as u64, rem as u64);
    let (d1, d0) = ((d >> 64) as u64, d as u64);
    let q = (v as u128 * u2 as u128).wrapping_add(rem);
    let (mut q1, q0) = ((q >> 64) as u64, q as u64);
    let r1 = u1.wrapping_sub(q1.wrapping_mul(d1));
    let mut r = ((r1 as u128) << 64 | next as u128)
        .wrapping_sub(d0 as u128 * q1 as u128)
        .wrapping_sub(d);
    q1 = q1.wrapping_add(1);
    if (r >> 64) as u64 >= q0 {
        q1 = q1.wrapping_sub(1);
        r = r.wrapping_add(d);
    }
    if r >= d {
        q1 = q1.wrapping_add(1);
        r -= d;
    }
    (q1, r)
}

impl Reciprocal {
    /// The reciprocal of a divisor whose top bit is set.
    #[inline]
    pub(crate) const fn of_normal(d: u64) -> Reciprocal {
        Reciprocal {
            d,
            v: reciprocal_word(d),
            shift: 0,
        }
    }

    /// The divisor, moved up until its top bit is set.
    #[inline]
    pub(crate) const fn divisor(&self) -> u64 {
        self.d
    }

    /// Divides `hi:lo` by a divisor whose top bit is set, for `hi` below
    /// it.
    #[inline(always)]
    pub(crate) const fn div_normal(&self, hi: u64, lo: u64) -> (u64, u64) {
        let q = self.v as u128 * hi as u128 + ((hi as u128) << 64 | lo as u128);
        let (mut q1, q0) = (((q >> 64) as u64).wrapping_add(1), q as u64);
        let mut r = lo.wrapping_sub(q1.wrapping_mul(self.d));
        if r > q0 {
            q1 = q1.wrapping_sub(1);
            r = r.wrapping_add(self.d);
        }
        if r >= self.d {
            q1 += 1;
            r -= self.d;
        }
        (q1, r)
    }
}

/// Divides `rem * 10^18 + next` by the divisor of `k`, for `rem` below it.
/// The quotient is then below 10^18.
///
/// This is the division of two words by one of Möller and Granlund,
/// "Improved division by invariant integers". The dividend is below the
/// divisor times 10^18, so moving it up with the divisor keeps it within
/// 128 bits.
#[inline(always)]
fn div_step(rem: u64, next: u64, k: &Reciprocal) -> (u64, u64) {
    let n = (rem as u128 * R as u128 + next as u128) << k.shift;
    let (u1, u0) = ((n >> 64) as u64, n as u64);
    let q = k.v as u128 * u1 as u128 + n;
    let (mut q1, q0) = (((q >> 64) as u64).wrapping_add(1), q as u64);
    let mut r = u0.wrapping_sub(q1.wrapping_mul(k.d));
    if r > q0 {
        q1 = q1.wrapping_sub(1);
        r = r.wrapping_add(k.d);
    }
    if r >= k.d {
        q1 += 1;
        r -= k.d;
    }
    (q1, r >> k.shift)
}

/// The range of non-zero digits of `x`, counted from the last word as digit
/// zero, or `None` for zero.
#[inline(always)]
fn digit_range<const N: usize>(x: &[u64; N]) -> Option<(usize, usize)> {
    let mut lo = 0;
    while lo < N && x[N - 1 - lo] == 0 {
        lo += 1;
    }
    if lo == N {
        return None;
    }
    let mut hi = N - 1;
    while x[N - 1 - hi] == 0 {
        hi -= 1;
    }
    Some((lo, hi))
}

/// `x * y` cut short at the last decimal place, whether the product was too
/// large for the type, and whether non-zero digits were dropped. When it was
/// too large the digits returned mean nothing.
///
/// It is the schoolbook product on eighteen-digit words, a column at a time.
/// A column is at most eight products below 10^36 and a carry, which stays
/// under the 2^123 that `div_r` accepts. The lowest `F` columns lie below
/// the last decimal place, and anything above the type's width is the
/// overflow. Words that are zero at either end of an operand are passed
/// over, so a number of a few digits costs a few multiplications however
/// wide the type.
#[inline(always)]
pub(crate) fn mul_mag<const N: usize, const F: usize>(
    x: &[u64; N],
    y: &[u64; N],
) -> ([u64; N], bool, bool) {
    let mut z = [0u64; N];
    // The two words either side of the decimal point. A price, a quantity or
    // a rate has all its digits there, whatever the width of the type, and
    // the product of two such is four words computed in a straight line.
    let (units, tenths) = (N - F - 1, N - F);
    let mut elsewhere = 0;
    for i in 0..N {
        if i != units && i != tenths {
            elsewhere |= x[i] | y[i];
        }
    }
    if elsewhere == 0 {
        let (above, whole, frac, below) = mul18(x[units], x[tenths], y[units], y[tenths]);
        z[units] = whole;
        z[tenths] = frac;
        let over = if units > 0 {
            z[units - 1] = above;
            false
        } else {
            above != 0
        };
        let inexact = if tenths + 1 < N {
            z[tenths + 1] = below;
            false
        } else {
            below != 0
        };
        return (z, over, inexact);
    }
    mul_columns::<N, F>(x, y)
}

/// `mul_mag` for operands of any shape: the schoolbook product, a column at
/// a time.
#[inline(never)]
fn mul_columns<const N: usize, const F: usize>(
    x: &[u64; N],
    y: &[u64; N],
) -> ([u64; N], bool, bool) {
    let mut z = [0u64; N];
    // The columns that can hold anything. A type of up to four words takes
    // them all, so that the loops have fixed bounds and are laid out in a
    // straight line; a wider one passes over the zero words at either end
    // of its operands.
    let (xl, xh, yl, yh) = if N <= 4 {
        (0, N - 1, 0, N - 1)
    } else {
        let (Some((xl, xh)), Some((yl, yh))) = (digit_range(x), digit_range(y)) else {
            return (z, false, false);
        };
        (xl, xh, yl, yh)
    };
    // Each column is reduced on its own to a quotient and a remainder below
    // 2 * 10^18, so that no reduction waits for the one before it. What a
    // column holds is then its remainder and the quotient of the column
    // below: under 10 * 10^18, which fits a word.
    let mut t = [0u64; 2 * MAX_WORDS];
    let (low, top) = (xl + yl, xh + yh);
    let mut below = 0u64;
    for k in low..=top {
        let mut acc = 0u128;
        let from = xl.max(k.saturating_sub(yh));
        let to = xh.min(k - yl);
        for i in from..=to {
            acc += x[N - 1 - i] as u128 * y[N - 1 - (k - i)] as u128;
        }
        let q = (((acc >> 59) as u64 as u128 * BARRETT as u128) >> 64) as u64;
        t[k] = (acc as u64).wrapping_sub(q.wrapping_mul(R)) + below;
        below = q;
    }
    t[top + 1] = below;
    // Joining them up takes additions alone: what spills from a column is
    // at most 9, and with it the column passes 10^18 at most once.
    let (mut over, mut inexact) = (0u64, 0u64);
    let (mut spill, mut carry) = (0u64, 0u64);
    #[allow(clippy::needless_range_loop)] // k places the word as well
    for k in low..top + 2 {
        let v = t[k];
        let e = v / R;
        let mut d = v - e * R + spill + carry;
        carry = (d >= R) as u64;
        d -= carry * R;
        spill = e;
        if k < F {
            inexact |= d;
        } else if k < F + N {
            z[N - 1 - (k - F)] = d;
        } else {
            over |= d;
        }
    }
    (z, over != 0, inexact != 0)
}

/// A divisor whose digits fit one word once it is moved up by `shift`
/// decimal digits: the word `d` followed by `zeros` zero words.
struct ShortDivisor {
    d: u64,
    shift: usize,
    zeros: usize,
}

/// Takes `y`, which must not be zero, as a short divisor if it is one: its
/// digits span no more than eighteen places and no more than two words.
#[inline]
fn short_divisor<const N: usize>(y: &[u64; N]) -> Option<ShortDivisor> {
    let mut vh = N - 1;
    while y[vh] == 0 {
        vh -= 1;
    }
    let mut vl = 0;
    while y[vl] == 0 {
        vl += 1;
    }
    if vl == vh {
        return Some(ShortDivisor {
            d: y[vh],
            shift: 0,
            zeros: N - 1 - vh,
        });
    }
    if vh != vl + 1 {
        return None;
    }
    // Moved up by the zeros the first word begins with, its digits fill the
    // word, and the digits of the second must then fit what is left of it.
    let lead = WORD_DIGITS - dec_digits(y[vl]);
    if lead == 0 {
        return None;
    }
    let cut = POW10[WORD_DIGITS - lead];
    let low = y[vh];
    if !low.is_multiple_of(cut) {
        return None;
    }
    Some(ShortDivisor {
        d: y[vl] * POW10[lead] + low / cut,
        shift: lead,
        zeros: N - 1 - vl,
    })
}

/// The number of decimal digits of `v`, which is zero for zero.
#[inline]
pub(crate) fn dec_digits(v: u64) -> usize {
    let mut n = 0;
    while n < 19 && v >= POW10[n] {
        n += 1;
    }
    n
}

/// `x * 10^(18 F) / y` cut short, for a short divisor: the quotient of the
/// two values at the scale of the type. `None` when the divisor is not short.
///
/// Both operands are first moved up by the same few digits, so that the
/// divisor becomes one word `d` followed by zero words. Those zero words
/// take as many words off the end of the dividend, and what is left is
/// divided by `d` a word at a time. The running remainder is below `d`, so
/// each step divides a number below `d * 10^18` and gives one more word of
/// the quotient.
#[inline]
fn div_short<const N: usize, const F: usize>(
    x: &[u64; N],
    y: &[u64; N],
) -> Option<([u64; N], bool, bool)> {
    let ShortDivisor { d, shift, zeros } = short_divisor(y)?;

    // The dividend: x moved up by `shift` digits, in N + 1 words, and then
    // the F zero words of the scaling.
    let mut a = [0u64; 2 * MAX_WORDS + 1];
    if shift == 0 {
        a[1..=N].copy_from_slice(x);
    } else {
        // Moving a word up by whole digits splits it in two, and the top of
        // one word fits beside the bottom of the next with nothing carried.
        let p = POW10[shift] as u128;
        for i in 0..N {
            let (hi, lo) = div_r(x[i] as u128 * p);
            a[i] += hi;
            a[i + 1] = lo;
        }
    }
    let kept = N + 1 + F - zeros;
    let mut dropped = 0u64;
    for w in &a[kept.min(N + 1)..=N] {
        dropped |= *w;
    }

    let k = reciprocal(d);
    let mut q = [0u64; N];
    let (mut rem, mut over) = (0u64, 0u64);
    for (j, &next) in a[..kept].iter().enumerate() {
        if rem | next == 0 {
            continue;
        }
        // The first word with anything in it has nothing above it, and is
        // divided as it stands.
        let (digit, r) = if rem == 0 {
            (next / d, next % d)
        } else {
            div_step(rem, next, &k)
        };
        rem = r;
        if j + N >= kept {
            q[j + N - kept] = digit;
        } else {
            over |= digit;
        }
    }
    Some((q, over != 0, rem | dropped != 0))
}

/// The limbs of a magnitude: each word as two numbers below 10^9.
#[inline]
pub(crate) fn to_limbs<const N: usize>(m: &[u64; N]) -> [u32; limbs::MAX_LIMBS] {
    let mut l = [0u32; limbs::MAX_LIMBS];
    for i in 0..N {
        l[2 * i] = (m[i] / limbs::RADIX) as u32;
        l[2 * i + 1] = (m[i] % limbs::RADIX) as u32;
    }
    l
}

/// The reverse of `to_limbs`.
#[inline]
pub(crate) fn from_limbs<const N: usize>(l: &[u32]) -> [u64; N] {
    let mut m = [0u64; N];
    for i in 0..N {
        m[i] = l[2 * i] as u64 * limbs::RADIX + l[2 * i + 1] as u64;
    }
    m
}

/// `x * 10^(18 F) / y` cut short, whether the quotient was too large for the
/// type, and whether anything was left over. `y` must not be zero.
#[inline]
pub(crate) fn div_mag<const N: usize, const F: usize>(
    x: &[u64; N],
    y: &[u64; N],
) -> ([u64; N], bool, bool) {
    if let Some(r) = div_short::<N, F>(x, y) {
        return r;
    }
    div_mag_long::<N, F>(x, y)
}

/// Room for a dividend moved up by the decimal places of the widest type,
/// and one word more for its scaling.
const LONG: usize = 2 * MAX_WORDS + 2;

/// The outcome of `div_long`, least significant word first.
struct LongDiv {
    q: [u64; LONG],
    r: [u64; MAX_WORDS],
}

/// The whole number of times `y` goes into `x * 10^(18 up)`, and what is
/// left over. `y` must not be zero.
///
/// It is Knuth's algorithm D on words of eighteen digits. Zero words at the
/// end of the divisor are cancelled against the dividend first. Both are
/// then scaled so that the divisor's first word is at least half of 10^18,
/// which keeps a quotient word estimated from the first word of the divisor
/// within two of the true one; the second word settles it to within one,
/// and the subtraction finds that one out. The estimate is a division by
/// the same word every time, so it is done with a reciprocal.
fn div_long<const N: usize>(x: &[u64; N], y: &[u64; N], up: usize, want_rem: bool) -> LongDiv {
    let mut out = LongDiv {
        q: [0; LONG],
        r: [0; MAX_WORDS],
    };
    let mut u = [0u64; LONG];
    let mut v = [0u64; MAX_WORDS];
    for i in 0..N {
        u[up + i] = x[N - 1 - i];
        v[i] = y[N - 1 - i];
    }
    let mut n = N;
    while v[n - 1] == 0 {
        n -= 1;
    }
    let mut zeros = 0;
    while v[zeros] == 0 {
        zeros += 1;
    }
    let mut m = N + up;
    while m > zeros && u[m - 1] == 0 {
        m -= 1;
    }
    // The words of the dividend beside the divisor's zeros are left over
    // whatever the quotient.
    out.r[..zeros].copy_from_slice(&u[..zeros]);
    let (n, m) = (n - zeros, m - zeros);
    let (u, v) = (&mut u[zeros..], &mut v[zeros..]);
    if m < n {
        out.r[zeros..zeros + m].copy_from_slice(&u[..m]);
        return out;
    }
    if n == 1 {
        let k = reciprocal(v[0]);
        let mut rem = 0u64;
        for j in (0..m).rev() {
            (out.q[j], rem) = div_step(rem, u[j], &k);
        }
        out.r[zeros] = rem;
        return out;
    }

    let scale = R / (v[n - 1] + 1);
    // A quotient of one word, which is what a remainder is mostly wanted
    // with, gives the remainder directly from the operands as they came.
    let direct = want_rem && scale > 1 && m == n;
    let mut plain = ([0u64; MAX_WORDS + 1], [0u64; MAX_WORDS]);
    if direct {
        plain.0[..n].copy_from_slice(&u[..n]);
        plain.1[..n].copy_from_slice(&v[..n]);
    }
    if scale > 1 {
        scale_up(&mut v[..n], scale);
        u[m] = scale_up(&mut u[..m], scale);
    }
    let (v1, v2) = (v[n - 1], v[n - 2]);
    let k = reciprocal(v1);
    for j in (0..=m - n).rev() {
        let (top, next) = (u[j + n], u[j + n - 1]);
        let (mut qhat, mut rhat) = if top >= v1 {
            (R - 1, next + v1)
        } else {
            div_step(top, next, &k)
        };
        while rhat < R
            && qhat as u128 * v2 as u128 > rhat as u128 * R as u128 + u[j + n - 2] as u128
        {
            qhat -= 1;
            rhat += v1;
        }
        let negative = mul_sub(&mut u[j..=j + n], &v[..n], qhat);
        let d = u[j + n];
        if negative {
            // One too many: put the divisor back once.
            qhat -= 1;
            let mut c = 0u64;
            for i in 0..n {
                let s = u[j + i] + v[i] + c;
                c = (s >= R) as u64;
                u[j + i] = s - c * R;
            }
            u[j + n] = d.wrapping_add(c);
        }
        out.q[j] = qhat;
    }
    // What is left is the remainder times the scale. Whether it is zero
    // does not depend on the scale, and that is all a caller that did not
    // ask for it looks at.
    if direct {
        mul_sub(&mut plain.0[..=n], &plain.1[..n], out.q[0]);
        out.r[zeros..zeros + n].copy_from_slice(&plain.0[..n]);
        return out;
    }
    if scale > 1 && want_rem {
        let k = reciprocal(scale);
        let mut rem = 0u64;
        for w in u[..n].iter_mut().rev() {
            (*w, rem) = div_step(rem, *w, &k);
        }
    }
    out.r[zeros..zeros + n].copy_from_slice(&u[..n]);
    out
}

/// Takes `q` times `v` away from `u`, which is one word longer than `v`, both
/// least significant word first, and reports whether that left `u` below
/// zero. If so its top word has wrapped, and adding `v` back restores it.
///
/// Each product is split into two words on its own, so that none waits for
/// another, and what joins them is additions: a word loses the low half of
/// its product, the high half of the one below and what that one borrowed.
#[inline(always)]
fn mul_sub(u: &mut [u64], v: &[u64], q: u64) -> bool {
    let n = v.len();
    let (mut high, mut borrow) = (0u64, 0u64);
    for i in 0..n {
        let (hi, lo) = div_r(q as u128 * v[i] as u128);
        let mut d = u[i] as i64 - (lo + high + borrow) as i64;
        let first = (d < 0) as u64;
        d += (first * R) as i64;
        let second = (d < 0) as u64;
        d += (second * R) as i64;
        u[i] = d as u64;
        borrow = first + second;
        high = hi;
    }
    let (d, negative) = u[n].overflowing_sub(high + borrow);
    u[n] = d;
    negative
}

/// Multiplies the words of `w`, least significant first, by `scale`, which
/// is at most half of 10^18, and returns the word carried out of the top.
///
/// Each product is split into two words on its own, and the halves are
/// joined with additions, so that no multiplication waits for another.
#[inline]
fn scale_up(w: &mut [u64], scale: u64) -> u64 {
    let (mut high, mut carry) = (0u64, 0u64);
    for w in w.iter_mut() {
        let (hi, lo) = div_r(*w as u128 * scale as u128);
        let d = lo + high + carry;
        carry = (d >= R) as u64;
        *w = d - carry * R;
        high = hi;
    }
    high + carry
}

/// `div_mag` by long division, for a divisor of any length.
#[inline(never)]
pub(crate) fn div_mag_long<const N: usize, const F: usize>(
    x: &[u64; N],
    y: &[u64; N],
) -> ([u64; N], bool, bool) {
    let d = div_long(x, y, F, false);
    let mut q = [0u64; N];
    for i in 0..N {
        q[N - 1 - i] = d.q[i];
    }
    let over = d.q[N..].iter().any(|&w| w != 0);
    let inexact = d.r.iter().any(|&w| w != 0);
    (q, over, inexact)
}

/// The outcome of `div_whole`.
pub(crate) struct WholeDiv<const N: usize> {
    /// The whole number of times the divisor goes into the dividend.
    q: [u64; N],
    /// What is left over.
    r: [u64; N],
    /// The quotient was too large for the type.
    over: bool,
    /// Something was left over.
    inexact: bool,
    /// The last digit of the quotient is odd.
    odd: bool,
}

/// The quotient of `x / y` cut to a whole number, and the remainder. `y` must
/// not be zero.
#[inline(never)]
fn div_whole<const N: usize, const F: usize>(x: &[u64; N], y: &[u64; N]) -> WholeDiv<N> {
    let d = div_long(x, y, 0, true);
    let (mut q, mut r) = ([0u64; N], [0u64; N]);
    for i in 0..N - F {
        q[N - F - 1 - i] = d.q[i];
    }
    for i in 0..N {
        r[N - 1 - i] = d.r[i];
    }
    WholeDiv {
        q,
        r,
        over: d.q[N - F..].iter().any(|&w| w != 0),
        inexact: d.r.iter().any(|&w| w != 0),
        odd: d.q[0] & 1 == 1,
    }
}

/// Adds `y` to `total` in place, for two exact values of one sign whose
/// sum is in range, and reports whether it did. A running total is nearly
/// always this.
#[inline(always)]
pub(crate) fn add_plain<const N: usize>(total: &mut [u64; N], y: &[u64; N]) -> bool {
    if (marked(total) | marked(y)) != 0 || (total[0] ^ y[0]) & NEG_BIT != 0 {
        return false;
    }
    // The top word is worked out first, from a carry found without
    // changing anything, so that a sum out of range leaves the total as it
    // was.
    let mut carry = 0;
    for i in (1..N).rev() {
        carry = (total[i] + y[i] + carry >= R) as u64;
    }
    let top = (total[0] & DIGIT_MASK) + (y[0] & DIGIT_MASK) + carry;
    if top >= R {
        return false;
    }
    let mut carry = 0;
    for i in (1..N).rev() {
        let s = total[i] + y[i] + carry;
        carry = (s >= R) as u64;
        total[i] = s - carry * R;
    }
    total[0] = top | (total[0] & NEG_BIT);
    true
}

/// `x + y`, or `x - y` when `sub` is set.
#[inline]
pub(crate) fn add<const N: usize>(x: &[u64; N], y: &[u64; N], sub: bool) -> [u64; N] {
    if (marked(x) | marked(y)) == 0 {
        // Two exact values: by far the most common case.
        let (mx, my) = (mag(x), mag(y));
        let negative = x[0] & NEG_BIT != 0;
        if negative == ((y[0] & NEG_BIT != 0) != sub) {
            let (z, carry) = add_mag(&mx, &my);
            let f = if negative { NEG } else { 0 };
            return if carry { overflow(f) } else { finish(z, f) };
        }
        // Opposite signs: the larger magnitude gives the sign.
        return match cmp_mag(&mx, &my) {
            0 => [0; N],
            c => {
                let z = if c > 0 {
                    sub_mag(&mx, &my)
                } else {
                    sub_mag(&my, &mx)
                };
                with_flags(z, if negative == (c > 0) { NEG } else { 0 })
            }
        };
    }
    add_signed(x, y, sub)
}

fn add_signed<const N: usize>(x: &[u64; N], y: &[u64; N], sub: bool) -> [u64; N] {
    let (fx, mut fy) = (flags(x), flags(y));
    if sub {
        fy ^= NEG;
    }
    if (fx | fy) & NAN != 0 {
        return nan();
    }
    let (mx, my) = (mag(x), mag(y));
    let mut inexact = approx_of(fx | fy);
    if (fx | fy) & OVER != 0 {
        // An overflow moved further out, or not moved at all, is still an
        // overflow. Moved back toward zero by any amount it may be in range
        // again, and nothing is known.
        return if fx & fy & OVER != 0 {
            if (fx ^ fy) & NEG != 0 {
                nan()
            } else {
                overflow(fx & NEG | inexact)
            }
        } else if fx & OVER != 0 && pushes_out(&my, fy, fx) {
            overflow(fx & NEG | inexact)
        } else if fy & OVER != 0 && pushes_out(&mx, fx, fy) {
            overflow(fy & NEG | inexact)
        } else {
            nan()
        };
    }
    // A truncated value and an exact one. The true sum is the stored one and
    // what the truncated operand dropped, which is less than a unit in the
    // last place on that operand's side of zero. Where that is the side the
    // sum is on, the stored sum is the true one cut short. Where it is the
    // other side, the true sum is short of the stored one, and cut short it
    // is one unit less. Either way the result is truncated.
    let mut lean = -1; // which operand, if exactly one, is truncated and the other exact
    if truncated(fx) && fy & INEXACT == 0 {
        lean = 0;
        inexact = INEXACT;
    } else if truncated(fy) && fx & INEXACT == 0 {
        lean = 1;
        inexact = INEXACT;
    }
    if (fx ^ fy) & NEG == 0 {
        let (z, carry) = add_mag(&mx, &my);
        if carry {
            return overflow(fx & NEG | inexact);
        }
        return finish(z, fx & NEG | inexact);
    }
    match cmp_mag(&mx, &my) {
        1 => {
            let mut z = sub_mag(&mx, &my);
            if lean == 1 {
                dec_mag(&mut z, N - 1);
            }
            with_flags(z, fx & NEG | inexact)
        }
        -1 => {
            let mut z = sub_mag(&my, &mx);
            if lean == 0 {
                dec_mag(&mut z, N - 1);
            }
            with_flags(z, fy & NEG | inexact)
        }
        _ => {
            // The stored values cancel, so what is left is whatever the
            // inexact operand dropped. With one inexact operand that has its
            // sign; with two of opposite signs nothing is known.
            let sign = if fy & INEXACT == 0 {
                fx & NEG
            } else if fx & INEXACT == 0 {
                fy & NEG
            } else {
                0
            };
            zero(inexact | sign)
        }
    }
}

/// Whether adding the finite `v`, whose flags are `fv`, to an overflow whose
/// flags are `fo` certainly leaves it out of range: whether `v` is exactly
/// zero or has the overflow's sign.
fn pushes_out<const N: usize>(v: &[u64; N], fv: u32, fo: u32) -> bool {
    if fv & INEXACT == 0 && is_zero_mag(v) {
        return true; // whatever sign flag a subtraction has given it
    }
    (fv ^ fo) & NEG == 0
}

/// Whether multiplying a value whose flags are `fx` by `y`, whose flags are
/// `fy`, leaves its digits as they are: whether it is truncated and `y`
/// exactly one or minus one.
fn keeps_digits<const N: usize, const F: usize>(y: &[u64; N], fx: u32, fy: u32) -> bool {
    fy & MARKS == 0 && truncated(fx) && cmp_one::<N, F>(y) == 0
}

/// Compares a magnitude with one.
fn cmp_one<const N: usize, const F: usize>(x: &[u64; N]) -> i32 {
    let units = N - F - 1;
    for w in &x[..units] {
        if *w != 0 {
            return 1;
        }
    }
    match x[units] {
        0 => return -1,
        1 => {}
        _ => return 1,
    }
    for w in &x[units + 1..] {
        if *w != 0 {
            return 1;
        }
    }
    0
}

/// Whether `x`, whose flags are `f`, is exactly zero.
#[inline]
fn exact_zero<const N: usize>(x: &[u64; N], f: u32) -> bool {
    f & (NAN | OVER | INEXACT) == 0 && is_zero_mag(x)
}

/// Whether the true magnitude of `y`, whose flags are `fy`, is certainly no
/// more than one. An exact `y` is compared as it stands. An inexact one has
/// an error of unknown size, so it has to be clear of one by a margin no
/// chain of operations could plausibly cover: below a half.
fn at_most_one<const N: usize, const F: usize>(y: &[u64; N], fy: u32) -> bool {
    if fy & INEXACT == 0 {
        return cmp_one::<N, F>(y) <= 0;
    }
    let units = N - F - 1;
    for w in &y[..=units] {
        if *w != 0 {
            return false;
        }
    }
    y[units + 1] < R / 2
}

/// Whether the true magnitude of `y` is certainly no less than one: for an
/// inexact `y`, at least two.
fn at_least_one<const N: usize, const F: usize>(y: &[u64; N], fy: u32) -> bool {
    if fy & INEXACT == 0 {
        return cmp_one::<N, F>(y) >= 0;
    }
    let units = N - F - 1;
    for w in &y[..units] {
        if *w != 0 {
            return true;
        }
    }
    y[units] >= 2
}

/// `x * y`.
#[inline]
pub(crate) fn mul<const N: usize, const F: usize>(x: &[u64; N], y: &[u64; N]) -> [u64; N] {
    if (marked(x) | marked(y)) == 0 {
        // Exact operands.
        let (z, over, inexact) = mul_mag::<N, F>(&mag(x), &mag(y));
        let mut f = ((x[0] ^ y[0]) >> 63) as u32;
        if over {
            return overflow(f);
        }
        if inexact {
            f |= INEXACT; // of exact operands, so truncated
        }
        return finish(z, f);
    }
    mul_marked::<N, F>(x, y)
}

#[inline(never)]
fn mul_marked<const N: usize, const F: usize>(x: &[u64; N], y: &[u64; N]) -> [u64; N] {
    let (fx, fy) = (flags(x), flags(y));
    if (fx | fy) & NAN != 0 {
        return nan();
    }
    let (mx, my) = (mag(x), mag(y));
    let mut f = (fx ^ fy) & NEG | approx_of(fx | fy);
    if (fx | fy) & (OVER | INEXACT) != 0 && (exact_zero(&mx, fx) || exact_zero(&my, fy)) {
        // Exactly zero times any number is exactly zero. A value that claims
        // nothing may stand for no number at all, and then nothing is
        // claimed here.
        return if indefinite(fx) || indefinite(fy) {
            zero(MARKS)
        } else {
            zero(0)
        };
    }
    if (fx | fy) & OVER != 0 {
        // The product is certainly out of range only if the other operand is
        // certainly at least one in magnitude.
        let (other, fo) = if fy & OVER != 0 { (&mx, fx) } else { (&my, fy) };
        return if fx & fy & OVER != 0 || at_least_one::<N, F>(other, fo) {
            overflow(f)
        } else {
            nan() // an unknown huge value scaled down by an unknown amount
        };
    }
    if f & INEXACT != 0 {
        // One or minus one times a truncated value is that value.
        if keeps_digits::<N, F>(&my, fx, fy) {
            return with_flags(mx, f & !APPROX);
        }
        if keeps_digits::<N, F>(&mx, fy, fx) {
            return with_flags(my, f & !APPROX);
        }
    }
    let (z, over, inexact) = mul_mag::<N, F>(&mx, &my);
    if over {
        return overflow(f);
    }
    if inexact {
        f |= INEXACT;
    }
    finish(z, f)
}

/// Whether the magnitude `m` has no fraction.
#[inline]
fn whole_mag<const N: usize, const F: usize>(m: &[u64; N]) -> bool {
    let mut frac = 0;
    for w in &m[N - F..] {
        frac |= *w;
    }
    frac == 0
}

/// `x / y`.
#[inline]
pub(crate) fn div<const N: usize, const F: usize>(x: &[u64; N], y: &[u64; N]) -> [u64; N] {
    let (fx, fy) = (flags(x), flags(y));
    let (mx, my) = (mag(x), mag(y));
    if (fx | fy) & NAN != 0 || is_zero_mag(&my) {
        return nan();
    }
    let mut f = (fx ^ fy) & NEG | approx_of(fx | fy);
    if (fx | fy) & (OVER | INEXACT) != 0 {
        if exact_zero(&mx, fx) {
            // Such a divisor may truly be zero, whatever its digits. Exactly
            // zero divided by anything else is exactly zero.
            return if indefinite(fy) { zero(MARKS) } else { zero(0) };
        }
        if (fx | fy) & OVER != 0 {
            return if fy & OVER != 0 || !at_most_one::<N, F>(&my, fy) {
                nan() // the size of the quotient is unknown
            } else {
                overflow(f)
            };
        }
    }
    // A truncated value divided by an exact whole number is truncated still:
    // what is over is still less than the divisor, so the true quotient is
    // the stored one and a fraction of a unit.
    let whole = truncated(fx) && fy & MARKS == 0 && whole_mag::<N, F>(&my);
    let (z, over, inexact) = div_mag::<N, F>(&mx, &my);
    if over {
        return overflow(f);
    }
    if whole {
        f &= !APPROX;
    } else if inexact {
        f |= INEXACT; // of exact operands, so truncated; else already marked
    }
    finish(z, f)
}

/// The quotient of `x / y` cut to a whole number, and the remainder, so that
/// `x = q * y + r` with `r` taking the sign of `x`.
///
/// The remainder always fits. The quotient overflows when it is too large
/// for the type, and the remainder is then still right.
pub(crate) fn div_rem<const N: usize, const F: usize>(
    x: &[u64; N],
    y: &[u64; N],
) -> ([u64; N], [u64; N]) {
    let (fx, fy) = (flags(x), flags(y));
    let (mx, my) = (mag(x), mag(y));
    if (fx | fy) & NAN != 0 || is_zero_mag(&my) || fx & fy & OVER != 0 {
        return (nan(), nan());
    }
    if (fx | fy) & (OVER | INEXACT) != 0 {
        if exact_zero(&mx, fx) && !indefinite(fy) {
            return ([0; N], [0; N]);
        }
        if fy & (OVER | INEXACT) == OVER && fx & APPROX == 0 {
            // A finite value is smaller than any overflow: it goes zero
            // times and is all remainder. That takes an overflow that is
            // certain and a dividend that is certainly finite.
            return ([0; N], *x);
        }
        if fy & OVER != 0 {
            // The same answer on the digits, and no more than that.
            return (zero(MARKS), with_flags(*x, MARKS));
        }
        if fx & OVER != 0 {
            let q = if at_most_one::<N, F>(&my, fy) {
                overflow((fx ^ fy) & NEG | approx_of(fx | fy))
            } else {
                nan()
            };
            return (q, nan()); // the remainder of an unknown dividend is unknown
        }
    }
    let inexact = approx_of(fx | fy);
    let d = div_whole::<N, F>(&mx, &my);
    let q = if d.over {
        overflow((fx ^ fy) & NEG | inexact)
    } else {
        finish(d.q, (fx ^ fy) & NEG | inexact)
    };
    (q, finish(d.r, fx & NEG | inexact))
}

/// Folds the digits an inexact value has lost into a rounding decision. They
/// are a non-zero amount below the last stored place, on the side away from
/// zero: so something was discarded, and a discarded part that looks like
/// exactly half is really just above it.
#[inline]
fn sticky_tail(half: i32) -> (i32, bool) {
    (if half == 0 { 1 } else { half }, true)
}

/// Whether a magnitude should be rounded away from zero. `half` compares the
/// discarded part with half a unit in the last kept place, `sticky` says
/// whether anything non-zero was discarded, `odd` whether the last kept digit
/// is odd, and `neg` whether the value is negative.
#[inline]
fn round_up(mode: RoundMode, half: i32, sticky: bool, odd: bool, neg: bool) -> bool {
    match mode {
        RoundMode::Towards => false,
        RoundMode::Away => sticky,
        RoundMode::HalfDown => half > 0,
        RoundMode::HalfUp => half >= 0,
        RoundMode::HalfEven => half > 0 || (half == 0 && odd),
        RoundMode::Ceiling => sticky && !neg,
        RoundMode::Floor => sticky && neg,
    }
}

/// Whether `mode` rounds a value with flags `f` away from zero whenever it
/// has anything to round, so that it can only move an overflow further out.
fn outward(mode: RoundMode, f: u32) -> bool {
    round_up(mode, -1, true, false, f & NEG != 0)
}

/// Whether `mode` rounds to the nearest, and so has to know which side of a
/// half-way point a value is on.
fn half_mode(mode: RoundMode) -> bool {
    matches!(
        mode,
        RoundMode::HalfDown | RoundMode::HalfUp | RoundMode::HalfEven
    )
}

/// Compares a discarded leading part `d` with `half`, using `below` to break
/// the tie when lower digits are also non-zero.
#[inline]
fn cmp_half(d: u64, half: u64, below: bool) -> i32 {
    if d > half {
        1
    } else if d < half {
        -1
    } else if below {
        1
    } else {
        0
    }
}

/// `x` rounded to `places` decimal places. A negative `places` rounds to the
/// left of the decimal point.
///
/// The result is exact wherever that is certain. An exact `x` always rounds
/// to an exact result. A truncated `x` is its stored digits and a little
/// more, less than one unit in the last place, which settles every case but
/// one: at the last stored place a half mode cannot tell whether the lost
/// digits reach half a unit, and the stored digits are returned as they
/// stand, marked approximate. An approximate `x` has its stored digits
/// rounded and stays approximate.
///
/// An overflow stays an overflow while the rounding unit divides the limit
/// of the range, which it does unless the unit is larger than the range.
/// Then only a mode that rounds it further out keeps it an overflow.
pub(crate) fn round<const N: usize, const F: usize>(
    x: &[u64; N],
    places: i64,
    mode: RoundMode,
) -> [u64; N] {
    let fx = flags(x);
    let whole = ((N - F) * WORD_DIGITS) as i64;
    let frac_digits = (F * WORD_DIGITS) as i64;
    if fx & NAN != 0 {
        return nan();
    }
    if fx & OVER != 0 {
        if places < -whole && !outward(mode, fx) {
            return nan();
        }
        return overflow(fx);
    }
    let neg = fx & NEG;
    let tail = truncated(fx);
    let mut out = neg; // the flags of the result
    if fx & APPROX != 0 {
        out |= MARKS;
    }
    let mut z = mag(x);
    if places <= -whole {
        // No digit survives. Only at exactly one unit above the top digit
        // can the value reach half a unit: half a word in the leading word.
        let mut half = -1;
        if places == -whole {
            let mut rest = 0;
            for w in &z[1..] {
                rest |= *w;
            }
            half = cmp_half(z[0], R / 2, rest != 0);
        }
        let mut sticky = !is_zero_mag(&z);
        if tail {
            (half, sticky) = sticky_tail(half);
        }
        return if round_up(mode, half, sticky, false, neg != 0) {
            overflow(out)
        } else {
            zero(out)
        };
    }
    if places >= frac_digits {
        // Every stored digit is kept. Only the lost digits are in question,
        // and only for a truncated value is anything known of them: enough
        // for a directed mode, and not for a half mode.
        if !tail {
            return finish(z, fx);
        }
        if half_mode(mode) {
            return finish(z, fx | APPROX);
        }
        if round_up(mode, 1, tail, false, neg != 0) && inc_mag(&mut z, N - 1) {
            return overflow(neg);
        }
        return finish(z, neg);
    }

    let drop = (frac_digits - places) as usize; // decimal digits to discard, at least 1
    let li = N - 1 - drop / WORD_DIGITS;
    let rd = drop % WORD_DIGITS;

    // Everything below word li is discarded outright.
    let mut lower = 0;
    for w in &z[li + 1..] {
        lower |= *w;
    }
    let (mut half, mut sticky, odd);
    if rd == 0 {
        // The cut falls between words: the first discarded word decides.
        let mut rest = 0;
        for w in &z[li + 2..] {
            rest |= *w;
        }
        half = cmp_half(z[li + 1], R / 2, rest != 0);
        sticky = lower != 0;
        odd = z[li] & 1 != 0;
    } else {
        let p = POW10[rd];
        let d = z[li] % p;
        z[li] -= d;
        half = cmp_half(d, p / 2, lower != 0);
        sticky = d | lower != 0;
        odd = (z[li] / p) & 1 != 0;
    }
    for w in &mut z[li + 1..] {
        *w = 0;
    }
    if tail {
        (half, sticky) = sticky_tail(half);
    }
    if round_up(mode, half, sticky, odd, neg != 0) {
        let carry = if rd == 0 {
            inc_mag(&mut z, li)
        } else {
            z[li] += POW10[rd];
            if z[li] >= R {
                z[li] -= R;
                li == 0 || inc_mag(&mut z, li - 1)
            } else {
                false
            }
        };
        if carry {
            return overflow(out);
        }
    }
    finish(z, out)
}

/// The multiple of `y` nearest to `x` under `mode`. The sign of `y` does not
/// matter.
///
/// The result is exact under the same rule as `round`, of which this is the
/// general form, with one addition: a multiple of an inexact `y` is
/// approximate. One case cannot be settled: a truncated `x` under a half
/// mode, when what it lost decides whether it reaches the half-way point
/// between two multiples. The stored digits are then rounded, and the result
/// is approximate.
///
/// It is computed as `x - (x mod y)`, plus one more `y` when rounding away
/// from zero, so no digit is ever lost and the quotient never has to fit.
pub(crate) fn quantize<const N: usize, const F: usize>(
    x: &[u64; N],
    y: &[u64; N],
    mode: RoundMode,
) -> [u64; N] {
    let (fx, fy) = (flags(x), flags(y));
    let (mx, my) = (mag(x), mag(y));
    if (fx | fy) & NAN != 0 || fy & OVER != 0 || is_zero_mag(&my) {
        return nan();
    }
    if fx & OVER != 0 {
        // The true size of an inexact step is unknown, and with it where the
        // limit falls between its multiples.
        if !outward(mode, fx)
            && (fy & INEXACT != 0 || !limit_stays_out::<N, F>(&my, mode, fx & NEG != 0))
        {
            return nan();
        }
        return overflow(fx | approx_of(fy));
    }
    // The marks of the result: none, unless x or the step is not to be
    // relied on.
    let mut f = fx & NEG | approx_of(fy);
    if fx & APPROX != 0 {
        f |= MARKS;
    }
    let d = div_whole::<N, F>(&mx, &my);
    let (mut twice, carry) = add_mag(&d.r, &d.r);
    let mut half = if carry { 1 } else { cmp_mag(&twice, &my) };
    let mut sticky = d.inexact;
    if truncated(fx) && f & INEXACT == 0 {
        // x stands for its stored digits and a little more. When the
        // remainder is one unit short of twice reaching y, the half-way
        // point lies among the digits that were lost, and a half mode
        // cannot tell which side of it x is on.
        let mut undecided = false;
        if half < 0 && half_mode(mode) {
            inc_mag(&mut twice, N - 1);
            undecided = cmp_mag(&twice, &my) == 0;
        }
        if undecided {
            f |= MARKS;
        } else {
            (half, sticky) = sticky_tail(half);
        }
    }
    let up = round_up(mode, half, sticky, d.odd, fx & NEG != 0);
    let mut z = sub_mag(&mx, &d.r);
    if up {
        let (sum, carry) = add_mag(&z, &my);
        if carry {
            return overflow(f);
        }
        z = sum;
    }
    finish(z, f)
}

/// Whether the limit of the range, one unit in the last place above the
/// largest value, is still at or beyond itself once rounded to a multiple of
/// `y` under `mode`. Rounding is monotonic, so this decides whether a
/// rounded overflow is certainly still out of range.
fn limit_stays_out<const N: usize, const F: usize>(
    y: &[u64; N],
    mode: RoundMode,
    neg: bool,
) -> bool {
    let d = div_whole::<N, F>(&[R - 1; N], y);
    // The remainder of the limit is one unit more than that of the largest
    // value, and the limit is a multiple exactly when that reaches y.
    let mut r = d.r;
    inc_mag(&mut r, N - 1);
    if cmp_mag(&r, y) == 0 {
        return true;
    }
    // Otherwise it stays out only by rounding up to the next multiple.
    let (twice, carry) = add_mag(&r, &r);
    let half = if carry { 1 } else { cmp_mag(&twice, y) };
    round_up(mode, half, true, d.odd, neg)
}

/// `-x`. The negation of zero is zero.
#[inline]
pub(crate) fn neg<const N: usize>(x: &[u64; N]) -> [u64; N] {
    let f = flags(x);
    if f & NAN != 0 || (f & INEXACT == 0 && is_zero_mag(&mag(x))) {
        return *x;
    }
    let mut z = *x;
    z[0] ^= NEG_BIT;
    z
}

/// The magnitude of `x`, with its other flags.
#[inline]
pub(crate) fn abs<const N: usize>(x: &[u64; N]) -> [u64; N] {
    let mut z = *x;
    z[0] &= !NEG_BIT;
    z
}

/// `x` without its inexact marks. NaN and an overflow are returned as they
/// are.
#[inline]
pub(crate) fn as_exact<const N: usize>(x: &[u64; N]) -> [u64; N] {
    let f = flags(x);
    if f & (NAN | OVER) != 0 {
        return *x;
    }
    finish(mag(x), f & NEG) // an exact zero has no sign
}

/// Orders `x` and `y`: -1, 0 or +1.
///
/// The order is total, so that values can be sorted: NaN sorts before every
/// other value and equal to itself, a negative overflow below every finite
/// value and a positive overflow above. Finite values compare by their
/// stored value; the inexact marks take no part.
#[inline]
pub(crate) fn cmp<const N: usize>(x: &[u64; N], y: &[u64; N]) -> i32 {
    if plain(x) && plain(y) {
        return cmp_mag(x, y);
    }
    cmp_flagged(x, y)
}

fn cmp_flagged<const N: usize>(x: &[u64; N], y: &[u64; N]) -> i32 {
    let (fx, fy) = (flags(x), flags(y));
    if (fx | fy) & NAN != 0 {
        return if fx & fy & NAN != 0 {
            0
        } else if fx & NAN != 0 {
            -1
        } else {
            1
        };
    }
    let (mx, my) = (mag(x), mag(y));
    if (fx | fy) & OVER == 0 {
        // Finite values. With the same sign flag the magnitudes decide. With
        // different sign flags the negative one is smaller, unless both are
        // zero.
        return if (fx | fy) & NEG == 0 {
            cmp_mag(&mx, &my)
        } else if fx & fy & NEG != 0 {
            cmp_mag(&my, &mx)
        } else if is_zero_mag(&mx) && is_zero_mag(&my) {
            0
        } else if fx & NEG != 0 {
            -1
        } else {
            1
        };
    }
    // At least one overflow, which is never zero, so the sign flags decide
    // and equal signs leave only the overflow flags to compare.
    if (fx ^ fy) & NEG != 0 {
        return if fx & NEG != 0 { -1 } else { 1 };
    }
    let c = if fx & fy & OVER != 0 {
        0
    } else if fx & OVER != 0 {
        1
    } else {
        -1
    };
    if fx & NEG != 0 { -c } else { c }
}

/// -1, 0 or +1 for the stored value of `x`. An inexact zero has sign 0 like
/// any other zero, and so has NaN.
#[inline]
pub(crate) fn signum<const N: usize>(x: &[u64; N]) -> i32 {
    let f = flags(x);
    if f & NAN != 0 || is_zero_mag(&mag(x)) {
        0
    } else if f & NEG != 0 {
        -1
    } else {
        1
    }
}

/// The smaller of `x` and `y`, or the larger if `larger` is set. Which is
/// the smaller is decided on the digits, and is certain only if both stand
/// for known values. Against a value that claims nothing the answer is the
/// one the digits give, and claims nothing either.
pub(crate) fn min_max<const N: usize>(x: &[u64; N], y: &[u64; N], larger: bool) -> [u64; N] {
    let (fx, fy) = (flags(x), flags(y));
    if (fx | fy) & NAN != 0 {
        return nan();
    }
    let (mut pick, mut other) = (x, fy);
    let c = cmp_marked(y, x);
    if c != 0 && (c > 0) == larger {
        (pick, other) = (y, fx);
    }
    if !indefinite(other) {
        return *pick;
    }
    if flags(pick) & OVER != 0 {
        with_flags(*pick, INEXACT)
    } else {
        with_flags(*pick, MARKS)
    }
}

/// `cmp` with ties between values that differ only in the inexact mark
/// broken, so that the smaller and the larger of two values do not depend on
/// their order. A truncated value has lost digits on the side away from
/// zero, so it counts as further from zero than the exact value with the
/// same digits, and an approximate one is placed with it.
fn cmp_marked<const N: usize>(x: &[u64; N], y: &[u64; N]) -> i32 {
    let c = cmp(x, y);
    if c != 0 {
        return c;
    }
    mark_rank(flags(x)) - mark_rank(flags(y))
}

fn mark_rank(f: u32) -> i32 {
    if f & NAN != 0 || f & INEXACT == 0 {
        0
    } else if f & NEG != 0 {
        -1
    } else {
        1
    }
}

/// Where the digits of a magnitude lie: the power of ten of its leading
/// digit, so 2 for 123.4 and -2 for 0.05, and the number of decimal places
/// it uses, 1 and 2 for those two. `None` for zero, which has no leading
/// digit.
pub(crate) fn digit_span<const N: usize, const F: usize>(x: &[u64; N]) -> Option<(i64, i64)> {
    let whole = N - F;
    let first = x.iter().position(|w| *w != 0)?;
    let top =
        (whole as i64 - 1 - first as i64) * WORD_DIGITS as i64 - 1 + dec_digits(x[first]) as i64;
    let mut last = N - 1;
    while x[last] == 0 {
        last -= 1;
    }
    let mut scale = 0;
    if last >= whole {
        scale = ((last - whole + 1) * WORD_DIGITS) as i64;
        let mut v = x[last];
        while v.is_multiple_of(10) {
            v /= 10;
            scale -= 1;
        }
    }
    Some((top, scale))
}

/// Whether `x` is a finite, exact value with no fraction.
#[inline]
pub(crate) fn is_integer<const N: usize, const F: usize>(x: &[u64; N]) -> bool {
    flags(x) & (NAN | OVER | INEXACT) == 0 && whole_mag::<N, F>(x)
}

/// The value with the given sign and whole part, whose digits are words of
/// eighteen, most significant first. A whole part that does not fit gives an
/// overflow, as does `fits` being false.
pub(crate) fn from_whole<const N: usize, const F: usize>(
    neg: bool,
    digits: &[u64],
    fits: bool,
) -> [u64; N] {
    let f = if neg { NEG } else { 0 };
    let whole = N - F;
    let mut z = [0u64; N];
    for (i, &d) in digits.iter().rev().enumerate() {
        if d >= R || !fits {
            return overflow(f);
        }
        if i < whole {
            z[whole - 1 - i] = d;
        } else if d != 0 {
            return overflow(f);
        }
    }
    finish(z, f)
}

/// `v` as a value of the type, or an overflow if it does not fit.
#[inline]
pub(crate) fn from_i64<const N: usize, const F: usize>(v: i64) -> [u64; N] {
    let u = v.unsigned_abs();
    from_whole::<N, F>(v < 0, &[u / R, u % R], true)
}

/// A 128-bit magnitude as words of eighteen digits.
#[inline]
pub(crate) fn split_u128(m: u128) -> [u64; 3] {
    let r = R as u128;
    [(m / r / r) as u64, (m / r % r) as u64, (m % r) as u64]
}

/// The sign of `x` and the last four words of its whole part, or `None` for
/// NaN and an overflow. The fraction is dropped.
pub(crate) fn whole<const N: usize, const F: usize>(x: &[u64; N]) -> Option<(bool, [u64; 4])> {
    let f = flags(x);
    if f & (NAN | OVER) != 0 {
        return None;
    }
    let m = mag(x);
    let w = N - F;
    let mut d = [0u64; 4];
    d[4 - w..].copy_from_slice(&m[..w]);
    Some((f & NEG != 0, d))
}

/// The whole part of the magnitude of `x` and whether it fits.
fn whole_u64<const N: usize, const F: usize>(m: &[u64; N]) -> (u64, bool) {
    let mut v = 0u64;
    for &w in &m[..N - F] {
        let Some(next) = v.checked_mul(R).and_then(|t| t.checked_add(w)) else {
            return (u64::MAX, false);
        };
        v = next;
    }
    (v, true)
}

/// The whole part of `x` cut toward zero, and whether that is a faithful
/// conversion. When it is not the result is the nearest `i64`, or zero for
/// NaN.
pub(crate) fn to_i64<const N: usize, const F: usize>(x: &[u64; N]) -> (i64, bool) {
    let f = flags(x);
    if f & NAN != 0 {
        return (0, false);
    }
    let (u, fits) = whole_u64::<N, F>(&mag(x));
    let fits = fits && f & OVER == 0;
    if f & NEG != 0 {
        if !fits || u > 1 << 63 {
            return (i64::MIN, false);
        }
        return ((u as i64).wrapping_neg(), true);
    }
    if !fits || u > i64::MAX as u64 {
        return (i64::MAX, false);
    }
    (u as i64, true)
}

/// `x` in another shape: `N2` words of which `F2` are the fraction.
///
/// NaN stays NaN. An overflow stays one unless the new type has more whole
/// digits, when it is NaN: beyond the narrow range is not known to be beyond
/// the wide one. A whole part that does not fit is an overflow. Decimal
/// places that do not fit are cut off, and the result is inexact if any was
/// not zero. A truncated value given more decimal places is approximate
/// there: what it lost is less than a unit in its own last place, which is
/// many units in the new one.
pub(crate) fn convert<const N1: usize, const F1: usize, const N2: usize, const F2: usize>(
    x: &[u64; N1],
) -> [u64; N2] {
    let mut f = flags(x);
    let shift = (N2 - F2) as isize - (N1 - F1) as isize;
    if f & NAN != 0 || (f & OVER != 0 && shift > 0) {
        return nan();
    }
    if f & OVER != 0 {
        return overflow(f);
    }
    if F2 > F1 && truncated(f) {
        f |= APPROX;
    }
    let m = mag(x);
    let mut z = [0u64; N2];
    for (i, &v) in m.iter().enumerate() {
        let k = i as isize + shift;
        if k < 0 {
            if v != 0 {
                return overflow(f);
            }
        } else if k as usize >= N2 {
            if v != 0 {
                f |= INEXACT;
            }
        } else {
            z[k as usize] = v;
        }
    }
    finish(z, f)
}

/// Writes the binary form of `x`: its limbs, numbers below 10^9, as
/// big-endian 32-bit words, with flag `i` in the top bit of limb `i`. `out`
/// must be `8 * N` bytes.
pub(crate) fn to_be_bytes<const N: usize>(x: &[u64; N], out: &mut [u8]) {
    let f = flags(x);
    let m = mag(x);
    for i in 0..N {
        let mut hi = (m[i] / limbs::RADIX) as u32;
        let mut lo = (m[i] % limbs::RADIX) as u32;
        if 2 * i <= 4 {
            hi |= (f >> (2 * i) & 1) << 31;
        }
        if 2 * i < 4 {
            lo |= (f >> (2 * i + 1) & 1) << 31;
        }
        out[8 * i..8 * i + 4].copy_from_slice(&hi.to_be_bytes());
        out[8 * i + 4..8 * i + 8].copy_from_slice(&lo.to_be_bytes());
    }
}

/// Reads the binary form, rejecting anything that is not a value: a wrong
/// length, a limb out of range, or a flag bit where no flag lives. The
/// special values are restored to their one form, so that well-formed input
/// cannot make a second spelling of NaN, an overflow or zero.
pub(crate) fn from_be_bytes<const N: usize>(data: &[u8]) -> Result<[u64; N], crate::Error> {
    if data.len() != 8 * N {
        return Err(crate::Error::InvalidBinary);
    }
    let mut f = 0u32;
    let mut l = [0u32; limbs::MAX_LIMBS];
    for i in 0..2 * N {
        let v = u32::from_be_bytes([
            data[4 * i],
            data[4 * i + 1],
            data[4 * i + 2],
            data[4 * i + 3],
        ]);
        let digits = v & 0x7fff_ffff;
        if digits as u64 >= limbs::RADIX || (i > 4 && v >> 31 != 0) {
            return Err(crate::Error::InvalidBinary);
        }
        if i <= 4 {
            f |= (v >> 31) << i;
        }
        l[i] = digits;
    }
    canonical(from_limbs(&l), f)
}

/// The value with the magnitude `m` and the flags `f` as read from outside,
/// in the one form it has.
pub(crate) fn canonical<const N: usize>(m: [u64; N], f: u32) -> Result<[u64; N], crate::Error> {
    if f & (NAN | MARKS) == APPROX {
        return Err(crate::Error::InvalidBinary); // approximate without inexact
    }
    Ok(if f & NAN != 0 {
        nan()
    } else if f & OVER != 0 {
        overflow(f)
    } else {
        finish(m, f)
    })
}

/// Feeds what `cmp` compares to a hasher, so that values that compare equal
/// hash alike.
pub(crate) fn hash<const N: usize, H: core::hash::Hasher>(x: &[u64; N], state: &mut H) {
    let f = flags(x);
    if f & NAN != 0 {
        state.write_u8(0);
    } else if f & OVER != 0 {
        state.write_u8(1 + (f & NEG) as u8);
    } else {
        let m = mag(x);
        state.write_u8(if f & NEG != 0 && !is_zero_mag(&m) {
            4
        } else {
            3
        });
        for w in m {
            state.write_u64(w);
        }
    }
}

#[cfg(test)]
mod reciprocal_tests {
    use super::*;

    /// The reciprocal by its definition, with the machine's own division.
    fn by_division(d: u64) -> u64 {
        (u128::MAX / d as u128 - (1 << 64)) as u64
    }

    #[test]
    fn the_reciprocal_is_the_one_division_gives() {
        let top = 1u64 << 63;
        // The ends of the range and of each run of the top nine bits, with
        // low bits of every kind.
        for d9 in 256u64..512 {
            for low in [
                0,
                1,
                2,
                (1 << 24) - 1,
                1 << 24,
                (1 << 55) - 2,
                (1 << 55) - 1,
            ] {
                let d = d9 << 55 | low;
                assert_eq!(reciprocal_word(d), by_division(d), "{d:#x}");
            }
        }
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        for _ in 0..400_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let d = x | top;
            assert_eq!(reciprocal_word(d), by_division(d), "{d:#x}");
            // And a division by it is exact.
            let (hi, lo) = (x.rotate_left(17) % d, x.rotate_left(31));
            let n = (hi as u128) << 64 | lo as u128;
            let want = ((n / d as u128) as u64, (n % d as u128) as u64);
            assert_eq!(
                Reciprocal::of_normal(d).div_normal(hi, lo),
                want,
                "{hi:#x}:{lo:#x} / {d:#x}"
            );
        }
    }

    /// Three words by two, one bit of the quotient at a time.
    fn by_bits(rem: u128, next: u64, d: u128) -> (u64, u128) {
        let (mut r, mut q) = (rem, 0u64);
        for i in (0..64).rev() {
            let out = r >> 127 != 0;
            r = r << 1 | (next >> i & 1) as u128;
            q <<= 1;
            if out || r >= d {
                r = r.wrapping_sub(d);
                q |= 1;
            }
        }
        (q, r)
    }

    const EDGES: [u64; 10] = [
        0,
        1,
        2,
        u64::MAX,
        u64::MAX - 1,
        1 << 63,
        (1 << 63) - 1,
        (1 << 63) + 1,
        1 << 32,
        u32::MAX as u64,
    ];

    #[test]
    fn three_words_by_two() {
        let top = 1u64 << 63;
        let mut x = 0x2545_f491_4f6c_dd1du64;
        let mut next_random = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut word = |i: u64| {
            if i & 3 == 0 {
                next_random()
            } else {
                EDGES[(i / 4 % EDGES.len() as u64) as usize]
            }
        };
        for i in 0..400_000u64 {
            let pick = i.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 20;
            let d1 = word(pick) | top;
            let d0 = word(pick >> 6);
            let d = (d1 as u128) << 64 | d0 as u128;
            // The reciprocal is what dividing 2^192 − 1 gives, less 2^64.
            let v = reciprocal_pair(d1, d0);
            let (want, _) = by_bits(u128::MAX - d, u64::MAX, d);
            assert_eq!(v, want, "reciprocal of {d:#x}");

            let rem = match pick >> 12 & 7 {
                0 => d - 1,
                1 => d - (1 << 64),
                2 => d.wrapping_sub(1 << 64) + 1,
                3 => 0,
                4 => (d1 as u128 - 1) << 64 | u64::MAX as u128,
                _ => ((word(pick >> 16) as u128) << 64 | word(pick >> 22) as u128) % d,
            };
            let rem = if rem < d { rem } else { d - 1 };
            let next = word(pick >> 28);
            assert_eq!(
                div_3_by_2(rem, next, d, v),
                by_bits(rem, next, d),
                "{rem:#x}:{next:#x} / {d:#x}"
            );
        }
    }
}
