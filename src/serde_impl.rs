//! `Serialize` and `Deserialize` for the types of this crate.
//!
//! A readable format such as JSON carries the decimal text, as a string: a
//! JSON number would be read as a float by most decoders and lose digits.
//! Reading accepts a string or a bare number. Any other format carries the
//! fixed-size binary form.
//!
//! # Bare numbers
//!
//! A decoder hands over a bare number as a 64-bit integer or as a float. An
//! integer is exact. A float is not: by the time it arrives, digits the text
//! had may be gone. A decimal type therefore reads a float only if its
//! shortest decimal has at most 15 significant digits, the number a float
//! carries exactly, and refuses any other rather than guess. A number
//! written with more digits than that must be a string, or be read with
//! `serde_json`'s `arbitrary_precision` feature, under which every bare
//! number is read from its text, exactly.

use core::fmt;
use core::marker::PhantomData;
use core::str::FromStr;

use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};

/// The key serde_json gives a number under its `arbitrary_precision`
/// feature, whose value is the digits as written.
const JSON_NUMBER_TOKEN: &str = "$serde_json::private::Number";

/// A map key that must be [`JSON_NUMBER_TOKEN`].
struct NumberToken;

impl<'de> Deserialize<'de> for NumberToken {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TokenVisitor;

        impl Visitor<'_> for TokenVisitor {
            type Value = NumberToken;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a number")
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<NumberToken, E> {
                if v == JSON_NUMBER_TOKEN {
                    Ok(NumberToken)
                } else {
                    Err(E::invalid_type(de::Unexpected::Map, &self))
                }
            }
        }

        deserializer.deserialize_str(TokenVisitor)
    }
}

/// A value read from its decimal text, without keeping the text.
struct FromText<T>(T);

impl<'de, T: FromStr<Err = crate::Error>> Deserialize<'de> for FromText<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TextVisitor<T>(PhantomData<T>);

        impl<T: FromStr<Err = crate::Error>> Visitor<'_> for TextVisitor<T> {
            type Value = FromText<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a number")
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<FromText<T>, E> {
                v.parse().map(FromText).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(TextVisitor(PhantomData))
    }
}

macro_rules! impl_serde_int {
    ($ty:ty, $expecting:literal) => {
        impl Serialize for $ty {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                if serializer.is_human_readable() {
                    serializer.collect_str(self)
                } else {
                    serializer.serialize_bytes(&self.to_be_bytes())
                }
            }
        }

        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct IntVisitor;

                impl<'de> Visitor<'de> for IntVisitor {
                    type Value = $ty;

                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str($expecting)
                    }

                    fn visit_str<E: de::Error>(self, v: &str) -> Result<$ty, E> {
                        v.parse().map_err(E::custom)
                    }

                    fn visit_u64<E: de::Error>(self, v: u64) -> Result<$ty, E> {
                        <$ty>::try_from(v).map_err(|_| E::custom(crate::Error::IntegerOutOfRange))
                    }

                    fn visit_i64<E: de::Error>(self, v: i64) -> Result<$ty, E> {
                        <$ty>::try_from(v).map_err(|_| E::custom(crate::Error::IntegerOutOfRange))
                    }

                    fn visit_u128<E: de::Error>(self, v: u128) -> Result<$ty, E> {
                        <$ty>::try_from(v).map_err(|_| E::custom(crate::Error::IntegerOutOfRange))
                    }

                    fn visit_i128<E: de::Error>(self, v: i128) -> Result<$ty, E> {
                        <$ty>::try_from(v).map_err(|_| E::custom(crate::Error::IntegerOutOfRange))
                    }

                    fn visit_bytes<E: de::Error>(self, v: &[u8]) -> Result<$ty, E> {
                        <$ty>::try_from(v).map_err(E::custom)
                    }

                    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<$ty, A::Error> {
                        // A number of any length, from serde_json with its
                        // arbitrary_precision feature.
                        match map.next_key::<NumberToken>()? {
                            Some(NumberToken) => Ok(map.next_value::<FromText<$ty>>()?.0),
                            None => Err(de::Error::invalid_type(de::Unexpected::Map, &self)),
                        }
                    }
                }

                if deserializer.is_human_readable() {
                    deserializer.deserialize_any(IntVisitor)
                } else {
                    deserializer.deserialize_bytes(IntVisitor)
                }
            }
        }
    };
}

impl_serde_int!(
    crate::i128::Int,
    "a signed 128-bit integer, as a decimal string or a number"
);
impl_serde_int!(
    crate::u128::UInt,
    "an unsigned 128-bit integer, as a decimal string or a number"
);
impl_serde_int!(
    crate::i256::Int,
    "a signed 256-bit integer, as a decimal string or a number"
);
impl_serde_int!(
    crate::u256::UInt,
    "an unsigned 256-bit integer, as a decimal string or a number"
);

/// The most significant digits a float carries exactly.
const FLOAT_DIGITS: usize = 15;

macro_rules! impl_serde_dec {
    ($ty:ty, $expecting:literal) => {
        impl Serialize for $ty {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                if serializer.is_human_readable() {
                    serializer.collect_str(self)
                } else {
                    serializer.serialize_bytes(&self.to_be_bytes())
                }
            }
        }

        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct DecVisitor;

                impl<'de> Visitor<'de> for DecVisitor {
                    type Value = $ty;

                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str($expecting)
                    }

                    fn visit_str<E: de::Error>(self, v: &str) -> Result<$ty, E> {
                        v.parse().map_err(E::custom)
                    }

                    fn visit_u64<E: de::Error>(self, v: u64) -> Result<$ty, E> {
                        Ok(<$ty>::from(v))
                    }

                    fn visit_i64<E: de::Error>(self, v: i64) -> Result<$ty, E> {
                        Ok(<$ty>::from(v))
                    }

                    fn visit_u128<E: de::Error>(self, v: u128) -> Result<$ty, E> {
                        Ok(<$ty>::from(v))
                    }

                    fn visit_i128<E: de::Error>(self, v: i128) -> Result<$ty, E> {
                        Ok(<$ty>::from(v))
                    }

                    fn visit_f64<E: de::Error>(self, v: f64) -> Result<$ty, E> {
                        if v.is_finite() && crate::dec::text::float_digits(v) > FLOAT_DIGITS {
                            return Err(E::custom(format_args!(
                                "the float {v:e} may have lost digits: write the number as a string"
                            )));
                        }
                        Ok(<$ty>::from_f64(v))
                    }

                    fn visit_bytes<E: de::Error>(self, v: &[u8]) -> Result<$ty, E> {
                        <$ty>::try_from(v).map_err(E::custom)
                    }

                    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<$ty, A::Error> {
                        // A number of any length, from serde_json with its
                        // arbitrary_precision feature.
                        match map.next_key::<NumberToken>()? {
                            Some(NumberToken) => Ok(map.next_value::<FromText<$ty>>()?.0),
                            None => Err(de::Error::invalid_type(de::Unexpected::Map, &self)),
                        }
                    }
                }

                if deserializer.is_human_readable() {
                    deserializer.deserialize_any(DecVisitor)
                } else {
                    deserializer.deserialize_bytes(DecVisitor)
                }
            }
        }
    };
}

impl_serde_dec!(
    crate::n128::Numeric,
    "a decimal number, as a string or a number"
);
impl_serde_dec!(
    crate::n192::Numeric,
    "a decimal number, as a string or a number"
);
impl_serde_dec!(
    crate::n256::Numeric,
    "a decimal number, as a string or a number"
);
impl_serde_dec!(
    crate::n384::Numeric,
    "a decimal number, as a string or a number"
);
impl_serde_dec!(
    crate::n512::Numeric,
    "a decimal number, as a string or a number"
);
