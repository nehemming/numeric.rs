#![doc = include_str!("../docs/u128.md")]

use core::fmt;
use core::str::FromStr;

use crate::Error;
use crate::i128::Int;
use crate::macros::{impl_int_from, impl_int_ops, impl_int_try_from, impl_int_try_into};
use crate::text;

/// Size of the value, and of its binary encoding, in bytes.
pub const BYTES: usize = 16;

/// Size of the value in bits.
pub const BITS: u32 = 128;

/// An unsigned 128-bit integer, from 0 to 2<sup>128</sup> − 1.
///
/// The default value is zero. `UInt` is a plain value: copy it, compare it
/// with `==`, order it, and use it as a map key.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct UInt(u128);

impl UInt {
    /// The number zero, which is also the default value.
    pub const ZERO: UInt = UInt(0);
    /// The number one.
    pub const ONE: UInt = UInt(1);
    /// The smallest value, which is zero.
    pub const MIN: UInt = UInt(0);
    /// The largest value, 2<sup>128</sup> − 1.
    pub const MAX: UInt = UInt(u128::MAX);
    /// Size of the value in bits.
    pub const BITS: u32 = BITS;
    /// Size of the value, and of its binary encoding, in bytes.
    pub const BYTES: usize = BYTES;

    /// Returns `v` as a `UInt`.
    #[inline]
    pub const fn new(v: u128) -> UInt {
        UInt(v)
    }

    /// Returns the value as the native integer.
    #[inline]
    pub const fn get(self) -> u128 {
        self.0
    }

    /// Returns the value with the given 64-bit words, the more significant
    /// first.
    ///
    /// ```
    /// use numeric::u128::UInt;
    /// assert_eq!(UInt::from_words(1, 0).to_string(), "18446744073709551616"); // 2^64
    /// ```
    #[inline]
    pub const fn from_words(hi: u64, lo: u64) -> UInt {
        UInt((hi as u128) << 64 | lo as u128)
    }

    /// Returns the two 64-bit words of the value, the more significant
    /// first.
    #[inline]
    pub const fn words(self) -> (u64, u64) {
        ((self.0 >> 64) as u64, self.0 as u64)
    }

    /// Returns `f` with its fraction discarded, or `None` if `f` is NaN,
    /// negative by one or more, or too large.
    ///
    /// ```
    /// use numeric::u128::UInt;
    /// assert_eq!(UInt::from_f64(2.5), Some(UInt::from(2u8)));
    /// assert_eq!(UInt::from_f64(-0.99), Some(UInt::ZERO));
    /// assert_eq!(UInt::from_f64(-1.0), None);
    /// ```
    #[inline]
    pub fn from_f64(f: f64) -> Option<UInt> {
        const LIMIT: f64 = 340282366920938463463374607431768211456.0; // 2^128
        if f > -1.0 && f < LIMIT {
            Some(UInt(f as u128)) // the cast truncates, and takes -0.5 to zero
        } else {
            None
        }
    }

    /// Returns the `f64` nearest to the value, rounding to even.
    #[inline]
    pub const fn to_f64(self) -> f64 {
        self.0 as f64
    }

    /// Reads a decimal integer from ASCII bytes: digits, after an optional
    /// `+`. A `-` is accepted only before zero.
    ///
    /// This is what [`str::parse`] calls. Whitespace, a fraction, an
    /// exponent or a prefix such as `0x` is an error.
    ///
    /// ```
    /// use numeric::{Error, u128::UInt};
    /// assert_eq!(UInt::from_ascii(b"+0042"), Ok(UInt::from(42u8)));
    /// assert_eq!(UInt::from_ascii(b"-0"), Ok(UInt::ZERO));
    /// assert_eq!(UInt::from_ascii(b"-1"), Err(Error::IntegerOutOfRange));
    /// assert_eq!(UInt::from_ascii(b"1e3"), Err(Error::InvalidCharacter));
    /// assert_eq!(UInt::from_ascii(b""), Err(Error::NoDigitsInInput));
    /// ```
    pub const fn from_ascii(src: &[u8]) -> Result<UInt, Error> {
        let (neg, digits) = text::split_sign(src);
        match text::parse_u128(digits) {
            Ok(v) if neg && v != 0 => Err(Error::IntegerOutOfRange),
            Ok(v) => Ok(UInt(v)),
            Err(e) => Err(e),
        }
    }

    /// Returns the value as its 16 bytes, most significant first. This is
    /// the binary encoding, the same on every platform.
    #[inline]
    pub const fn to_be_bytes(self) -> [u8; BYTES] {
        self.0.to_be_bytes()
    }

    /// Returns the value of 16 bytes, most significant first.
    #[inline]
    pub const fn from_be_bytes(bytes: [u8; BYTES]) -> UInt {
        UInt(u128::from_be_bytes(bytes))
    }

    /// Returns the same bits read as the signed type: values above the
    /// signed range wrap to negative ones.
    #[inline]
    pub const fn cast_signed(self) -> Int {
        Int::new(self.0 as i128)
    }

    /// Returns `self + rhs`, or `None` if that is out of range.
    #[inline]
    pub const fn checked_add(self, rhs: UInt) -> Option<UInt> {
        match self.0.checked_add(rhs.0) {
            Some(v) => Some(UInt(v)),
            None => None,
        }
    }

    /// Returns `self + rhs` wrapped to 128 bits, and whether it was out of
    /// range.
    #[inline]
    pub const fn overflowing_add(self, rhs: UInt) -> (UInt, bool) {
        let (v, o) = self.0.overflowing_add(rhs.0);
        (UInt(v), o)
    }

    /// Returns `self + rhs` wrapped to 128 bits.
    #[inline]
    pub const fn wrapping_add(self, rhs: UInt) -> UInt {
        UInt(self.0.wrapping_add(rhs.0))
    }

    /// Returns `self - rhs`, or `None` if `rhs` is the larger.
    #[inline]
    pub const fn checked_sub(self, rhs: UInt) -> Option<UInt> {
        match self.0.checked_sub(rhs.0) {
            Some(v) => Some(UInt(v)),
            None => None,
        }
    }

    /// Returns `self - rhs` wrapped to 128 bits, and whether it was out of
    /// range.
    #[inline]
    pub const fn overflowing_sub(self, rhs: UInt) -> (UInt, bool) {
        let (v, o) = self.0.overflowing_sub(rhs.0);
        (UInt(v), o)
    }

    /// Returns `self - rhs` wrapped to 128 bits.
    #[inline]
    pub const fn wrapping_sub(self, rhs: UInt) -> UInt {
        UInt(self.0.wrapping_sub(rhs.0))
    }

    /// Returns `self * rhs`, or `None` if that is out of range.
    #[inline]
    pub const fn checked_mul(self, rhs: UInt) -> Option<UInt> {
        match self.0.checked_mul(rhs.0) {
            Some(v) => Some(UInt(v)),
            None => None,
        }
    }

    /// Returns `self * rhs` wrapped to 128 bits, and whether it was out of
    /// range.
    #[inline]
    pub const fn overflowing_mul(self, rhs: UInt) -> (UInt, bool) {
        let (v, o) = self.0.overflowing_mul(rhs.0);
        (UInt(v), o)
    }

    /// Returns `self * rhs` wrapped to 128 bits.
    #[inline]
    pub const fn wrapping_mul(self, rhs: UInt) -> UInt {
        UInt(self.0.wrapping_mul(rhs.0))
    }

    /// Returns the quotient `self / rhs` and the remainder `self % rhs`, or
    /// `None` if `rhs` is zero.
    ///
    /// ```
    /// use numeric::u128::UInt;
    /// let (q, r) = UInt::from(17u8).checked_div_rem(UInt::from(5u8)).unwrap();
    /// assert_eq!((q.get(), r.get()), (3, 2));
    /// ```
    #[inline]
    pub const fn checked_div_rem(self, rhs: UInt) -> Option<(UInt, UInt)> {
        if rhs.0 == 0 {
            return None;
        }
        Some((UInt(self.0 / rhs.0), UInt(self.0 % rhs.0)))
    }

    /// Returns `self / rhs`, discarding the remainder, or `None` if `rhs`
    /// is zero.
    #[inline]
    pub const fn checked_div(self, rhs: UInt) -> Option<UInt> {
        match self.0.checked_div(rhs.0) {
            Some(v) => Some(UInt(v)),
            None => None,
        }
    }

    /// Returns `self % rhs`, or `None` if `rhs` is zero.
    #[inline]
    pub const fn checked_rem(self, rhs: UInt) -> Option<UInt> {
        match self.0.checked_rem(rhs.0) {
            Some(v) => Some(UInt(v)),
            None => None,
        }
    }

    /// Returns `-self`, which is in range only for zero.
    #[inline]
    pub const fn checked_neg(self) -> Option<UInt> {
        match self.0.checked_neg() {
            Some(v) => Some(UInt(v)),
            None => None,
        }
    }

    /// Returns `-self` wrapped to 128 bits, and whether it was out of
    /// range.
    #[inline]
    pub const fn overflowing_neg(self) -> (UInt, bool) {
        let (v, o) = self.0.overflowing_neg();
        (UInt(v), o)
    }

    /// Returns `-self` wrapped to 128 bits: 2<sup>128</sup> − `self`, or
    /// zero for zero.
    #[inline]
    pub const fn wrapping_neg(self) -> UInt {
        UInt(self.0.wrapping_neg())
    }

    /// Returns the value, which is never negative. It is here because the
    /// signed types have it.
    #[inline]
    pub const fn checked_abs(self) -> Option<UInt> {
        Some(self)
    }

    /// Returns `self` to the power `exp`, or `None` if that is out of
    /// range. Anything to the power zero is one.
    #[inline]
    pub const fn checked_pow(self, exp: u32) -> Option<UInt> {
        match self.0.checked_pow(exp) {
            Some(v) => Some(UInt(v)),
            None => None,
        }
    }

    /// Returns `self` to the power `exp` wrapped to 128 bits, and whether
    /// it was out of range.
    #[inline]
    pub const fn overflowing_pow(self, exp: u32) -> (UInt, bool) {
        let (v, o) = self.0.overflowing_pow(exp);
        (UInt(v), o)
    }

    /// Returns the sum of `vals`, or `None` if the running total went out
    /// of range at any point. The sum of nothing is zero.
    ///
    /// ```
    /// use numeric::u128::UInt;
    /// let vals = [UInt::ONE, UInt::ONE, UInt::ONE];
    /// assert_eq!(UInt::checked_sum(vals), Some(UInt::from(3u8)));
    /// assert_eq!(UInt::checked_sum([UInt::MAX, UInt::ONE]), None);
    /// ```
    #[inline]
    pub fn checked_sum<I: IntoIterator<Item = UInt>>(vals: I) -> Option<UInt> {
        vals.into_iter().try_fold(UInt::ZERO, UInt::checked_add)
    }

    /// Returns the sum of `vals` wrapped to 128 bits, and whether the
    /// running total went out of range at any point.
    #[inline]
    pub fn overflowing_sum<I: IntoIterator<Item = UInt>>(vals: I) -> (UInt, bool) {
        vals.into_iter()
            .fold((UInt::ZERO, false), |(total, over), v| {
                let (total, o) = total.overflowing_add(v);
                (total, over | o)
            })
    }

    /// Returns the value shifted left by `n` bits. Bits shifted out at the
    /// top are lost, and a shift of 128 or more gives zero. The `<<`
    /// operator does the same.
    #[inline]
    pub const fn unbounded_shl(self, n: u32) -> UInt {
        UInt(self.0.unbounded_shl(n))
    }

    /// Returns the value shifted right by `n` bits. A shift of 128 or more
    /// gives zero. The `>>` operator does the same.
    #[inline]
    pub const fn unbounded_shr(self, n: u32) -> UInt {
        UInt(self.0.unbounded_shr(n))
    }

    /// Returns bit `i` of the value, counting the least significant as bit
    /// 0. A bit above the top is clear.
    #[inline]
    pub const fn bit(self, i: u32) -> bool {
        i < BITS && self.0 >> i & 1 != 0
    }

    /// Returns the number of bits needed to write the value, which is 0 for
    /// zero.
    #[inline]
    pub const fn bit_len(self) -> u32 {
        BITS - self.0.leading_zeros()
    }

    /// Returns the number of zero bits below the lowest set bit, which is
    /// 128 for zero.
    #[inline]
    pub const fn trailing_zeros(self) -> u32 {
        self.0.trailing_zeros()
    }

    /// Reports whether the value is zero.
    #[inline]
    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// Returns 0 if the value is zero and 1 otherwise.
    #[inline]
    pub const fn signum(self) -> i32 {
        (self.0 != 0) as i32
    }

    /// Reports whether the value is below zero, which it never is.
    #[inline]
    pub const fn is_negative(self) -> bool {
        false
    }

    /// Reports whether the value is above zero.
    #[inline]
    pub const fn is_positive(self) -> bool {
        self.0 != 0
    }
}

impl_int_ops!(UInt);
impl_int_from!(UInt, u128, u8, u16, u32, u64, u128);
impl_int_try_from!(UInt, u128, i8, i16, i32, i64, i128);
impl_int_try_into!(UInt, u8, u16, u32, u64, i8, i16, i32, i64, i128);

impl From<UInt> for u128 {
    #[inline]
    fn from(v: UInt) -> u128 {
        v.0
    }
}

impl TryFrom<Int> for UInt {
    type Error = Error;
    /// Fails for a negative value. [`Int::cast_unsigned`] gives the same
    /// bits read as unsigned instead.
    #[inline]
    fn try_from(v: Int) -> Result<UInt, Error> {
        UInt::try_from(v.get())
    }
}

impl TryFrom<&[u8]> for UInt {
    type Error = Error;
    /// Reads the binary encoding: exactly 16 bytes, most significant first.
    /// Any other length is [`Error::InvalidBinary`].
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
    /// See [`UInt::from_ascii`].
    #[inline]
    fn from_str(s: &str) -> Result<UInt, Error> {
        UInt::from_ascii(s.as_bytes())
    }
}

impl fmt::Display for UInt {
    /// Writes the value in decimal. The sign, width, fill and zero-padding
    /// flags apply as they do to the native integers.
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl fmt::Debug for UInt {
    /// Writes what `Display` does, as the native integers do.
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl fmt::LowerHex for UInt {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::LowerHex::fmt(&self.0, f)
    }
}

impl fmt::UpperHex for UInt {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::UpperHex::fmt(&self.0, f)
    }
}
