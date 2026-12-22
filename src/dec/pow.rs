//! Integer powers.

use super::limbs::{
    self, MAX_LIMBS, WIDE_MAX, WIDE_MAX_FRAC, cmp_mag, div_wide, inc_mag, mul_wide,
};
use super::{
    APPROX, INEXACT, MARKS, NAN, NEG, OVER, approx_of, div_mag, finish, flags, from_limbs,
    indefinite, is_zero_mag, mag, mul, mul_mag, nan, overflow, to_limbs, truncated, unit,
    with_flags, zero,
};
use core::cmp::Ordering;

/// The outcome of one attempt at a power.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    /// Not finished: carry on with the next step.
    Next,
    /// The working precision could not decide.
    Unsure,
    /// The result is exact.
    Exact,
    /// The result is the true power cut short.
    Inexact,
    /// The result is out of range.
    Over,
}

/// `x` raised to the integer power `exp`.
///
/// The result is the true power cut short at the last decimal place, exactly
/// as a single multiplication is: it is not the result of repeated
/// multiplications that each cut short, whose errors would add up. A
/// negative exponent gives the reciprocal of the positive power, again cut
/// short once.
///
/// The power is computed by binary exponentiation in a wider format, keeping
/// a lower and an upper bound on the true value. While every product is
/// exact the two coincide. Once a product has to be cut short the bounds
/// separate, and if both then cut to the same result, that is the answer. If
/// they straddle a value the type holds the precision was not enough, and
/// the computation is repeated with more, up to 324 decimal places. Should
/// even that not decide, the result is NaN and not a guess.
pub(crate) fn pow<const N: usize, const F: usize>(x: &[u64; N], exp: i64) -> [u64; N] {
    let fx = flags(x);
    let mx = mag(x);
    if exp == 2 && (!truncated(fx) || !is_zero_mag(&mx)) {
        // A square is one multiplication, which already cuts short once and
        // treats every special value as a power must. All but one: it does
        // not know its operands are the same value, which for a zero cut
        // short settles the sign of the square.
        return mul::<N, F>(x, x);
    }
    if fx & NAN != 0 {
        return nan();
    }
    // A power of a value that is not exact is approximate. The first power
    // is the value itself and keeps its marks.
    let mut f = if exp == 1 { fx & MARKS } else { approx_of(fx) };
    if exp & 1 != 0 {
        f |= fx & NEG;
    }
    if exp == 0 {
        // Any number to the power zero is one. A value that claims nothing
        // may stand for no number at all, and then nor does its power.
        let one = unit::<N, F>();
        return if indefinite(fx) {
            with_flags(one, MARKS)
        } else {
            one
        };
    }
    if fx & OVER != 0 || is_zero_mag(&mx) {
        return if exp < 0 {
            nan()
        } else if fx & OVER != 0 {
            overflow(f)
        } else if truncated(fx) {
            // Less than a unit, to a positive power, is less than a unit
            // still, and not nothing: a zero cut short, as the base was.
            zero(f & !APPROX)
        } else {
            zero(f)
        };
    }

    let e = exp.unsigned_abs();
    let recip = exp < 0;
    match native::<N, F>(&mx, e, recip) {
        (Status::Exact, z) => return finish(z, f),
        (Status::Inexact, z) => return finish(z, f | INEXACT),
        (Status::Over, _) => return overflow(f),
        _ => {} // not settled at the type's own precision: work wider
    }
    let n = 2 * N;
    let fl = 2 * F;
    let xl = to_limbs(&mx);
    for frac in [fl + 4, fl + 8, fl + 16, WIDE_MAX_FRAC] {
        let mut z = [0u32; MAX_LIMBS];
        match wide(&mut z[..n], &xl[..n], e, recip, frac, fl) {
            Status::Exact => return finish(from_limbs(&z), f),
            Status::Inexact => return finish(from_limbs(&z), f | INEXACT),
            Status::Over => return overflow(f),
            _ => {} // not settled at this precision: try the next
        }
    }
    nan()
}

/// The fast path for the powers met most often: those whose every
/// intermediate product is exact at the type's own precision. It gives up
/// the moment a product is not exact, unless that product is the last one,
/// when its truncation is the answer.
fn native<const N: usize, const F: usize>(x: &[u64; N], e: u64, recip: bool) -> (Status, [u64; N]) {
    let base = *x;
    let mut r = base;
    let mut bit = 62 - e.leading_zeros() as i32;
    while bit >= 0 {
        for pass in 0..2 {
            let by = if pass == 1 {
                if e >> bit & 1 == 0 {
                    break;
                }
                base
            } else {
                r
            };
            let (t, over, inexact) = mul_mag::<N, F>(&r, &by);
            if over {
                // Both factors were exact and their product is already
                // beyond the range, so the power is too. Its reciprocal may
                // still be within it.
                return (if recip { Status::Unsure } else { Status::Over }, t);
            }
            if inexact {
                if !recip && bit == 0 && (pass == 1 || e & 1 == 0) {
                    // The last multiplication of all, of two exact factors.
                    return (Status::Inexact, t);
                }
                return (Status::Unsure, t);
            }
            r = t;
        }
        bit -= 1;
    }
    if !recip {
        return (Status::Exact, r);
    }
    // 1 / r with r exact: one ordinary division.
    let (z, over, inexact) = div_mag::<N, F>(&unit::<N, F>(), &r);
    let status = if over {
        Status::Over
    } else if inexact {
        Status::Inexact
    } else {
        Status::Exact
    };
    (status, z)
}

/// The working values of one attempt at a power in the wide format.
struct Wide {
    base: [u32; WIDE_MAX],
    lo: [u32; WIDE_MAX],
    hi: [u32; WIDE_MAX],
    t1: [u32; WIDE_MAX],
    t2: [u32; WIDE_MAX],
    /// Every product so far was exact: `lo` is the true value and `hi` is
    /// unused. Otherwise the true value lies strictly between them.
    exact: bool,
    /// Limbs of a wide value.
    w: usize,
    /// Wide index of the type's first limb.
    off: usize,
    frac: usize,
    recip: bool,
}

impl Wide {
    /// What is settled once the lower bound has grown past what the result
    /// can use: the power only grows from here.
    fn done(&self, z: &mut [u32]) -> Status {
        if self.recip {
            z.fill(0);
            return Status::Inexact; // 0 < result < one unit in the last place
        }
        Status::Over
    }

    /// Multiplies the running value by itself or by the base.
    fn step(&mut self, z: &mut [u32], square: bool) -> Status {
        let (w, frac) = (self.w, self.frac);
        let (over, inexact) = if square {
            mul_wide(&mut self.t1[..w], &self.lo[..w], &self.lo[..w], frac)
        } else {
            mul_wide(&mut self.t1[..w], &self.lo[..w], &self.base[..w], frac)
        };
        if over {
            return self.done(z); // even the lower bound is beyond the format
        }
        if !self.recip && self.t1[..self.off].iter().any(|d| *d != 0) {
            return Status::Over; // a lower bound at or past the top of the type
        }
        let over;
        if self.exact && !inexact {
            self.lo = self.t1;
            return Status::Next;
        } else if self.exact {
            // The first product to lose digits: the bounds part here.
            self.t2 = self.t1;
            over = inc_mag(&mut self.t2[..w], w - 1);
            self.exact = false;
        } else {
            let (o, i) = if square {
                mul_wide(&mut self.t2[..w], &self.hi[..w], &self.hi[..w], frac)
            } else {
                mul_wide(&mut self.t2[..w], &self.hi[..w], &self.base[..w], frac)
            };
            over = o || (i && inc_mag(&mut self.t2[..w], w - 1));
        }
        if over {
            // Only the upper bound has left the wide format. The lower one
            // is then far past the type's range, so the reciprocal is below
            // one unit. Anything else cannot be decided here.
            if self.t1[0] != 0 {
                return self.done(z);
            }
            return Status::Unsure;
        }
        self.lo = self.t1;
        self.hi = self.t2;
        Status::Next
    }
}

/// One attempt at `x^e`, or its reciprocal, with `frac` fraction limbs of
/// working precision, for a type with `fl` fraction limbs. On `Exact` and
/// `Inexact` the magnitude of the result is in `z`.
fn wide(z: &mut [u32], x: &[u32], e: u64, recip: bool, frac: usize, fl: usize) -> Status {
    let n = x.len();
    let wide_whole = fl + 1; // one limb more than the widest type's whole part
    let w = wide_whole + frac;
    let off = wide_whole - (n - fl);
    let mut s = Wide {
        base: [0; WIDE_MAX],
        lo: [0; WIDE_MAX],
        hi: [0; WIDE_MAX],
        t1: [0; WIDE_MAX],
        t2: [0; WIDE_MAX],
        exact: true,
        w,
        off,
        frac,
        recip,
    };
    s.base[off..off + n].copy_from_slice(x);
    s.lo = s.base;

    let mut bit = 62 - e.leading_zeros() as i32;
    while bit >= 0 {
        let st = s.step(z, true);
        if st != Status::Next {
            return st;
        }
        if e >> bit & 1 != 0 {
            let st = s.step(z, false);
            if st != Status::Next {
                return st;
            }
        }
        bit -= 1;
    }

    if recip {
        return reciprocal(z, &mut s);
    }

    // Positive power: the type's limbs are lo[off..off+n]; the rest is
    // dropped.
    if s.lo[..off].iter().any(|d| *d != 0) {
        return Status::Over;
    }
    let dropped = s.lo[off + n..w].iter().any(|d| *d != 0);
    if s.exact {
        z.copy_from_slice(&s.lo[off..off + n]);
        return if dropped {
            Status::Inexact
        } else {
            Status::Exact
        };
    }
    // lo < truth < hi. With a the truncation of lo, the truth truncates to a
    // as long as hi <= a + one unit, since truth > lo >= a.
    s.t1 = s.lo;
    s.t1[off + n..w].fill(0);
    inc_mag(&mut s.t1[..w], off + n - 1);
    if cmp_mag(&s.hi[..w], &s.t1[..w]) == Ordering::Greater {
        return Status::Unsure;
    }
    z.copy_from_slice(&s.lo[off..off + n]);
    Status::Inexact
}

/// Finishes a negative power: given bounds on `p = x^e` it sets `z` to `1/p`
/// cut short to the type's scale.
fn reciprocal(z: &mut [u32], s: &mut Wide) -> Status {
    let n = z.len();
    let w = s.w;
    // 1/p in units of the last decimal place is a one followed by zero
    // limbs, exactly w limbs in all, over p as an integer in the wide format.
    let mut num = [0u32; WIDE_MAX];
    num[0] = 1;
    let num = &num[..w];
    let fits = |q: &[u32]| q[..w - n].iter().all(|d| *d == 0);

    let (q1, q2) = (&mut s.t1, &mut s.t2);
    if s.exact {
        let rem = div_wide(&mut q1[..w], num, &s.lo[..w]);
        if !fits(&q1[..w]) {
            return Status::Over;
        }
        z.copy_from_slice(&q1[w - n..w]);
        return if rem { Status::Inexact } else { Status::Exact };
    }

    // lo < p < hi, so num/hi < 1/p < num/lo.
    div_wide(&mut q1[..w], num, &s.hi[..w]);
    if !fits(&q1[..w]) {
        return Status::Over; // even the lower bound of the result is out of range
    }
    if s.lo[..w].iter().all(|d| *d == 0) {
        return Status::Unsure;
    }
    let rem = div_wide(&mut q2[..w], num, &s.lo[..w]);
    z.copy_from_slice(&q1[w - n..w]);
    // The truth is strictly below num/lo, so it truncates to q1 if num/lo is
    // below q1 + 1, or is exactly q1 + 1.
    if q1[..w] != q2[..w] && (rem || inc_mag(&mut q1[..w], w - 1) || q1[..w] != q2[..w]) {
        return Status::Unsure;
    }
    Status::Inexact
}

const _: () = assert!(limbs::MAX_LIMBS / 2 + 1 + WIDE_MAX_FRAC <= WIDE_MAX);
