#![doc = include_str!("../docs/i256.md")]

use core::cmp::Ordering;
use core::fmt;
use core::str::FromStr;

use crate::Error;
use crate::macros::impl_int_ops;
use crate::text;
use crate::u256::{UInt, fmt_decimal, fmt_hex};
use crate::wide::Wide;

/// Size of the value in bytes.
pub const BYTES: usize = 32;

/// Size of the value in bits.
pub const BITS: u32 = 256;

/// A signed 256-bit integer.
///
/// The default value is zero. A value is plain data: `Copy`, comparable,
/// hashable and sortable. No operation allocates.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Int(pub(crate) Wide);

impl Int {
    /// Zero, which is also the default value.
    pub const ZERO: Int = Int(Wide::ZERO);
    /// One.
    pub const ONE: Int = Int(Wide::ONE);
    /// The smallest value: −2<sup>255</sup>.
    pub const MIN: Int = Int(Wide::TOP);
    /// The largest value: 2<sup>255</sup> − 1.
    pub const MAX: Int = Int(Wide::TOP.not());
    /// Size of the value in bits.
    pub const BITS: u32 = BITS;
    /// Size of the value in bytes.
    pub const BYTES: usize = BYTES;

    /// The absolute value as 256 unsigned bits, which holds that of `MIN`.
    #[inline]
    const fn magnitude(self) -> Wide {
        if self.0.top_bit() {
            self.0.wrapping_neg()
        } else {
            self.0
        }
    }

    /// The value with the given sign and magnitude, or `None` if it is out
    /// of range.
    #[inline]
    pub(crate) const fn signed(m: Wide, neg: bool) -> Option<Int> {
        if !m.top_bit() {
            Some(Int(if neg { m.wrapping_neg() } else { m }))
        } else if neg && m.eq(Wide::TOP) {
            Some(Int::MIN)
        } else {
            None
        }
    }

    /// The whole part of `f`, cut toward zero, or `None` if `f` is NaN or
    /// its whole part is out of range.
    ///
    /// ```
    /// use numeric::i256::Int;
    /// assert_eq!(Int::from_f64(-2.5), Some(Int::from(-2)));
    /// assert_eq!(Int::from_f64(f64::NAN), None);
    /// ```
    #[inline]
    pub fn from_f64(f: f64) -> Option<Int> {
        let m = UInt::from_f64(f.abs())?;
        Int::signed(m.0, f < 0.0)
    }

    /// The nearest `f64`. A value half way between two goes to the even
    /// one, as a cast of a native integer does.
    #[inline]
    pub fn to_f64(self) -> f64 {
        let m = self.magnitude().to_f64();
        if self.is_negative() { -m } else { m }
    }

    /// Reads a decimal integer from ASCII bytes: digits, after an optional
    /// `+` or `-`.
    ///
    /// This is what [`str::parse`] calls. Whitespace, a fraction, an
    /// exponent or a prefix such as `0x` is an error.
    ///
    /// ```
    /// use numeric::{Error, i256::Int};
    /// assert_eq!(Int::from_ascii(b"-0042"), Ok(Int::from(-42)));
    /// assert_eq!(Int::from_ascii(b"--1"), Err(Error::InvalidCharacter));
    /// assert_eq!(Int::from_ascii(b"-"), Err(Error::NoDigitsInInput));
    /// ```
    pub const fn from_ascii(src: &[u8]) -> Result<Int, Error> {
        let (neg, digits) = text::split_sign(src);
        match Wide::parse(digits) {
            Ok(m) => match Int::signed(m, neg) {
                Some(v) => Ok(v),
                None => Err(Error::IntegerOutOfRange),
            },
            Err(e) => Err(e),
        }
    }

    /// The binary form: 32 bytes of two's complement, most significant
    /// first.
    #[inline]
    pub const fn to_be_bytes(self) -> [u8; BYTES] {
        self.0.to_be_bytes()
    }

    /// The value with the given binary form. Every 32 bytes are a value.
    #[inline]
    pub const fn from_be_bytes(bytes: [u8; BYTES]) -> Int {
        Int(Wide::from_be_bytes(bytes))
    }

    /// The same bits as an unsigned integer: a negative value becomes
    /// 2<sup>256</sup> plus itself.
    #[inline]
    pub const fn cast_unsigned(self) -> UInt {
        UInt(self.0)
    }

    /// The absolute value as an unsigned integer, which holds that of
    /// `MIN`.
    #[inline]
    pub const fn unsigned_abs(self) -> UInt {
        UInt(self.magnitude())
    }

    /// `self + rhs`, or `None` if it is out of range.
    #[inline]
    pub const fn checked_add(self, rhs: Int) -> Option<Int> {
        match self.overflowing_add(rhs) {
            (v, false) => Some(v),
            _ => None,
        }
    }

    /// `self + rhs` wrapped to 256 bits, and whether it was out of range.
    #[inline]
    pub const fn overflowing_add(self, rhs: Int) -> (Int, bool) {
        let (v, _) = self.0.overflowing_add(rhs.0);
        // Two of the same sign whose sum has the other.
        let over = self.0.top_bit() == rhs.0.top_bit() && v.top_bit() != self.0.top_bit();
        (Int(v), over)
    }

    /// `self + rhs` wrapped to 256 bits.
    #[inline]
    pub const fn wrapping_add(self, rhs: Int) -> Int {
        Int(self.0.overflowing_add(rhs.0).0)
    }

    /// `self - rhs`, or `None` if it is out of range.
    #[inline]
    pub const fn checked_sub(self, rhs: Int) -> Option<Int> {
        match self.overflowing_sub(rhs) {
            (v, false) => Some(v),
            _ => None,
        }
    }

    /// `self - rhs` wrapped to 256 bits, and whether it was out of range.
    #[inline]
    pub const fn overflowing_sub(self, rhs: Int) -> (Int, bool) {
        let (v, _) = self.0.overflowing_sub(rhs.0);
        // Two of different signs whose difference has the sign of `rhs`.
        let over = self.0.top_bit() != rhs.0.top_bit() && v.top_bit() != self.0.top_bit();
        (Int(v), over)
    }

    /// `self - rhs` wrapped to 256 bits.
    #[inline]
    pub const fn wrapping_sub(self, rhs: Int) -> Int {
        Int(self.0.overflowing_sub(rhs.0).0)
    }

    /// `self * rhs`, or `None` if it is out of range.
    #[inline]
    pub const fn checked_mul(self, rhs: Int) -> Option<Int> {
        match self.overflowing_mul(rhs) {
            (v, false) => Some(v),
            _ => None,
        }
    }

    /// `self * rhs` wrapped to 256 bits, and whether it was out of range.
    #[inline]
    pub const fn overflowing_mul(self, rhs: Int) -> (Int, bool) {
        let neg = self.0.top_bit() != rhs.0.top_bit();
        let (m, over) = self.magnitude().overflowing_mul(rhs.magnitude());
        Int::wrapped(m, neg, over)
    }

    /// The value of a sign and the low 256 bits of a magnitude, wrapped,
    /// and whether the true value is out of range. `over` says the
    /// magnitude itself did not fit.
    #[inline]
    const fn wrapped(m: Wide, neg: bool, over: bool) -> (Int, bool) {
        let v = Int(if neg { m.wrapping_neg() } else { m });
        // In range if the magnitude leaves the sign bit clear, or is that
        // of `MIN`.
        let fits = !m.top_bit() || (neg && m.eq(Wide::TOP));
        (v, over || !fits)
    }

    /// `self * rhs` wrapped to 256 bits.
    #[inline]
    pub const fn wrapping_mul(self, rhs: Int) -> Int {
        Int(self.0.overflowing_mul(rhs.0).0)
    }

    /// The quotient, cut toward zero, and the remainder, which has the sign
    /// of `self`. `None` if `rhs` is zero or the quotient is out of range,
    /// which it is only for `MIN / -1`.
    ///
    /// ```
    /// use numeric::i256::Int;
    /// let (q, r) = Int::from(-7).checked_div_rem(Int::from(2)).unwrap();
    /// assert_eq!((q, r), (Int::from(-3), Int::from(-1)));
    /// ```
    #[inline]
    pub const fn checked_div_rem(self, rhs: Int) -> Option<(Int, Int)> {
        if rhs.0.is_zero() {
            return None;
        }
        let (q, r) = self.magnitude().div_rem(rhs.magnitude());
        let neg = self.0.top_bit();
        match Int::signed(q, neg != rhs.0.top_bit()) {
            // The remainder is below the divisor, so it is always in range.
            Some(q) => Some((q, Int(if neg { r.wrapping_neg() } else { r }))),
            None => None,
        }
    }

    /// `self / rhs`, cut toward zero, or `None` if `rhs` is zero or the
    /// quotient is out of range.
    #[inline]
    pub const fn checked_div(self, rhs: Int) -> Option<Int> {
        match self.checked_div_rem(rhs) {
            Some((q, _)) => Some(q),
            None => None,
        }
    }

    /// `self % rhs`, with the sign of `self`, or `None` if `rhs` is zero.
    ///
    /// `MIN % -1` is zero, where the native integers give `None`: the
    /// remainder is in range even though the quotient is not.
    #[inline]
    pub const fn checked_rem(self, rhs: Int) -> Option<Int> {
        if rhs.0.is_zero() {
            return None;
        }
        let (_, r) = self.magnitude().div_rem(rhs.magnitude());
        Some(Int(if self.0.top_bit() {
            r.wrapping_neg()
        } else {
            r
        }))
    }

    /// `-self`, or `None` for `MIN`.
    #[inline]
    pub const fn checked_neg(self) -> Option<Int> {
        Int::signed(self.magnitude(), !self.0.top_bit())
    }

    /// `-self` wrapped to 256 bits, and whether it was out of range.
    #[inline]
    pub const fn overflowing_neg(self) -> (Int, bool) {
        (Int(self.0.wrapping_neg()), self.0.eq(Wide::TOP))
    }

    /// `-self` wrapped to 256 bits: `MIN` gives itself.
    #[inline]
    pub const fn wrapping_neg(self) -> Int {
        Int(self.0.wrapping_neg())
    }

    /// The absolute value, or `None` for `MIN`.
    #[inline]
    pub const fn checked_abs(self) -> Option<Int> {
        Int::signed(self.magnitude(), false)
    }

    /// `self` to the power `exp`, or `None` if it is out of range.
    #[inline]
    pub const fn checked_pow(self, exp: u32) -> Option<Int> {
        match self.overflowing_pow(exp) {
            (v, false) => Some(v),
            _ => None,
        }
    }

    /// `self` to the power `exp` wrapped to 256 bits, and whether it was
    /// out of range.
    pub const fn overflowing_pow(self, exp: u32) -> (Int, bool) {
        let (m, over) = UInt(self.magnitude()).overflowing_pow(exp);
        Int::wrapped(m.0, self.0.top_bit() && exp & 1 == 1, over)
    }

    /// The sum of `vals`, or `None` if a running total is out of range.
    #[inline]
    pub fn checked_sum<I: IntoIterator<Item = Int>>(vals: I) -> Option<Int> {
        vals.into_iter().try_fold(Int::ZERO, Int::checked_add)
    }

    /// The sum of `vals` wrapped to 256 bits, and whether any running total
    /// was out of range.
    #[inline]
    pub fn overflowing_sum<I: IntoIterator<Item = Int>>(vals: I) -> (Int, bool) {
        vals.into_iter()
            .fold((Int::ZERO, false), |(total, over), v| {
                let (total, o) = total.overflowing_add(v);
                (total, over | o)
            })
    }

    /// `self << n`. A count of 256 or more shifts every bit out and gives
    /// zero.
    #[inline]
    pub const fn unbounded_shl(self, n: u32) -> Int {
        Int(self.0.unbounded_shl(n))
    }

    /// `self >> n`, keeping the sign: the value divided by two to the power
    /// `n` and rounded down. A count of 256 or more gives zero, or −1 for a
    /// negative value.
    #[inline]
    pub const fn unbounded_shr(self, n: u32) -> Int {
        Int(self.0.signed_shr(n))
    }

    /// Whether bit `i` of the two's complement form is set, counting from
    /// the least significant as bit zero. Bits at 256 and above are not
    /// set.
    #[inline]
    pub const fn bit(self, i: u32) -> bool {
        self.0.bit(i)
    }

    /// The number of bits needed to write the absolute value: zero for
    /// zero.
    #[inline]
    pub const fn bit_len(self) -> u32 {
        BITS - self.magnitude().leading_zeros()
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

    /// −1, 0 or 1, as the value is negative, zero or positive.
    #[inline]
    pub const fn signum(self) -> i32 {
        if self.0.top_bit() {
            -1
        } else {
            !self.0.is_zero() as i32
        }
    }

    /// Whether the value is below zero.
    #[inline]
    pub const fn is_negative(self) -> bool {
        self.0.top_bit()
    }

    /// Whether the value is above zero.
    #[inline]
    pub const fn is_positive(self) -> bool {
        !self.0.top_bit() && !self.0.is_zero()
    }
}

impl_int_ops!(Int);

impl PartialOrd for Int {
    #[inline]
    fn partial_cmp(&self, other: &Int) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Int {
    #[inline]
    fn cmp(&self, other: &Int) -> Ordering {
        // The high half carries the sign, so it compares as a signed
        // number; the low half is plain bits.
        (self.0.hi() as i128, self.0.lo()).cmp(&(other.0.hi() as i128, other.0.lo()))
    }
}

impl core::ops::Neg for Int {
    type Output = Int;
    /// Panics for `MIN`, in every build profile.
    #[inline]
    #[track_caller]
    fn neg(self) -> Int {
        match self.checked_neg() {
            Some(v) => v,
            None => panic!("attempt to negate with overflow"),
        }
    }
}

macro_rules! from_native {
    ($($from:ty),+) => {
        $(
            impl From<$from> for Int {
                #[inline]
                fn from(v: $from) -> Int {
                    let v = v as i128;
                    Int(Wide::from_halves(if v < 0 { u128::MAX } else { 0 }, v as u128))
                }
            }
        )+
    };
}

macro_rules! try_into_native {
    ($($to:ty),+) => {
        $(
            impl TryFrom<Int> for $to {
                type Error = Error;
                #[inline]
                fn try_from(v: Int) -> Result<$to, Error> {
                    match v.as_i128() {
                        Some(v) => <$to>::try_from(v).map_err(|_| Error::IntegerOutOfRange),
                        None => Err(Error::IntegerOutOfRange),
                    }
                }
            }
        )+
    };
}

impl Int {
    /// The value as an `i128`, if it fits.
    #[inline]
    const fn as_i128(self) -> Option<i128> {
        let lo = self.0.lo() as i128;
        // It fits if the high half only repeats the sign of the low half.
        let fill = if lo < 0 { u128::MAX } else { 0 };
        if self.0.hi() == fill { Some(lo) } else { None }
    }
}

from_native!(i8, i16, i32, i64, i128, u8, u16, u32, u64);
try_into_native!(i8, i16, i32, i64, i128, u8, u16, u32, u64);

impl From<u128> for Int {
    #[inline]
    fn from(v: u128) -> Int {
        Int(Wide::from_halves(0, v))
    }
}

impl TryFrom<Int> for u128 {
    type Error = Error;
    #[inline]
    fn try_from(v: Int) -> Result<u128, Error> {
        if v.0.hi() == 0 {
            Ok(v.0.lo())
        } else {
            Err(Error::IntegerOutOfRange)
        }
    }
}

impl From<crate::I128> for Int {
    #[inline]
    fn from(v: crate::I128) -> Int {
        Int::from(v.get())
    }
}

impl From<crate::U128> for Int {
    #[inline]
    fn from(v: crate::U128) -> Int {
        Int::from(v.get())
    }
}

impl TryFrom<Int> for crate::I128 {
    type Error = Error;
    #[inline]
    fn try_from(v: Int) -> Result<crate::I128, Error> {
        i128::try_from(v).map(crate::I128::new)
    }
}

impl TryFrom<Int> for crate::U128 {
    type Error = Error;
    #[inline]
    fn try_from(v: Int) -> Result<crate::U128, Error> {
        u128::try_from(v).map(crate::U128::new)
    }
}

impl TryFrom<UInt> for Int {
    type Error = Error;
    /// Fails for 2<sup>255</sup> and above.
    #[inline]
    fn try_from(v: UInt) -> Result<Int, Error> {
        if v.0.top_bit() {
            Err(Error::IntegerOutOfRange)
        } else {
            Ok(Int(v.0))
        }
    }
}

impl TryFrom<&[u8]> for Int {
    type Error = Error;
    /// Reads the binary form. Anything but 32 bytes is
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
    /// Reads a decimal integer: digits, after an optional `+` or `-`.
    #[inline]
    fn from_str(s: &str) -> Result<Int, Error> {
        Int::from_ascii(s.as_bytes())
    }
}

impl fmt::Display for Int {
    /// Writes the value in decimal. The sign, width, fill and zero-padding
    /// flags apply as they do to the native integers.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt_decimal(self.magnitude(), !self.is_negative(), f)
    }
}

impl fmt::Debug for Int {
    /// Writes what `Display` does, as the native integers do.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::LowerHex for Int {
    /// Writes the absolute value in hexadecimal after the sign, so that −255
    /// is `-ff`. The native integers write a negative value in two's
    /// complement instead; `x.cast_unsigned()` formats that way.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt_hex(self.magnitude(), !self.is_negative(), f, false)
    }
}

impl fmt::UpperHex for Int {
    /// Writes the absolute value in hexadecimal after the sign. See the
    /// `LowerHex` implementation.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt_hex(self.magnitude(), !self.is_negative(), f, true)
    }
}
