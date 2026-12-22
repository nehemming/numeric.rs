#![doc = include_str!("../docs/i128.md")]

use core::fmt;
use core::str::FromStr;

use crate::Error;
use crate::macros::{impl_int_from, impl_int_ops, impl_int_try_from, impl_int_try_into};
use crate::text;
use crate::u128::UInt;

/// Size of the value, and of its binary encoding, in bytes.
pub const BYTES: usize = 16;

/// Size of the value in bits.
pub const BITS: u32 = 128;

/// A signed 128-bit integer, from −2<sup>127</sup> to 2<sup>127</sup> − 1,
/// in two's complement.
///
/// The default value is zero. `Int` is a plain value: copy it, compare it
/// with `==`, order it, and use it as a map key.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct Int(i128);

impl Int {
    /// The number zero, which is also the default value.
    pub const ZERO: Int = Int(0);
    /// The number one.
    pub const ONE: Int = Int(1);
    /// The smallest value, −2<sup>127</sup>.
    pub const MIN: Int = Int(i128::MIN);
    /// The largest value, 2<sup>127</sup> − 1.
    pub const MAX: Int = Int(i128::MAX);
    /// Size of the value in bits.
    pub const BITS: u32 = BITS;
    /// Size of the value, and of its binary encoding, in bytes.
    pub const BYTES: usize = BYTES;

    /// Returns `v` as an `Int`.
    #[inline]
    pub const fn new(v: i128) -> Int {
        Int(v)
    }

    /// Returns the value as the native integer.
    #[inline]
    pub const fn get(self) -> i128 {
        self.0
    }

    /// Returns `f` with its fraction discarded, or `None` if `f` is NaN or
    /// out of range.
    ///
    /// ```
    /// use numeric::i128::Int;
    /// assert_eq!(Int::from_f64(-2.5), Some(Int::from(-2)));
    /// assert_eq!(Int::from_f64(f64::NAN), None);
    /// ```
    #[inline]
    pub fn from_f64(f: f64) -> Option<Int> {
        const LIMIT: f64 = 170141183460469231731687303715884105728.0; // 2^127
        // No f64 lies between -2^127 - 1 and -2^127, so the bounds are those
        // of the truncated value.
        if (-LIMIT..LIMIT).contains(&f) {
            Some(Int(f as i128)) // the cast truncates toward zero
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
    /// `+` or `-`.
    ///
    /// This is what [`str::parse`] calls. Whitespace, a fraction, an
    /// exponent or a prefix such as `0x` is an error.
    ///
    /// ```
    /// use numeric::{Error, i128::Int};
    /// assert_eq!(Int::from_ascii(b"-0042"), Ok(Int::from(-42)));
    /// assert_eq!(Int::from_ascii(b"--1"), Err(Error::InvalidCharacter));
    /// assert_eq!(Int::from_ascii(b"-"), Err(Error::NoDigitsInInput));
    /// ```
    pub const fn from_ascii(src: &[u8]) -> Result<Int, Error> {
        let (neg, digits) = text::split_sign(src);
        match text::parse_u128(digits) {
            Ok(m) => signed(m, neg),
            Err(e) => Err(e),
        }
    }

    /// Returns the value as its 16 bytes in two's complement, most
    /// significant first. This is the binary encoding, the same on every
    /// platform.
    #[inline]
    pub const fn to_be_bytes(self) -> [u8; BYTES] {
        self.0.to_be_bytes()
    }

    /// Returns the value of 16 bytes in two's complement, most significant
    /// first.
    #[inline]
    pub const fn from_be_bytes(bytes: [u8; BYTES]) -> Int {
        Int(i128::from_be_bytes(bytes))
    }

    /// Returns the same bits read as the unsigned type: negative values
    /// wrap to ones above the signed range.
    #[inline]
    pub const fn cast_unsigned(self) -> UInt {
        UInt::new(self.0 as u128)
    }

    /// Returns the absolute value as the unsigned type, where the smallest
    /// value's also fits.
    #[inline]
    pub const fn unsigned_abs(self) -> UInt {
        UInt::new(self.0.unsigned_abs())
    }

    /// Returns `self + rhs`, or `None` if that is out of range.
    #[inline]
    pub const fn checked_add(self, rhs: Int) -> Option<Int> {
        match self.0.checked_add(rhs.0) {
            Some(v) => Some(Int(v)),
            None => None,
        }
    }

    /// Returns `self + rhs` wrapped to 128 bits, and whether it was out of
    /// range.
    #[inline]
    pub const fn overflowing_add(self, rhs: Int) -> (Int, bool) {
        let (v, o) = self.0.overflowing_add(rhs.0);
        (Int(v), o)
    }

    /// Returns `self + rhs` wrapped to 128 bits.
    #[inline]
    pub const fn wrapping_add(self, rhs: Int) -> Int {
        Int(self.0.wrapping_add(rhs.0))
    }

    /// Returns `self - rhs`, or `None` if that is out of range.
    #[inline]
    pub const fn checked_sub(self, rhs: Int) -> Option<Int> {
        match self.0.checked_sub(rhs.0) {
            Some(v) => Some(Int(v)),
            None => None,
        }
    }

    /// Returns `self - rhs` wrapped to 128 bits, and whether it was out of
    /// range.
    #[inline]
    pub const fn overflowing_sub(self, rhs: Int) -> (Int, bool) {
        let (v, o) = self.0.overflowing_sub(rhs.0);
        (Int(v), o)
    }

    /// Returns `self - rhs` wrapped to 128 bits.
    #[inline]
    pub const fn wrapping_sub(self, rhs: Int) -> Int {
        Int(self.0.wrapping_sub(rhs.0))
    }

    /// Returns `self * rhs`, or `None` if that is out of range.
    #[inline]
    pub const fn checked_mul(self, rhs: Int) -> Option<Int> {
        match self.0.checked_mul(rhs.0) {
            Some(v) => Some(Int(v)),
            None => None,
        }
    }

    /// Returns `self * rhs` wrapped to 128 bits, and whether it was out of
    /// range.
    #[inline]
    pub const fn overflowing_mul(self, rhs: Int) -> (Int, bool) {
        let (v, o) = self.0.overflowing_mul(rhs.0);
        (Int(v), o)
    }

    /// Returns `self * rhs` wrapped to 128 bits.
    #[inline]
    pub const fn wrapping_mul(self, rhs: Int) -> Int {
        Int(self.0.wrapping_mul(rhs.0))
    }

    /// Returns the quotient `self / rhs`, truncated toward zero, and the
    /// remainder `self % rhs`, which has the sign of `self`.
    ///
    /// The result is `None` if `rhs` is zero, and for the one quotient that
    /// is out of range: the smallest value divided by −1.
    ///
    /// ```
    /// use numeric::i128::Int;
    /// let (q, r) = Int::from(-17).checked_div_rem(Int::from(5)).unwrap();
    /// assert_eq!((q.get(), r.get()), (-3, -2));
    /// assert_eq!(Int::MIN.checked_div_rem(Int::from(-1)), None);
    /// ```
    #[inline]
    pub const fn checked_div_rem(self, rhs: Int) -> Option<(Int, Int)> {
        match self.0.checked_div(rhs.0) {
            Some(q) => Some((Int(q), Int(self.0.wrapping_rem(rhs.0)))),
            None => None,
        }
    }

    /// Returns `self / rhs`, truncated toward zero. The result is `None`
    /// where [`checked_div_rem`](Int::checked_div_rem) gives `None`.
    #[inline]
    pub const fn checked_div(self, rhs: Int) -> Option<Int> {
        match self.0.checked_div(rhs.0) {
            Some(v) => Some(Int(v)),
            None => None,
        }
    }

    /// Returns `self % rhs`, which has the sign of `self`, or `None` if
    /// `rhs` is zero.
    ///
    /// The remainder of the smallest value divided by −1 is zero, although
    /// that quotient is out of range. The native integers give `None`
    /// there.
    #[inline]
    pub const fn checked_rem(self, rhs: Int) -> Option<Int> {
        if rhs.0 == 0 {
            return None;
        }
        Some(Int(self.0.wrapping_rem(rhs.0)))
    }

    /// Returns `-self`, or `None` for the smallest value, whose negation is
    /// out of range.
    #[inline]
    pub const fn checked_neg(self) -> Option<Int> {
        match self.0.checked_neg() {
            Some(v) => Some(Int(v)),
            None => None,
        }
    }

    /// Returns `-self` wrapped to 128 bits, and whether it was out of
    /// range.
    #[inline]
    pub const fn overflowing_neg(self) -> (Int, bool) {
        let (v, o) = self.0.overflowing_neg();
        (Int(v), o)
    }

    /// Returns `-self` wrapped to 128 bits, which leaves the smallest value
    /// as it is.
    #[inline]
    pub const fn wrapping_neg(self) -> Int {
        Int(self.0.wrapping_neg())
    }

    /// Returns the absolute value, or `None` for the smallest value, whose
    /// absolute value is out of range. See also
    /// [`unsigned_abs`](Int::unsigned_abs).
    #[inline]
    pub const fn checked_abs(self) -> Option<Int> {
        match self.0.checked_abs() {
            Some(v) => Some(Int(v)),
            None => None,
        }
    }

    /// Returns `self` to the power `exp`, or `None` if that is out of
    /// range. Anything to the power zero is one.
    #[inline]
    pub const fn checked_pow(self, exp: u32) -> Option<Int> {
        match self.0.checked_pow(exp) {
            Some(v) => Some(Int(v)),
            None => None,
        }
    }

    /// Returns `self` to the power `exp` wrapped to 128 bits, and whether
    /// it was out of range.
    #[inline]
    pub const fn overflowing_pow(self, exp: u32) -> (Int, bool) {
        let (v, o) = self.0.overflowing_pow(exp);
        (Int(v), o)
    }

    /// Returns the sum of `vals`, or `None` if the running total went out
    /// of range at any point. The sum of nothing is zero.
    ///
    /// ```
    /// use numeric::i128::Int;
    /// let vals = [Int::ONE, Int::ONE, Int::ONE];
    /// assert_eq!(Int::checked_sum(vals), Some(Int::from(3)));
    /// assert_eq!(Int::checked_sum([Int::MAX, Int::ONE, Int::from(-1)]), None);
    /// ```
    #[inline]
    pub fn checked_sum<I: IntoIterator<Item = Int>>(vals: I) -> Option<Int> {
        vals.into_iter().try_fold(Int::ZERO, Int::checked_add)
    }

    /// Returns the sum of `vals` wrapped to 128 bits, and whether the
    /// running total went out of range at any point.
    #[inline]
    pub fn overflowing_sum<I: IntoIterator<Item = Int>>(vals: I) -> (Int, bool) {
        vals.into_iter()
            .fold((Int::ZERO, false), |(total, over), v| {
                let (total, o) = total.overflowing_add(v);
                (total, over | o)
            })
    }

    /// Returns the value shifted left by `n` bits. Bits shifted out at the
    /// top are lost, and a shift of 128 or more gives zero. The `<<`
    /// operator does the same.
    #[inline]
    pub const fn unbounded_shl(self, n: u32) -> Int {
        Int(self.0.unbounded_shl(n))
    }

    /// Returns the value shifted right by `n` bits, keeping its sign: the
    /// value divided by two to the power `n` and rounded down. A shift of
    /// 128 or more gives zero, or −1 for a negative value. The `>>`
    /// operator does the same.
    ///
    /// ```
    /// use numeric::i128::Int;
    /// assert_eq!(Int::from(-17) >> 2, Int::from(-5));
    /// ```
    #[inline]
    pub const fn unbounded_shr(self, n: u32) -> Int {
        Int(self.0.unbounded_shr(n))
    }

    /// Returns bit `i` of the value in two's complement, counting the least
    /// significant as bit 0. A bit above the top is clear.
    #[inline]
    pub const fn bit(self, i: u32) -> bool {
        i < BITS && self.0 >> i & 1 != 0
    }

    /// Returns the number of bits needed to write the absolute value, which
    /// is 0 for zero.
    #[inline]
    pub const fn bit_len(self) -> u32 {
        BITS - self.0.unsigned_abs().leading_zeros()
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

    /// Returns −1 if the value is negative, 0 if it is zero and 1
    /// otherwise.
    #[inline]
    pub const fn signum(self) -> i32 {
        self.0.signum() as i32
    }

    /// Reports whether the value is below zero.
    #[inline]
    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    /// Reports whether the value is above zero.
    #[inline]
    pub const fn is_positive(self) -> bool {
        self.0 > 0
    }

    /// Writes the absolute value in hexadecimal after the sign, with the
    /// flags of `f`.
    fn fmt_hex(self, f: &mut fmt::Formatter<'_>, upper: bool) -> fmt::Result {
        let table: &[u8; 16] = if upper {
            b"0123456789ABCDEF"
        } else {
            b"0123456789abcdef"
        };
        let mut buf = [0u8; 32];
        let mut at = buf.len();
        let mut m = self.0.unsigned_abs();
        loop {
            at -= 1;
            buf[at] = table[(m & 15) as usize];
            m >>= 4;
            if m == 0 {
                break;
            }
        }
        // The digits are ASCII, so this cannot fail.
        let digits = core::str::from_utf8(&buf[at..]).map_err(|_| fmt::Error)?;
        f.pad_integral(self.0 >= 0, "0x", digits)
    }
}

/// Returns the value of the given magnitude, negative if `neg`, if it is in
/// range.
const fn signed(m: u128, neg: bool) -> Result<Int, Error> {
    const TOP: u128 = 1 << 127;
    if m < TOP {
        let v = m as i128;
        Ok(Int(if neg { -v } else { v }))
    } else if neg && m == TOP {
        Ok(Int::MIN)
    } else {
        Err(Error::IntegerOutOfRange)
    }
}

impl_int_ops!(Int);
impl_int_from!(Int, i128, i8, i16, i32, i64, i128, u8, u16, u32, u64);
impl_int_try_from!(Int, i128, u128);
impl_int_try_into!(Int, i8, i16, i32, i64, u8, u16, u32, u64, u128);

impl core::ops::Neg for Int {
    type Output = Int;
    /// Panics for the smallest value, whose negation is out of range.
    #[inline]
    #[track_caller]
    fn neg(self) -> Int {
        match self.checked_neg() {
            Some(v) => v,
            None => panic!("attempt to negate with overflow"),
        }
    }
}

impl From<Int> for i128 {
    #[inline]
    fn from(v: Int) -> i128 {
        v.0
    }
}

impl TryFrom<UInt> for Int {
    type Error = Error;
    /// Fails for a value above the signed range. [`UInt::cast_signed`]
    /// gives the same bits read as signed instead.
    #[inline]
    fn try_from(v: UInt) -> Result<Int, Error> {
        Int::try_from(v.get())
    }
}

impl TryFrom<&[u8]> for Int {
    type Error = Error;
    /// Reads the binary encoding: exactly 16 bytes in two's complement,
    /// most significant first. Any other length is
    /// [`Error::InvalidBinary`].
    #[inline]
    fn try_from(bytes: &[u8]) -> Result<Int, Error> {
        match <[u8; BYTES]>::try_from(bytes) {
            Ok(b) => Ok(Int::from_be_bytes(b)),
            Err(_) => Err(Error::InvalidBinary),
        }
    }
}

impl From<[u8; BYTES]> for Int {
    #[inline]
    fn from(bytes: [u8; BYTES]) -> Int {
        Int::from_be_bytes(bytes)
    }
}

impl From<Int> for [u8; BYTES] {
    #[inline]
    fn from(v: Int) -> [u8; BYTES] {
        v.to_be_bytes()
    }
}

impl FromStr for Int {
    type Err = Error;
    /// See [`Int::from_ascii`].
    #[inline]
    fn from_str(s: &str) -> Result<Int, Error> {
        Int::from_ascii(s.as_bytes())
    }
}

impl fmt::Display for Int {
    /// Writes the value in decimal. The sign, width, fill and zero-padding
    /// flags apply as they do to the native integers.
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl fmt::Debug for Int {
    /// Writes what `Display` does, as the native integers do.
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl fmt::LowerHex for Int {
    /// Writes the absolute value in hexadecimal after the sign, so that −255
    /// is `-ff`. The native integers write a negative value in two's
    /// complement instead; `x.cast_unsigned()` formats that way.
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fmt_hex(f, false)
    }
}

impl fmt::UpperHex for Int {
    /// Writes the absolute value in hexadecimal after the sign. See the
    /// `LowerHex` implementation.
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fmt_hex(f, true)
    }
}
