//! `google.type.Decimal`, Google's message for a decimal number: the number
//! as text in one string field.
//!
//! The messages of this crate hold a value in its own bytes, marks
//! included, and only this crate and the Go module read them. A `Decimal`
//! is read by anything that knows Google's common types, and holds ordinary
//! numbers only.

use super::Decimal;
use crate::{Error, I128, I256, N128, N192, N256, N384, N512, U128, U256};

macro_rules! google_decimal {
    ($($ty:ty),*) => {$(
        impl TryFrom<$ty> for Decimal {
            type Error = Error;

            /// Returns a message holding `v` as plain decimal text, such as
            /// `-1234.5`.
            ///
            /// A `Decimal` has no way to say NaN, overflow or inexact, so
            /// such a value is [`Error::NotExact`].
            fn try_from(v: $ty) -> Result<Decimal, Error> {
                if !v.is_exact() {
                    return Err(Error::NotExact);
                }
                Ok(Decimal {
                    value: v.to_string(),
                })
            }
        }

        impl TryFrom<&Decimal> for $ty {
            type Error = Error;

            /// Returns the value of the message. An empty value is zero, as
            /// `google.type.Decimal` specifies.
            ///
            /// The text is read as
            #[doc = concat!("[`from_str_exact`](", stringify!($ty), "::from_str_exact)")]
            /// reads it, which accepts every form a `Decimal` allows: an
            /// optional sign, digits with an optional decimal point, and an
            /// optional exponent. Only a value the type holds exactly is
            /// accepted: one that is out of range, or has more decimal
            /// places than the type, is [`Error::NotExact`].
            ///
            /// To accept a value with too many decimal places and have it
            /// cut off and marked inexact, parse `msg.value` instead.
            fn try_from(msg: &Decimal) -> Result<$ty, Error> {
                if msg.value.is_empty() {
                    return Ok(<$ty>::ZERO);
                }
                <$ty>::from_str_exact(&msg.value)
            }
        }

        impl TryFrom<Decimal> for $ty {
            type Error = Error;
            fn try_from(msg: Decimal) -> Result<$ty, Error> {
                <$ty>::try_from(&msg)
            }
        }
    )*};
}

google_decimal!(N128, N192, N256, N384, N512);

macro_rules! google_integer {
    ($($ty:ty),*) => {$(
        impl From<$ty> for Decimal {
            /// Returns a message holding `v` in decimal.
            fn from(v: $ty) -> Decimal {
                Decimal {
                    value: v.to_string(),
                }
            }
        }

        impl TryFrom<&Decimal> for $ty {
            type Error = Error;

            /// Returns the value of the message. An empty value is zero, as
            /// `google.type.Decimal` specifies.
            ///
            /// The text must be a whole number written in digits, after an
            /// optional sign. A `Decimal` may also carry a decimal point or
            /// an exponent; text with either is refused as
            /// [`Error::InvalidCharacter`], and not read as the whole number
            /// it may stand for. A number that does not fit is
            /// [`Error::IntegerOutOfRange`].
            fn try_from(msg: &Decimal) -> Result<$ty, Error> {
                if msg.value.is_empty() {
                    return Ok(<$ty>::ZERO);
                }
                msg.value.parse()
            }
        }

        impl TryFrom<Decimal> for $ty {
            type Error = Error;
            fn try_from(msg: Decimal) -> Result<$ty, Error> {
                <$ty>::try_from(&msg)
            }
        }
    )*};
}

google_integer!(I128, U128, I256, U256);
