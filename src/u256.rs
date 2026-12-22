#![doc = include_str!("../docs/u256.md")]

use core::cmp::Ordering;
use core::fmt;
use core::str::FromStr;

use crate::Error;
use crate::i256::Int;
use crate::macros::impl_int_ops;
use crate::text;
use crate::wide::{self, Wide};

/// Size of the value in bytes.
pub const BYTES: usize = 32;

/// Size of the value in bits.
pub const BITS: u32 = 256;

/// An unsigned 256-bit integer.
///
/// The default value is zero. A value is plain data: `Copy`, comparable,
/// hashable and sortable. No operation allocates.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct UInt(pub(crate) Wide);

impl UInt {
    /// Zero, which is also the default value.
    pub const ZERO: UInt = UInt(Wide::ZERO);
    /// One.
    pub const ONE: UInt = UInt(Wide::ONE);
    /// The smallest value: zero.
    pub const MIN: UInt = UInt(Wide::ZERO);
    /// The largest value: 2<sup>256</sup> − 1.
    pub const MAX: UInt = UInt(Wide::MAX);
    /// Size of the value in bits.
    pub const BITS: u32 = BITS;
    /// Size of the value in bytes.
    pub const BYTES: usize = BYTES;

    /// The value with the given 64-bit words, most significant first, as
    /// the Go module's `FromWords`.
    #[inline]
    pub const fn from_words(words: [u64; 4]) -> UInt {
        UInt(Wide([words[3], words[2], words[1], words[0]]))
    }

    /// The 64-bit words of the value, most significant first.
    #[inline]
    pub const fn words(self) -> [u64; 4] {
        let w = self.0.0;
        [w[3], w[2], w[1], w[0]]
    }

    /// The whole part of `f`, or `None` if `f` is NaN, −1 or below, or
    /// 2<sup>256</sup> or above.
    #[inline]
    pub fn from_f64(f: f64) -> Option<UInt> {
        const LIMIT: f64 =
            115792089237316195423570985008687907853269984665640564039457584007913129639936.0; // 2^256
        if f > -1.0 && f < LIMIT {
            Some(UInt(if f < 1.0 {
                Wide::ZERO
            } else {
                Wide::from_f64(f)
            }))
        } else {
            None
        }
    }

    /// The nearest `f64`. A value half way between two goes to the even
    /// one, as a cast of a native integer does.
    #[inline]
    pub fn to_f64(self) -> f64 {
        self.0.to_f64()
    }

    /// Reads a decimal integer from ASCII bytes: digits after an optional
    /// `+`. A `-` is accepted only before zero.
    pub const fn from_ascii(src: &[u8]) -> Result<UInt, Error> {
        let (neg, digits) = text::split_sign(src);
        match Wide::parse(digits) {
            Ok(v) if neg && !v.is_zero() => Err(Error::IntegerOutOfRange),
            Ok(v) => Ok(UInt(v)),
            Err(e) => Err(e),
        }
    }

    /// The binary form: 32 bytes, most significant first.
    #[inline]
    pub const fn to_be_bytes(self) -> [u8; BYTES] {
        self.0.to_be_bytes()
    }

    /// The value with the given binary form. Every 32 bytes are a value.
    #[inline]
    pub const fn from_be_bytes(bytes: [u8; BYTES]) -> UInt {
        UInt(Wide::from_be_bytes(bytes))
    }

    /// The same bits as a signed integer: values of 2<sup>255</sup> and
    /// above become negative.
    #[inline]
    pub const fn cast_signed(self) -> Int {
        Int(self.0)
    }

    /// `self + rhs`, or `None` if it is out of range.
    #[inline]
    pub const fn checked_add(self, rhs: UInt) -> Option<UInt> {
        match self.0.overflowing_add(rhs.0) {
            (v, false) => Some(UInt(v)),
            _ => None,
        }
    }

    /// `self + rhs` wrapped to 256 bits, and whether it was out of range.
    #[inline]
    pub const fn overflowing_add(self, rhs: UInt) -> (UInt, bool) {
        let (v, o) = self.0.overflowing_add(rhs.0);
        (UInt(v), o)
    }

    /// `self + rhs` wrapped to 256 bits.
    #[inline]
    pub const fn wrapping_add(self, rhs: UInt) -> UInt {
        UInt(self.0.overflowing_add(rhs.0).0)
    }

    /// `self - rhs`, or `None` if it is below zero.
    #[inline]
    pub const fn checked_sub(self, rhs: UInt) -> Option<UInt> {
        match self.0.overflowing_sub(rhs.0) {
            (v, false) => Some(UInt(v)),
            _ => None,
        }
    }

    /// `self - rhs` wrapped to 256 bits, and whether it was below zero.
    #[inline]
    pub const fn overflowing_sub(self, rhs: UInt) -> (UInt, bool) {
        let (v, o) = self.0.overflowing_sub(rhs.0);
        (UInt(v), o)
    }

    /// `self - rhs` wrapped to 256 bits.
    #[inline]
    pub const fn wrapping_sub(self, rhs: UInt) -> UInt {
        UInt(self.0.overflowing_sub(rhs.0).0)
    }

    /// `self * rhs`, or `None` if it is out of range.
    #[inline]
    pub const fn checked_mul(self, rhs: UInt) -> Option<UInt> {
        match self.0.overflowing_mul(rhs.0) {
            (v, false) => Some(UInt(v)),
            _ => None,
        }
    }

    /// `self * rhs` wrapped to 256 bits, and whether it was out of range.
    #[inline]
    pub const fn overflowing_mul(self, rhs: UInt) -> (UInt, bool) {
        let (v, o) = self.0.overflowing_mul(rhs.0);
        (UInt(v), o)
    }

    /// `self * rhs` wrapped to 256 bits.
    #[inline]
    pub const fn wrapping_mul(self, rhs: UInt) -> UInt {
        UInt(self.0.overflowing_mul(rhs.0).0)
    }

    /// The quotient and the remainder of `self / rhs`, or `None` if `rhs`
    /// is zero.
    #[inline]
    pub const fn checked_div_rem(self, rhs: UInt) -> Option<(UInt, UInt)> {
        if rhs.0.is_zero() {
            return None;
        }
        let (q, r) = self.0.div_rem(rhs.0);
        Some((UInt(q), UInt(r)))
    }

    /// `self / rhs`, or `None` if `rhs` is zero.
    #[inline]
    pub const fn checked_div(self, rhs: UInt) -> Option<UInt> {
        match self.checked_div_rem(rhs) {
            Some((q, _)) => Some(q),
            None => None,
        }
    }

    /// `self % rhs`, or `None` if `rhs` is zero.
    #[inline]
    pub const fn checked_rem(self, rhs: UInt) -> Option<UInt> {
        match self.checked_div_rem(rhs) {
            Some((_, r)) => Some(r),
            None => None,
        }
    }

    /// `-self`, which is in range only for zero.
    #[inline]
    pub const fn checked_neg(self) -> Option<UInt> {
        if self.0.is_zero() { Some(self) } else { None }
    }

    /// `-self` wrapped to 256 bits, and whether it was out of range.
    #[inline]
    pub const fn overflowing_neg(self) -> (UInt, bool) {
        (UInt(self.0.wrapping_neg()), !self.0.is_zero())
    }

    /// `-self` wrapped to 256 bits: 2<sup>256</sup> − `self`, and zero for
    /// zero.
    #[inline]
    pub const fn wrapping_neg(self) -> UInt {
        UInt(self.0.wrapping_neg())
    }

    /// The value itself: an unsigned integer is its own magnitude. The
    /// method is here because the signed types have it.
    #[inline]
    pub const fn checked_abs(self) -> Option<UInt> {
        Some(self)
    }

    /// `self` to the power `exp`, or `None` if it is out of range.
    #[inline]
    pub const fn checked_pow(self, exp: u32) -> Option<UInt> {
        match self.overflowing_pow(exp) {
            (v, false) => Some(v),
            _ => None,
        }
    }

    /// `self` to the power `exp` wrapped to 256 bits, and whether it was
    /// out of range.
    pub const fn overflowing_pow(self, mut exp: u32) -> (UInt, bool) {
        let (mut base, mut acc, mut over) = (self.0, Wide::ONE, false);
        // Whether the square in hand is already out of range, which matters
        // only if it is used again.
        let mut base_over = false;
        while exp != 0 {
            if exp & 1 == 1 {
                let (v, o) = acc.overflowing_mul(base);
                acc = v;
                over |= o | base_over;
            }
            exp >>= 1;
            if exp != 0 {
                let (v, o) = base.overflowing_mul(base);
                base = v;
                base_over |= o;
            }
        }
        (UInt(acc), over)
    }

    /// The sum of `vals`, or `None` if a running total is out of range.
    #[inline]
    pub fn checked_sum<I: IntoIterator<Item = UInt>>(vals: I) -> Option<UInt> {
        vals.into_iter().try_fold(UInt::ZERO, UInt::checked_add)
    }

    /// The sum of `vals` wrapped to 256 bits, and whether any running total
    /// was out of range.
    #[inline]
    pub fn overflowing_sum<I: IntoIterator<Item = UInt>>(vals: I) -> (UInt, bool) {
        vals.into_iter()
            .fold((UInt::ZERO, false), |(total, over), v| {
                let (total, o) = total.overflowing_add(v);
                (total, over | o)
            })
    }

    /// `self << n`. A count of 256 or more shifts every bit out and gives
    /// zero.
    #[inline]
    pub const fn unbounded_shl(self, n: u32) -> UInt {
        UInt(self.0.unbounded_shl(n))
    }

    /// `self >> n`. A count of 256 or more gives zero.
    #[inline]
    pub const fn unbounded_shr(self, n: u32) -> UInt {
        UInt(self.0.unbounded_shr(n))
    }

    /// Whether bit `i` is set, counting from the least significant as bit
    /// zero. Bits at 256 and above are not set.
    #[inline]
    pub const fn bit(self, i: u32) -> bool {
        self.0.bit(i)
    }

    /// The number of bits needed to write the value: zero for zero.
    #[inline]
    pub const fn bit_len(self) -> u32 {
        BITS - self.0.leading_zeros()
    }

    /// The number of zero bits below the lowest set bit, and 256 for zero.
    #[inline]
    pub const fn trailing_zeros(self) -> u32 {
        self.0.trailing_zeros()
    }

    /// Whether the value is zero.
    #[inline]
    pub const fn is_zero(self) -> bool {
        self.0.is_zero()
    }

    /// Zero for zero and one for anything else.
    #[inline]
    pub const fn signum(self) -> i32 {
        !self.0.is_zero() as i32
    }

    /// Always false. The method is here because the signed types have it.
    #[inline]
    pub const fn is_negative(self) -> bool {
        false
    }

    /// Whether the value is above zero.
    #[inline]
    pub const fn is_positive(self) -> bool {
        !self.0.is_zero()
    }

    fn fmt_hex(self, f: &mut fmt::Formatter<'_>, upper: bool) -> fmt::Result {
        fmt_hex(self.0, true, f, upper)
    }
}

/// Writes a magnitude in hexadecimal, after a minus sign if `nonneg` is
/// false, honouring the formatter's flags as the native integers do.
pub(crate) fn fmt_hex(
    mut m: Wide,
    nonneg: bool,
    f: &mut fmt::Formatter<'_>,
    upper: bool,
) -> fmt::Result {
    let table: &[u8; 16] = if upper {
        b"0123456789ABCDEF"
    } else {
        b"0123456789abcdef"
    };
    let mut buf = [0u8; 64];
    let mut at = buf.len();
    loop {
        at -= 1;
        buf[at] = table[(m.0[0] & 15) as usize];
        m = m.unbounded_shr(4);
        if m.is_zero() {
            break;
        }
    }
    // The digits are ASCII, so this cannot fail.
    let digits = core::str::from_utf8(&buf[at..]).map_err(|_| fmt::Error)?;
    f.pad_integral(nonneg, "0x", digits)
}

/// Writes a magnitude in decimal, after a minus sign if `nonneg` is false,
/// honouring the formatter's flags as the native integers do.
pub(crate) fn fmt_decimal(m: Wide, nonneg: bool, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if m.hi() == 0 && m.lo() >> 127 == 0 {
        // The machine's own integers write a value that fits them, and do
        // it faster.
        let v = m.lo() as i128;
        return fmt::Display::fmt(&if nonneg { v } else { -v }, f);
    }
    let mut buf = [0u8; wide::MAX_DIGITS];
    let at = m.write_decimal(&mut buf);
    let digits = core::str::from_utf8(&buf[at..]).map_err(|_| fmt::Error)?;
    f.pad_integral(nonneg, "", digits)
}

impl_int_ops!(UInt);

impl PartialOrd for UInt {
    #[inline]
    fn partial_cmp(&self, other: &UInt) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for UInt {
    #[inline]
    fn cmp(&self, other: &UInt) -> Ordering {
        self.0.cmp(other.0)
    }
}

macro_rules! from_unsigned {
    ($($from:ty),+) => {
        $(
            impl From<$from> for UInt {
                #[inline]
                fn from(v: $from) -> UInt {
                    UInt(Wide::from_halves(0, v as u128))
                }
            }
        )+
    };
}

macro_rules! try_from_signed {
    ($($from:ty),+) => {
        $(
            impl TryFrom<$from> for UInt {
                type Error = Error;
                #[inline]
                fn try_from(v: $from) -> Result<UInt, Error> {
                    if v < 0 {
                        Err(Error::IntegerOutOfRange)
                    } else {
                        Ok(UInt(Wide::from_halves(0, v as u128)))
                    }
                }
            }
        )+
    };
}

macro_rules! try_into_native {
    ($($to:ty),+) => {
        $(
            impl TryFrom<UInt> for $to {
                type Error = Error;
                #[inline]
                fn try_from(v: UInt) -> Result<$to, Error> {
                    if v.0.hi() != 0 {
                        return Err(Error::IntegerOutOfRange);
                    }
                    <$to>::try_from(v.0.lo()).map_err(|_| Error::IntegerOutOfRange)
                }
            }
        )+
    };
}

from_unsigned!(u8, u16, u32, u64, u128);
try_from_signed!(i8, i16, i32, i64, i128);
try_into_native!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128);

impl From<crate::U128> for UInt {
    #[inline]
    fn from(v: crate::U128) -> UInt {
        UInt::from(v.get())
    }
}

impl TryFrom<crate::I128> for UInt {
    type Error = Error;
    #[inline]
    fn try_from(v: crate::I128) -> Result<UInt, Error> {
        UInt::try_from(v.get())
    }
}

impl TryFrom<UInt> for crate::U128 {
    type Error = Error;
    #[inline]
    fn try_from(v: UInt) -> Result<crate::U128, Error> {
        u128::try_from(v).map(crate::U128::new)
    }
}

impl TryFrom<UInt> for crate::I128 {
    type Error = Error;
    #[inline]
    fn try_from(v: UInt) -> Result<crate::I128, Error> {
        i128::try_from(v).map(crate::I128::new)
    }
}

impl TryFrom<Int> for UInt {
    type Error = Error;
    /// Fails for a negative value.
    #[inline]
    fn try_from(v: Int) -> Result<UInt, Error> {
        if v.is_negative() {
            Err(Error::IntegerOutOfRange)
        } else {
            Ok(UInt(v.0))
        }
    }
}

impl TryFrom<&[u8]> for UInt {
    type Error = Error;
    /// Reads the binary form. Anything but 32 bytes is
    /// [`Error::InvalidBinary`].
    #[inline]
    fn try_from(bytes: &[u8]) -> Result<UInt, Error> {
        match <[u8; BYTES]>::try_from(bytes) {
            Ok(b) => Ok(UInt::from_be_bytes(b)),
            Err(_) => Err(Error::InvalidBinary),
        }
    }
}

impl From<[u8; BYTES]> for UInt {
    #[inline]
    fn from(bytes: [u8; BYTES]) -> UInt {
        UInt::from_be_bytes(bytes)
    }
}

impl From<UInt> for [u8; BYTES] {
    #[inline]
    fn from(v: UInt) -> [u8; BYTES] {
        v.to_be_bytes()
    }
}

impl FromStr for UInt {
    type Err = Error;
    /// Reads a decimal integer: digits after an optional `+`. A `-` is
    /// accepted only before zero.
    #[inline]
    fn from_str(s: &str) -> Result<UInt, Error> {
        UInt::from_ascii(s.as_bytes())
    }
}

impl fmt::Display for UInt {
    /// Writes the value in decimal. The sign, width, fill and zero-padding
    /// flags apply as they do to the native integers.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt_decimal(self.0, true, f)
    }
}

impl fmt::Debug for UInt {
    /// Writes what `Display` does, as the native integers do.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::LowerHex for UInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fmt_hex(f, false)
    }
}

impl fmt::UpperHex for UInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fmt_hex(f, true)
    }
}
