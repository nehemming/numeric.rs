//! The decimal messages. Each holds its number in the bytes the type's own
//! `to_be_bytes` writes.
//!
//! The messages of the three narrower decimals have one shape on the wire,
//! so a field may be changed from a narrower type to a wider one without
//! breaking old writers: a reader accepts the bytes of the other two and
//! converts the value.
//!
//! [`N384`](super::N384) and [`N512`](super::N512) are not widenings of
//! those. Each reads its own bytes and no others.

use crate::{Error, N128, N192, N256, N384, N512};

macro_rules! decimal_message {
    ($msg:ident, $ty:ty, $other_a:ty, $other_b:ty, $reads:literal) => {
        impl super::$msg {
            /// Makes the message hold `v`, reusing the bytes it already has.
            /// Once the message has held a value this does not allocate.
            pub fn set(&mut self, v: $ty) {
                self.value.clear();
                self.value.extend_from_slice(&v.to_be_bytes());
            }
        }

        impl From<$ty> for super::$msg {
            fn from(v: $ty) -> Self {
                Self {
                    value: v.to_be_bytes().to_vec(),
                }
            }
        }

        impl TryFrom<&super::$msg> for $ty {
            type Error = Error;

            /// Returns the value the message holds. An empty value is zero.
            ///
            #[doc = $reads]
            /// A value of any other length, or with a field out of range,
            /// is [`Error::InvalidBinary`].
            fn try_from(msg: &super::$msg) -> Result<$ty, Error> {
                let b = msg.value.as_slice();
                match b.len() {
                    0 => Ok(<$ty>::ZERO),
                    <$other_a>::BYTES => <$other_a>::try_from(b).map(<$ty>::from),
                    <$other_b>::BYTES => <$other_b>::try_from(b).map(<$ty>::from),
                    _ => <$ty>::try_from(b),
                }
            }
        }

        impl TryFrom<super::$msg> for $ty {
            type Error = Error;
            fn try_from(msg: super::$msg) -> Result<$ty, Error> {
                <$ty>::try_from(&msg)
            }
        }
    };
}

decimal_message!(
    N128,
    N128,
    N192,
    N256,
    "A value of 24 or 32 bytes is read as the wider decimal and narrowed: a \
     whole part of more than 18 digits becomes an overflow, and decimals past \
     the 18th are cut off and the value marked inexact."
);
decimal_message!(
    N192,
    N192,
    N128,
    N256,
    "A value of 16 bytes is read as the 18.18 decimal, which always fits. A \
     value of 32 bytes is read as the 36.36 decimal and narrowed: a whole \
     part of more than 18 digits becomes an overflow."
);
decimal_message!(
    N256,
    N256,
    N128,
    N192,
    "A value of 16 or 24 bytes is read as the narrower decimal, which always \
     fits."
);

macro_rules! wide_message {
    ($msg:ident, $ty:ty) => {
        impl super::$msg {
            /// Makes the message hold `v`, reusing the bytes it already has.
            /// Once the message has held a value this does not allocate.
            pub fn set(&mut self, v: $ty) {
                self.value.clear();
                self.value.extend_from_slice(&v.to_be_bytes());
            }
        }

        impl From<$ty> for super::$msg {
            fn from(v: $ty) -> Self {
                Self {
                    value: v.to_be_bytes().to_vec(),
                }
            }
        }

        impl TryFrom<&super::$msg> for $ty {
            type Error = Error;

            /// Returns the value the message holds. An empty value is zero.
            ///
            /// A value of any other length than the type's own, the lengths
            /// of the other decimals included, or with a field out of range,
            /// is [`Error::InvalidBinary`].
            fn try_from(msg: &super::$msg) -> Result<$ty, Error> {
                let b = msg.value.as_slice();
                if b.is_empty() {
                    return Ok(<$ty>::ZERO);
                }
                <$ty>::try_from(b)
            }
        }

        impl TryFrom<super::$msg> for $ty {
            type Error = Error;
            fn try_from(msg: super::$msg) -> Result<$ty, Error> {
                <$ty>::try_from(&msg)
            }
        }
    };
}

wide_message!(N384, N384);
wide_message!(N512, N512);
