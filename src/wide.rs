//! 256 bits of unsigned integer: the storage and the arithmetic under the
//! 256-bit integer types.
//!
//! The value is four 64-bit words, least significant first. Addition,
//! subtraction and comparison take the words two at a time, as the native
//! 128-bit integers. Multiplication works out the products of words that
//! reach the low 256 bits. Division is Knuth's algorithm D on the words,
//! with a reciprocal of the divisor in place of a division at each step.
//! `benches/RESULTS.md` has the measurements behind those choices.

use core::cmp::Ordering;

use crate::Error;
use crate::dec::{Reciprocal, div_3_by_2, reciprocal, reciprocal_pair};

/// The digits read or written at a time, and ten to that power, which is
/// the most a word holds.
const CHUNK_DIGITS: usize = 19;
const CHUNK: u64 = 10_000_000_000_000_000_000;

/// The numbers 0 to 99 as two digits each.
const PAIRS: [[u8; 2]; 100] = {
    let mut t = [[0u8; 2]; 100];
    let mut i = 0;
    while i < 100 {
        t[i] = [b'0' + (i / 10) as u8, b'0' + (i % 10) as u8];
        i += 1;
    }
    t
};

/// The most decimal digits a value has.
pub(crate) const MAX_DIGITS: usize = 78;

/// 256 unsigned bits, least significant word first.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct Wide(pub(crate) [u64; 4]);

impl Wide {
    pub(crate) const ZERO: Wide = Wide([0; 4]);
    pub(crate) const ONE: Wide = Wide([1, 0, 0, 0]);
    pub(crate) const MAX: Wide = Wide([u64::MAX; 4]);
    /// The top bit alone: 2^255.
    pub(crate) const TOP: Wide = Wide([0, 0, 0, 1 << 63]);

    #[inline]
    pub(crate) const fn from_halves(hi: u128, lo: u128) -> Wide {
        Wide([lo as u64, (lo >> 64) as u64, hi as u64, (hi >> 64) as u64])
    }

    #[inline]
    pub(crate) const fn lo(self) -> u128 {
        (self.0[1] as u128) << 64 | self.0[0] as u128
    }

    #[inline]
    pub(crate) const fn hi(self) -> u128 {
        (self.0[3] as u128) << 64 | self.0[2] as u128
    }

    #[inline]
    pub(crate) const fn is_zero(self) -> bool {
        self.0[0] | self.0[1] | self.0[2] | self.0[3] == 0
    }

    #[inline]
    pub(crate) const fn eq(self, rhs: Wide) -> bool {
        self.lo() == rhs.lo() && self.hi() == rhs.hi()
    }

    #[inline]
    pub(crate) fn cmp(self, rhs: Wide) -> Ordering {
        (self.hi(), self.lo()).cmp(&(rhs.hi(), rhs.lo()))
    }

    /// Whether the top bit is set: the sign of a two's complement value.
    #[inline]
    pub(crate) const fn top_bit(self) -> bool {
        self.0[3] >> 63 != 0
    }

    #[inline]
    pub(crate) const fn overflowing_add(self, rhs: Wide) -> (Wide, bool) {
        let (lo, c) = self.lo().overflowing_add(rhs.lo());
        let (hi, c1) = self.hi().overflowing_add(rhs.hi());
        let (hi, c2) = hi.overflowing_add(c as u128);
        (Wide::from_halves(hi, lo), c1 | c2)
    }

    #[inline]
    pub(crate) const fn overflowing_sub(self, rhs: Wide) -> (Wide, bool) {
        let (lo, b) = self.lo().overflowing_sub(rhs.lo());
        let (hi, b1) = self.hi().overflowing_sub(rhs.hi());
        let (hi, b2) = hi.overflowing_sub(b as u128);
        (Wide::from_halves(hi, lo), b1 | b2)
    }

    #[inline]
    pub(crate) const fn wrapping_neg(self) -> Wide {
        Wide::ZERO.overflowing_sub(self).0
    }

    #[inline]
    pub(crate) const fn not(self) -> Wide {
        Wide([!self.0[0], !self.0[1], !self.0[2], !self.0[3]])
    }

    /// The number of words up to the last that is not zero.
    #[inline]
    const fn len(self) -> usize {
        let mut n = 4;
        while n > 0 && self.0[n - 1] == 0 {
            n -= 1;
        }
        n
    }

    /// The low 256 bits of the product, and whether any higher bit was set.
    ///
    /// Only the ten products of words that reach the low 256 bits are
    /// worked out. A row is one word of `self` times as many words of `rhs`
    /// as stay in range, and what a row carries out of the top is beyond
    /// it. The six products left out are wholly beyond it, so they matter
    /// only for being zero or not.
    #[inline]
    pub(crate) const fn overflowing_mul(self, rhs: Wide) -> (Wide, bool) {
        let (a, b) = (&self.0, &rhs.0);
        if a[2] | a[3] | b[2] | b[3] == 0 {
            // Two of 128 bits: four products, and nothing can be beyond.
            let p00 = a[0] as u128 * b[0] as u128;
            if a[1] | b[1] == 0 {
                return (Wide::from_halves(0, p00), false);
            }
            let p01 = a[0] as u128 * b[1] as u128;
            let p10 = a[1] as u128 * b[0] as u128;
            let p11 = a[1] as u128 * b[1] as u128;
            let mid = (p00 >> 64) + (p01 as u64) as u128 + (p10 as u64) as u128;
            let hi = p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64);
            let lo = (mid << 64) | (p00 as u64) as u128;
            return (Wide::from_halves(hi, lo), false);
        }
        let mut out = [0u64; 4];
        let mut beyond = 0u64;
        let mut i = 0;
        while i < 4 {
            let mut carry = 0u64;
            let mut j = 0;
            while i + j < 4 {
                let t = a[i] as u128 * b[j] as u128 + out[i + j] as u128 + carry as u128;
                out[i + j] = t as u64;
                carry = (t >> 64) as u64;
                j += 1;
            }
            beyond |= carry;
            i += 1;
        }
        let over = beyond != 0
            || (a[3] != 0 && b[1] | b[2] | b[3] != 0)
            || (a[2] != 0 && b[2] | b[3] != 0)
            || (a[1] != 0 && b[3] != 0);
        (Wide(out), over)
    }

    /// `self * m + add`, and the word carried out of the top.
    #[inline]
    const fn mul_add_small(self, m: u64, add: u64) -> (Wide, u64) {
        let mut out = [0u64; 4];
        let mut carry = add;
        let mut i = 0;
        while i < 4 {
            let t = self.0[i] as u128 * m as u128 + carry as u128;
            out[i] = t as u64;
            carry = (t >> 64) as u64;
            i += 1;
        }
        (Wide(out), carry)
    }

    /// The quotient and remainder by one word. `k` is the reciprocal of
    /// that word moved up by `shift` bits, which sets its top bit.
    #[inline]
    const fn div_rem_word(self, k: &Reciprocal, shift: u32) -> (Wide, u64) {
        // The dividend is moved up as far once, so that no step has to.
        let u = self.shl_small(shift);
        let mut q = [0u64; 4];
        let mut i = self.len();
        let mut rem = u[i];
        if i > 0 && rem == 0 && u[i - 1] < k.divisor() {
            // The first word is below the divisor, so it is the first
            // remainder and its quotient word is zero.
            i -= 1;
            rem = u[i];
        }
        while i > 0 {
            i -= 1;
            (q[i], rem) = k.div_normal(rem, u[i]);
        }
        (Wide(q), rem >> shift)
    }

    /// Moves the bits up by `n` places, for `n` below 64, and gives the
    /// bits moved out of the top as a fifth word.
    #[inline]
    const fn shl_small(self, n: u32) -> [u64; 5] {
        let w = &self.0;
        if n == 0 {
            return [w[0], w[1], w[2], w[3], 0];
        }
        let back = 64 - n;
        [
            w[0] << n,
            w[1] << n | w[0] >> back,
            w[2] << n | w[1] >> back,
            w[3] << n | w[2] >> back,
            w[3] >> back,
        ]
    }

    /// Moves the bits down by `n` places, for `n` below 64.
    #[inline]
    const fn shr_small(self, n: u32) -> Wide {
        let w = &self.0;
        if n == 0 {
            return self;
        }
        let back = 64 - n;
        Wide([
            w[0] >> n | w[1] << back,
            w[1] >> n | w[2] << back,
            w[2] >> n | w[3] << back,
            w[3] >> n,
        ])
    }

    /// The quotient and remainder. `d` must not be zero.
    pub(crate) const fn div_rem(self, d: Wide) -> (Wide, Wide) {
        if self.hi() == 0 && d.hi() == 0 {
            // Both fit the machine's own widest division.
            let (a, b) = (self.lo(), d.lo());
            if (a | b) >> 64 == 0 {
                let (a, b) = (a as u64, b as u64);
                return (Wide([a / b, 0, 0, 0]), Wide([a % b, 0, 0, 0]));
            }
            let q = a / b;
            return (Wide::from_halves(0, q), Wide::from_halves(0, a - q * b));
        }
        let (m, n) = (self.len(), d.len());
        if m < n {
            return (Wide::ZERO, self);
        }
        if n == 1 {
            let shift = d.0[0].leading_zeros();
            let (q, r) = self.div_rem_word(&Reciprocal::of_normal(d.0[0] << shift), shift);
            return (q, Wide([r, 0, 0, 0]));
        }
        // Knuth's algorithm D. Both are moved up until the divisor's top
        // bit is set, which keeps a quotient word estimated from its first
        // word within two of the true one.
        let shift = d.0[n - 1].leading_zeros();
        let v = d.shl_small(shift);
        let mut u = self.shl_small(shift);
        let (v1, v2) = (v[n - 1], v[n - 2]);
        let mut q = [0u64; 4];
        if n == 2 {
            // Three words by two at a step, which needs no correction
            // against the rest of the divisor.
            let d = (v1 as u128) << 64 | v2 as u128;
            let k = reciprocal_pair(v1, v2);
            let mut rem = (u[m] as u128) << 64 | u[m - 1] as u128;
            let mut j = m - 1;
            while j > 0 {
                j -= 1;
                (q[j], rem) = div_3_by_2(rem, u[j], d, k);
            }
            let rem = rem >> shift;
            return (Wide(q), Wide::from_halves(0, rem));
        }
        let k = Reciprocal::of_normal(v1);
        let mut j = m - n + 1;
        while j > 0 {
            j -= 1;
            let (top, next) = (u[j + n], u[j + n - 1]);
            let (mut qhat, mut rhat, mut settled) = if top >= v1 {
                let (r, carried) = next.overflowing_add(v1);
                (u64::MAX, r, carried)
            } else {
                let (qh, rh) = k.div_normal(top, next);
                (qh, rh, false)
            };
            while !settled
                && qhat as u128 * v2 as u128 > ((rhat as u128) << 64 | u[j + n - 2] as u128)
            {
                qhat -= 1;
                (rhat, settled) = rhat.overflowing_add(v1);
            }
            // Take qhat times the divisor away.
            let (mut carry, mut borrow) = (0u64, false);
            let mut i = 0;
            while i < n {
                let p = qhat as u128 * v[i] as u128 + carry as u128;
                carry = (p >> 64) as u64;
                let (d1, b1) = u[j + i].overflowing_sub(p as u64);
                let (d2, b2) = d1.overflowing_sub(borrow as u64);
                u[j + i] = d2;
                borrow = b1 | b2;
                i += 1;
            }
            let (d1, b1) = u[j + n].overflowing_sub(carry);
            let (d2, b2) = d1.overflowing_sub(borrow as u64);
            u[j + n] = d2;
            if b1 | b2 {
                // One too many: put the divisor back once.
                qhat -= 1;
                let mut c = false;
                let mut i = 0;
                while i < n {
                    let (s1, c1) = u[j + i].overflowing_add(v[i]);
                    let (s2, c2) = s1.overflowing_add(c as u64);
                    u[j + i] = s2;
                    c = c1 | c2;
                    i += 1;
                }
                u[j + n] = u[j + n].wrapping_add(c as u64);
            }
            q[j] = qhat;
        }
        // The remainder is what is left, moved back down.
        let r = Wide([u[0], u[1], u[2], u[3]]).shr_small(shift);
        (Wide(q), r)
    }

    /// Moves the bits up by `n` places. A count of 256 or more gives zero.
    pub(crate) const fn unbounded_shl(self, n: u32) -> Wide {
        if n >= 256 {
            return Wide::ZERO;
        }
        let (words, bits) = ((n / 64) as usize, n % 64);
        let mut out = [0u64; 4];
        let mut i = words;
        while i < 4 {
            let src = i - words;
            out[i] = self.0[src] << bits;
            if bits != 0 && src > 0 {
                out[i] |= self.0[src - 1] >> (64 - bits);
            }
            i += 1;
        }
        Wide(out)
    }

    /// Moves the bits down by `n` places, filling with zeros. A count of
    /// 256 or more gives zero.
    pub(crate) const fn unbounded_shr(self, n: u32) -> Wide {
        if n >= 256 {
            return Wide::ZERO;
        }
        let (words, bits) = ((n / 64) as usize, n % 64);
        let mut out = [0u64; 4];
        let mut i = 0;
        while i + words < 4 {
            let src = i + words;
            out[i] = self.0[src] >> bits;
            if bits != 0 && src < 3 {
                out[i] |= self.0[src + 1] << (64 - bits);
            }
            i += 1;
        }
        Wide(out)
    }

    /// Moves the bits down by `n` places, filling with copies of the top
    /// bit: the shift of a two's complement value.
    pub(crate) const fn signed_shr(self, n: u32) -> Wide {
        if !self.top_bit() {
            return self.unbounded_shr(n);
        }
        if n >= 256 {
            return Wide::MAX;
        }
        // The complement of a negative value moves down as a positive one.
        self.not().unbounded_shr(n).not()
    }

    #[inline]
    pub(crate) const fn leading_zeros(self) -> u32 {
        if self.hi() != 0 {
            self.hi().leading_zeros()
        } else {
            128 + self.lo().leading_zeros()
        }
    }

    #[inline]
    pub(crate) const fn trailing_zeros(self) -> u32 {
        if self.lo() != 0 {
            self.lo().trailing_zeros()
        } else if self.hi() != 0 {
            128 + self.hi().trailing_zeros()
        } else {
            256
        }
    }

    #[inline]
    pub(crate) const fn bit(self, i: u32) -> bool {
        i < 256 && self.0[(i / 64) as usize] >> (i % 64) & 1 != 0
    }

    pub(crate) const fn to_be_bytes(self) -> [u8; 32] {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 4 {
            let w = self.0[3 - i].to_be_bytes();
            let mut j = 0;
            while j < 8 {
                out[8 * i + j] = w[j];
                j += 1;
            }
            i += 1;
        }
        out
    }

    pub(crate) const fn from_be_bytes(bytes: [u8; 32]) -> Wide {
        let mut out = [0u64; 4];
        let mut i = 0;
        while i < 4 {
            let mut w = 0u64;
            let mut j = 0;
            while j < 8 {
                w = w << 8 | bytes[8 * i + j] as u64;
                j += 1;
            }
            out[3 - i] = w;
            i += 1;
        }
        Wide(out)
    }

    /// Reads decimal digits, with no sign.
    pub(crate) const fn parse(digits: &[u8]) -> Result<Wide, Error> {
        if digits.is_empty() {
            return Err(Error::NoDigitsInInput);
        }
        let mut value = Wide::ZERO;
        let mut at = 0;
        while at < digits.len() {
            let mut part: u64 = 0;
            let mut scale: u64 = 1;
            let mut taken = 0;
            while at < digits.len() && taken < CHUNK_DIGITS {
                let d = digits[at].wrapping_sub(b'0');
                if d > 9 {
                    return Err(Error::InvalidCharacter);
                }
                part = part * 10 + d as u64;
                scale *= 10;
                at += 1;
                taken += 1;
            }
            let (scaled, carry) = value.mul_add_small(scale, part);
            if carry != 0 {
                return Err(Error::IntegerOutOfRange);
            }
            value = scaled;
        }
        Ok(value)
    }

    /// Writes the decimal digits at the end of `buf` and returns where they
    /// start.
    pub(crate) fn write_decimal(self, buf: &mut [u8; MAX_DIGITS]) -> usize {
        const BY_CHUNK: Reciprocal = reciprocal(CHUNK);
        const SHIFT: u32 = CHUNK.leading_zeros();
        let mut at = buf.len();
        let mut v = self;
        loop {
            let (q, mut part) = v.div_rem_word(&BY_CHUNK, SHIFT);
            v = q;
            if v.is_zero() {
                // The leading chunk, written without its leading zeros.
                while part >= 100 {
                    at -= 2;
                    buf[at..at + 2].copy_from_slice(&PAIRS[(part % 100) as usize]);
                    part /= 100;
                }
                if part >= 10 {
                    at -= 2;
                    buf[at..at + 2].copy_from_slice(&PAIRS[part as usize]);
                } else {
                    at -= 1;
                    buf[at] = b'0' + part as u8;
                }
                return at;
            }
            // Any other chunk is nineteen digits, zeros and all: nine pairs
            // and one.
            for _ in 0..CHUNK_DIGITS / 2 {
                at -= 2;
                buf[at..at + 2].copy_from_slice(&PAIRS[(part % 100) as usize]);
                part /= 100;
            }
            at -= 1;
            buf[at] = b'0' + part as u8;
        }
    }

    /// The nearest float, a tie going to the even one.
    pub(crate) fn to_f64(self) -> f64 {
        let bits = 256 - self.leading_zeros();
        if bits <= 64 {
            return self.0[0] as f64;
        }
        // The top 64 bits, with one more set if anything below them is. A
        // float keeps 53, so that bit is below where the rounding looks and
        // only breaks a tie.
        let drop = bits - 64;
        let top = self.unbounded_shr(drop).0[0];
        let sticky = !self.unbounded_shl(256 - drop).is_zero();
        let m = (top | sticky as u64) as f64;
        // Times 2^drop, which is exact.
        m * f64::from_bits((1023 + drop as u64) << 52)
    }

    /// The whole part of a float that is at least zero and below 2^256.
    pub(crate) fn from_f64(f: f64) -> Wide {
        let bits = f.to_bits();
        let exp = (bits >> 52 & 0x7ff) as i32 - 1075;
        let m = bits & ((1 << 52) - 1) | 1 << 52;
        if exp <= -64 || bits >> 52 & 0x7ff == 0 {
            // Below one, or a subnormal.
            return Wide::ZERO;
        }
        let m = Wide([m, 0, 0, 0]);
        if exp < 0 {
            m.unbounded_shr(exp.unsigned_abs())
        } else {
            m.unbounded_shl(exp as u32)
        }
    }

    /// The value as words of eighteen decimal digits, most significant
    /// first, for the decimal types.
    pub(crate) fn decimal_words(self) -> [u64; 5] {
        const BY_WORD: Reciprocal = reciprocal(crate::dec::R);
        const SHIFT: u32 = crate::dec::R.leading_zeros();
        let mut out = [0u64; 5];
        let mut v = self;
        for w in out.iter_mut().rev() {
            (v, *w) = v.div_rem_word(&BY_WORD, SHIFT);
        }
        out
    }

    /// The value of words of eighteen decimal digits, most significant
    /// first, or `None` if it does not fit.
    pub(crate) fn from_decimal_words(words: &[u64]) -> Option<Wide> {
        let mut v = Wide::ZERO;
        for &w in words {
            let (next, carry) = v.mul_add_small(crate::dec::R, w);
            if carry != 0 {
                return None;
            }
            v = next;
        }
        Some(v)
    }
}

impl core::ops::BitAnd for Wide {
    type Output = Wide;
    #[inline]
    fn bitand(self, rhs: Wide) -> Wide {
        Wide([
            self.0[0] & rhs.0[0],
            self.0[1] & rhs.0[1],
            self.0[2] & rhs.0[2],
            self.0[3] & rhs.0[3],
        ])
    }
}

impl core::ops::BitOr for Wide {
    type Output = Wide;
    #[inline]
    fn bitor(self, rhs: Wide) -> Wide {
        Wide([
            self.0[0] | rhs.0[0],
            self.0[1] | rhs.0[1],
            self.0[2] | rhs.0[2],
            self.0[3] | rhs.0[3],
        ])
    }
}

impl core::ops::BitXor for Wide {
    type Output = Wide;
    #[inline]
    fn bitxor(self, rhs: Wide) -> Wide {
        Wide([
            self.0[0] ^ rhs.0[0],
            self.0[1] ^ rhs.0[1],
            self.0[2] ^ rhs.0[2],
            self.0[3] ^ rhs.0[3],
        ])
    }
}

impl core::ops::Not for Wide {
    type Output = Wide;
    #[inline]
    fn not(self) -> Wide {
        Wide::not(self)
    }
}
