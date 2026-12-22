//! Sums and averages of many values.

use super::{
    APPROX, INEXACT, MARKS, MAX_WORDS, NAN, NEG, OVER, R, add, approx_of, finish, flags, mag,
    marked, nan, overflow, zero,
};

/// Words in a running total: two more than the widest type, which is room
/// for 10^36 values.
const ACC: usize = MAX_WORDS + 2;

/// Accumulates values exactly, however many there are and whatever their
/// signs, so that neither a sum nor an average is spoiled by a running total
/// leaving the range. Positive and negative magnitudes are kept apart, each
/// with its last word at the end of its array.
struct WideSum {
    pos: [u64; ACC],
    neg: [u64; ACC],
    /// NaN, inexact and approximate flags seen.
    flags: u32,
    /// Overflows of each sign added.
    over_pos: u64,
    over_neg: u64,
    /// Finite inexact values of each sign added.
    inex_pos: u64,
    inex_neg: u64,
}

impl WideSum {
    const fn new() -> Self {
        WideSum {
            pos: [0; ACC],
            neg: [0; ACC],
            flags: 0,
            over_pos: 0,
            over_neg: 0,
            inex_pos: 0,
            inex_neg: 0,
        }
    }

    /// Includes `x` in the sum.
    fn add<const N: usize>(&mut self, x: &[u64; N]) {
        let f = flags(x);
        self.flags |= f & (NAN | MARKS);
        if f & NAN != 0 {
            return;
        }
        if f & OVER != 0 {
            if f & NEG != 0 {
                self.over_neg += 1;
            } else {
                self.over_pos += 1;
            }
            return;
        }
        let acc = if f & NEG != 0 {
            self.inex_neg += (f & INEXACT != 0) as u64;
            &mut self.neg
        } else {
            self.inex_pos += (f & INEXACT != 0) as u64;
            &mut self.pos
        };
        let m = mag(x);
        let mut carry = 0;
        for i in (0..N).rev() {
            let j = ACC - N + i;
            let mut d = acc[j] + m[i] + carry;
            carry = 0;
            if d >= R {
                d -= R;
                carry = 1;
            }
            acc[j] = d;
        }
        let mut j = ACC - N;
        while carry != 0 && j > 0 {
            j -= 1;
            acc[j] += 1;
            if acc[j] < R {
                break;
            }
            acc[j] = 0;
        }
    }

    /// Deals with a NaN or an overflow among the values, which settle the
    /// result on their own.
    ///
    /// An overflow is some unknown magnitude at or beyond the limit of the
    /// range. A sum that holds k of them, all of one sign, is at least k
    /// limits out before the finite values are counted, and is certainly out
    /// of range if they pull it back by no more than k-1 limits. The mean of
    /// nothing but such overflows is out of range too. Otherwise nothing is
    /// known. An inexact value among those pulling it back pulls a little
    /// further than its digits say, so each counts as one unit more.
    fn special<const N: usize>(&self, count: u64, mean: bool) -> Option<[u64; N]> {
        let mut f = approx_of(self.flags);
        let over = self.over_pos + self.over_neg;
        if self.flags & NAN != 0 || (self.over_pos != 0 && self.over_neg != 0) {
            return Some(nan());
        }
        if over == 0 {
            return None;
        }
        if mean && over != count {
            return Some(nan());
        }
        let (with, against, dropped) = if self.over_neg != 0 {
            f |= NEG;
            (&self.neg, &self.pos, self.inex_pos)
        } else {
            (&self.pos, &self.neg, self.inex_neg)
        };
        // Add the k-1 limits to spare to one side, and to the other a unit
        // for each inexact value. One limit is a 1 in the word above the
        // type's first.
        let mut lift = *with;
        add_count(&mut lift, ACC - N - 1, over - 1);
        let mut pull = *against;
        add_count(&mut pull, ACC - 1, dropped);
        Some(if lift >= pull { overflow(f) } else { nan() })
    }

    /// The total.
    fn sum<const N: usize>(&self) -> [u64; N] {
        self.special(0, false).unwrap_or_else(|| self.finish(1))
    }

    /// The total divided by `count`, cut short toward zero. With no values
    /// there is nothing to average and the result is NaN.
    fn avg<const N: usize>(&self, count: u64) -> [u64; N] {
        if count == 0 {
            return nan();
        }
        self.special(count, true)
            .unwrap_or_else(|| self.finish(count))
    }

    /// Divides the accumulated total by `count`.
    ///
    /// A total of values that were not all exact is approximate, with one
    /// exception. When a single value was truncated and the rest exact, the
    /// true total is the stored one and what that value dropped, which is
    /// less than a unit on its side of zero: so the stored total is the true
    /// one cut short if it is on that side, and one unit more than that if
    /// it is on the other. A unit is taken off in the second case, and the
    /// result is truncated.
    fn finish<const N: usize>(&self, count: u64) -> [u64; N] {
        let mut f = approx_of(self.flags);
        let lean = self.inex_pos + self.inex_neg == 1 && self.flags & APPROX == 0;
        if lean {
            f = INEXACT;
        }
        let mut net;
        match self.pos.cmp(&self.neg) {
            core::cmp::Ordering::Greater => {
                net = sub(&self.pos, &self.neg);
                if lean && self.inex_neg != 0 {
                    dec(&mut net);
                }
            }
            core::cmp::Ordering::Less => {
                net = sub(&self.neg, &self.pos);
                if lean && self.inex_pos != 0 {
                    dec(&mut net);
                }
                f |= NEG;
            }
            core::cmp::Ordering::Equal => {
                // The stored values cancel. What is left is what the inexact
                // values dropped, whose sign is known only if they were all
                // on one side.
                if self.inex_neg != 0 && self.inex_pos == 0 {
                    f |= NEG;
                }
                return zero(f);
            }
        }
        if count > 1 {
            // A slice cannot hold 10^18 values, so the count is one word.
            debug_assert!(count < R);
            let mut rem = 0u64;
            for w in &mut net {
                let cur = rem as u128 * R as u128 + *w as u128;
                let q = cur / count as u128;
                rem = (cur - q * count as u128) as u64;
                *w = q as u64;
            }
            if rem != 0 {
                f |= INEXACT; // of exact values, so truncated; else already marked
            }
        }
        if net[..ACC - N].iter().any(|w| *w != 0) {
            return overflow(f);
        }
        let mut z = [0u64; N];
        z.copy_from_slice(&net[ACC - N..]);
        finish(z, f)
    }
}

/// Adds `v` units of word `at` to `z`, carrying into the words above.
fn add_count(z: &mut [u64; ACC], at: usize, v: u64) {
    let mut carry = v;
    let mut j = at;
    loop {
        let d = z[j] as u128 + carry as u128;
        z[j] = (d % R as u128) as u64;
        carry = (d / R as u128) as u64;
        if carry == 0 || j == 0 {
            return;
        }
        j -= 1;
    }
}

fn sub(x: &[u64; ACC], y: &[u64; ACC]) -> [u64; ACC] {
    let mut z = [0; ACC];
    let mut borrow = 0;
    for i in (0..ACC).rev() {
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

fn dec(z: &mut [u64; ACC]) {
    for w in z.iter_mut().rev() {
        if *w != 0 {
            *w -= 1;
            return;
        }
        *w = R - 1;
    }
}

/// A running sum that takes one value at a time.
///
/// Adding exact values in turn is itself exact, and so already the right
/// answer, until a running total leaves the range or a marked value turns
/// up. From then on the values are accumulated the long way, starting from
/// the total so far, which stands for the exact values it was made of.
pub(crate) struct Summer<const N: usize> {
    total: [u64; N],
    wide: Option<WideSum>,
    count: u64,
}

impl<const N: usize> Summer<N> {
    pub(crate) const fn new() -> Self {
        Summer {
            total: [0; N],
            wide: None,
            count: 0,
        }
    }

    #[inline]
    pub(crate) fn add(&mut self, v: &[u64; N]) {
        self.count += 1;
        if self.wide.is_none() {
            let t = add(&self.total, v, false);
            if marked(&t) == 0 {
                self.total = t;
                return;
            }
        }
        self.add_wide(v);
    }

    #[inline(never)]
    fn add_wide(&mut self, v: &[u64; N]) {
        if let Some(acc) = &mut self.wide {
            acc.add(v);
            return;
        }
        let mut acc = WideSum::new();
        acc.add(&self.total);
        acc.add(v);
        self.wide = Some(acc);
    }

    /// The sum of the values added, or zero if there were none. It does not
    /// depend on their order.
    pub(crate) fn sum(&self) -> [u64; N] {
        match &self.wide {
            Some(acc) => acc.sum(),
            None => self.total,
        }
    }

    /// The mean of the values added, cut short toward zero, or NaN if there
    /// were none.
    pub(crate) fn avg(&self) -> [u64; N] {
        match &self.wide {
            Some(acc) => acc.avg(self.count),
            None => {
                let mut acc = WideSum::new();
                acc.add(&self.total);
                acc.avg(self.count)
            }
        }
    }
}
