//! Long division and the wide arithmetic behind powers, on limbs.
//!
//! A limb is a number below 10^9, half a word, and a magnitude here is a
//! slice of them, most significant first, with no flag bits. These are the
//! routines whose intermediate results need more room than the operands
//! have, or whose steps are easier a limb at a time: every intermediate then
//! fits 64 bits. They follow the Go module's limb routines step for step, so
//! that the two give the same digits in every case.

/// The value of one limb position.
pub(crate) const RADIX: u64 = 1_000_000_000;

/// The value of two limbs taken together: one word.
const RADIX2: u128 = (RADIX * RADIX) as u128;

/// The most limbs any type has.
pub(crate) const MAX_LIMBS: usize = 16;

/// The indexes of the first and last non-zero limbs of `x`, or `None` for
/// zero.
fn limb_range(x: &[u32]) -> Option<(usize, usize)> {
    let hi = x.iter().rposition(|d| *d != 0)?;
    let lo = x.iter().position(|d| *d != 0)?;
    Some((lo, hi))
}

/// Compares two magnitudes of the same length.
pub(crate) fn cmp_mag(x: &[u32], y: &[u32]) -> core::cmp::Ordering {
    x.cmp(y)
}

/// Adds one unit at limb `at` and reports whether the carry ran off the top.
pub(crate) fn inc_mag(z: &mut [u32], at: usize) -> bool {
    for i in (0..=at).rev() {
        if z[i] as u64 != RADIX - 1 {
            z[i] += 1;
            return false;
        }
        z[i] = 0;
    }
    true
}

/// The most limbs a wide value has: nine whole limbs and 36 of fraction,
/// which is 324 decimal places.
pub(crate) const WIDE_MAX: usize = 9 + WIDE_MAX_FRAC;

/// The most fraction limbs the wide format is ever given.
pub(crate) const WIDE_MAX_FRAC: usize = 36;

const WIDE_DOUBLE: usize = WIDE_MAX.div_ceil(2);

/// Packs the limbs of `x` into words, least significant first, and returns
/// the range of non-zero words, or `None` for zero.
fn load_double(d: &mut [u64; WIDE_DOUBLE], x: &[u32]) -> Option<(usize, usize)> {
    let mut k = 0;
    let mut i = x.len();
    while i >= 2 {
        d[k] = x[i - 2] as u64 * RADIX + x[i - 1] as u64;
        i -= 2;
        k += 1;
    }
    if i == 1 {
        d[k] = x[0] as u64;
        k += 1;
    }
    let hi = d[..k].iter().rposition(|w| *w != 0)?;
    let lo = d[..k].iter().position(|w| *w != 0)?;
    Some((lo, hi))
}

/// Sets `z = x * y` in a wide format with `frac` fraction limbs, an even
/// number, cut short to that format. It reports whether the product was too
/// large for `z` and whether non-zero digits were dropped below its last
/// limb.
///
/// The operands are multiplied as words of eighteen digits. A column of the
/// product is at most 23 products below 10^36, which fits 128 bits.
pub(crate) fn mul_wide(z: &mut [u32], x: &[u32], y: &[u32], frac: usize) -> (bool, bool) {
    debug_assert!(frac.is_multiple_of(2));
    z.fill(0);
    let mut xd = [0u64; WIDE_DOUBLE];
    let mut yd = [0u64; WIDE_DOUBLE];
    let (Some((xl, xh)), Some((yl, yh))) = (load_double(&mut xd, x), load_double(&mut yd, y))
    else {
        return (false, false);
    };
    let w = z.len();
    let drop = frac / 2; // words below the last limb of z
    let top = xh + yh;
    let (mut over, mut inexact) = (false, false);
    let mut carry = 0u128;
    let mut k = xl + yl;
    while k <= top || carry != 0 {
        let mut acc = carry;
        if k <= top {
            for i in xl.max(k.saturating_sub(yh))..=xh.min(k - yl) {
                acc += xd[i] as u128 * yd[k - i] as u128;
            }
        }
        carry = acc / RADIX2;
        let r = (acc % RADIX2) as u64;
        k += 1;
        if r == 0 {
            continue;
        }
        let col = k - 1;
        if col < drop {
            inexact = true;
            continue;
        }
        // The word belongs in limbs j-1 and j of z, if z reaches that far.
        let back = 2 * (col - drop);
        let (rh, rl) = ((r / RADIX) as u32, (r % RADIX) as u32);
        if back + 1 < w {
            z[w - 2 - back] = rh;
            z[w - 1 - back] = rl;
        } else if back + 1 == w {
            z[0] = rl;
            over = over || rh != 0;
        } else {
            over = true;
        }
    }
    (over, inexact)
}

/// Sets `q = floor(u / v)` for integers and reports whether the division
/// left a remainder. `q` must be as long as `u`, and `v` must not be zero.
///
/// It is the same Algorithm D as `div_mag`, without the scaling and the
/// remainder that fixed-point division needs.
pub(crate) fn div_wide(q: &mut [u32], u: &[u32], v: &[u32]) -> bool {
    q.fill(0);
    let (vl, _) = limb_range(v).expect("a divisor that is not zero");
    let Some((ul, _)) = limb_range(u) else {
        return false;
    };
    let m = v.len() - vl; // divisor limbs, leading zeros removed
    let a = u.len() - ul; // dividend limbs, leading zeros removed
    if a < m {
        return true; // 0 < u < v
    }
    if m == 1 {
        let d = v[vl] as u64;
        let mut carry = 0u64;
        for i in ul..u.len() {
            let cur = carry * RADIX + u[i] as u64;
            let qv = cur / d;
            carry = cur - qv * d;
            q[i] = qv as u32;
        }
        return carry != 0;
    }

    // Normalised copies: vn[0] is at least half the radix, and un[0] is
    // headroom.
    let mut vn = [0u32; WIDE_MAX];
    let mut un = [0u32; WIDE_MAX + 1];
    let norm = RADIX / (v[vl] as u64 + 1);
    let mut carry = 0u64;
    for i in (0..m).rev() {
        let p = v[vl + i] as u64 * norm + carry;
        carry = p / RADIX;
        vn[i] = (p - carry * RADIX) as u32;
    }
    carry = 0;
    for i in (1..=a).rev() {
        let p = u[ul + i - 1] as u64 * norm + carry;
        carry = p / RADIX;
        un[i] = (p - carry * RADIX) as u32;
    }
    un[0] = carry as u32;

    let (v0, v1) = (vn[0] as u64, vn[1] as u64);
    let qn = a - m + 1;
    let base = q.len() - qn; // q index of the first quotient digit
    for j in 0..qn {
        let num = un[j] as u64 * RADIX + un[j + 1] as u64;
        if num < v0 {
            continue;
        }
        let mut qhat = num / v0;
        let mut rhat = num - qhat * v0;
        while qhat >= RADIX || qhat * v1 > rhat * RADIX + un[j + 2] as u64 {
            qhat -= 1;
            rhat += v0;
            if rhat >= RADIX {
                break;
            }
        }
        let mut mc = 0u64;
        let mut borrow = 0i64;
        for i in (0..m).rev() {
            let p = qhat * vn[i] as u64 + mc;
            mc = p / RADIX;
            let mut d = un[j + 1 + i] as i64 - (p - mc * RADIX) as i64 - borrow;
            borrow = 0;
            if d < 0 {
                d += RADIX as i64;
                borrow = 1;
            }
            un[j + 1 + i] = d as u32;
        }
        if (un[j] as i64) - (mc as i64) - borrow < 0 {
            qhat -= 1;
            let mut c = 0u32;
            for i in (0..m).rev() {
                let mut s = un[j + 1 + i] + vn[i] + c;
                c = 0;
                if s as u64 >= RADIX {
                    s -= RADIX as u32;
                    c = 1;
                }
                un[j + 1 + i] = s;
            }
        }
        un[j] = 0;
        q[base + j] = qhat as u32;
    }
    // The remainder, still scaled by norm, is what is left of un.
    un[qn..=a].iter().any(|d| *d != 0)
}
