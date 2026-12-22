//! Fixed-point decimals and checked wide integers, wire compatible with the
//! Go module `github.com/nehemming/numeric`.
//!
//! Each type lives in a module of its own, named by its kind and its width
//! in bits, with the same names in each module. A value written by one
//! language reads back identically in the other, across the binary form, the
//! protocol buffer messages, JSON and text.
//!
//! # Status
//!
//! Every type of the Go module is here: the five decimals and the four
//! integers.
//!
//! # Integers
//!
//! | Module | Type | Alias | Range | Bytes |
//! |---|---|---|---|--:|
//! | [`i128`](mod@i128) | [`i128::Int`] | [`I128`] | −2<sup>127</sup> to 2<sup>127</sup> − 1 | 16 |
//! | [`u128`](mod@u128) | [`u128::UInt`] | [`U128`] | 0 to 2<sup>128</sup> − 1 | 16 |
//! | [`i256`] | [`i256::Int`] | [`I256`] | −2<sup>255</sup> to 2<sup>255</sup> − 1 | 32 |
//! | [`u256`] | [`u256::UInt`] | [`U256`] | 0 to 2<sup>256</sup> − 1 | 32 |
//!
//! The integers have the methods of the native ones: `checked_`,
//! `overflowing_` and `wrapping_` arithmetic, which never panic, and
//! operators that panic when a result is out of range. The 128-bit types
//! hold a native integer. The 256-bit types hold four 64-bit words.
//!
//! ```
//! use numeric::{I256, U256};
//!
//! // Ten to the power 42, which needs more than 128 bits.
//! let supply: U256 = "1000000000000000000000000000000000000000000".parse()?;
//! let thousand = supply.checked_mul(U256::from(1000u32)).expect("in range");
//! assert_eq!(thousand.to_string(), format!("1{}", "0".repeat(45)));
//!
//! // Its square does not fit, and says so.
//! assert_eq!(supply.checked_mul(supply), None);
//! assert_eq!(U256::MAX.checked_add(U256::ONE), None);
//!
//! let debt = I256::try_from(supply)?.checked_neg().expect("in range");
//! assert_eq!(debt.to_string(), "-1000000000000000000000000000000000000000000");
//! # Ok::<(), numeric::Error>(())
//! ```
//!
//! # Decimals
//!
//! | Module | Type | Alias | Digits | Bytes |
//! |---|---|---|---|--:|
//! | [`n128`] | [`n128::Numeric`] | [`N128`] | 18 before the point, 18 after | 16 |
//! | [`n192`] | [`n192::Numeric`] | [`N192`] | 18 before the point, 36 after | 24 |
//! | [`n256`] | [`n256::Numeric`] | [`N256`], [`Numeric`] | 36 before the point, 36 after | 32 |
//! | [`n384`] | [`n384::Numeric`] | [`N384`] | 36 before the point, 72 after | 48 |
//! | [`n512`] | [`n512::Numeric`] | [`N512`] | 72 before the point, 72 after | 64 |
//!
//! [`Numeric`] is the default, as in the Go module. The modules have the
//! same names in each, so code written against one width moves to another
//! by changing an import.
//!
//! A decimal holds every multiple of its last decimal place within its
//! range, exactly. It never rounds silently and its arithmetic never
//! panics. A result that does not fit is kept, with a mark that says what
//! happened to it, and the mark is carried through everything computed from
//! it:
//!
//! | State | Text | Meaning | Test |
//! |---|---|---|---|
//! | exact | `1.5` | the true result | `is_exact` |
//! | truncated | `~0.333` | the true result cut short at the last decimal place | `is_truncated` |
//! | approximate | `~~0.999` | computed from a value that was not exact; close, with no bound | `is_approximate` |
//! | overflow | `<999…` | beyond the range; the magnitude is unknown | `has_overflow` |
//! | not a number | `NaN` | no value, as from dividing by zero | `is_nan` |
//!
//! ```
//! use numeric::{N128, Numeric, RoundMode};
//!
//! let price: Numeric = "19.99".parse()?;
//! let total = price * Numeric::from(3);
//! assert_eq!(total.to_string(), "59.97");
//! assert!(total.is_exact());
//!
//! // One third does not fit. The result is the true value cut short, and
//! // says so. Rounding it gives an exact value again.
//! let third = Numeric::ONE / Numeric::from(3);
//! assert_eq!(third.to_string(), "~0.333333333333333333333333333333333333");
//! assert_eq!(third.round(4, RoundMode::HalfEven).to_string(), "0.3333");
//! assert_eq!(format!("{third:.2}"), "0.33");
//!
//! // Text from outside the program: only a plain, exact number will do.
//! assert!(Numeric::from_str_exact("12.50").is_ok());
//! assert!(Numeric::from_str_exact("~12.5").is_err());
//!
//! // The widths convert to each other. Narrowing marks what it cuts off.
//! assert_eq!(N128::from(total).to_string(), "59.97");
//! assert_eq!(N128::from(third).to_string(), "~0.333333333333333333");
//! # Ok::<(), numeric::Error>(())
//! ```
//!
//! # Integers
//!
//! | Module | Type | Alias | Range |
//! |---|---|---|---|
//! | [`i128`](mod@i128) | [`i128::Int`] | [`I128`] | −2<sup>127</sup> to 2<sup>127</sup> − 1 |
//! | [`u128`](mod@u128) | [`u128::UInt`] | [`U128`] | 0 to 2<sup>128</sup> − 1 |
//!
//! ```
//! use numeric::I128;
//!
//! let balance: I128 = "10000000000000000000".parse()?;
//! let next = balance.checked_add(I128::from(-25)).expect("in range");
//! assert_eq!(next.to_string(), "9999999999999999975");
//!
//! // Out of range is reported, never silent.
//! assert_eq!(I128::MAX.checked_add(I128::ONE), None);
//! assert_eq!(I128::MAX.overflowing_add(I128::ONE), (I128::MIN, true));
//! # Ok::<(), numeric::Error>(())
//! ```
//!
//! # Coming from the Go module
//!
//! The types, their ranges, their text and their bytes are the same. The
//! names follow Rust's conventions and the standard library's traits, so
//! that the types work wherever a native number would.
//!
//! ## Decimals
//!
//! | Go | Rust |
//! |---|---|
//! | `n128.Numeric` … `n512.Numeric` | [`n128::Numeric`] … [`n512::Numeric`] |
//! | `numeric.N128` … `numeric.N512`, `numeric.Numeric` | [`N128`], [`N192`], [`N256`], [`N384`], [`N512`], [`Numeric`] |
//! | `FromN128`, `x.N128()`, `N256FromN192` and the rest | `From`, in both directions between any two decimal types |
//! | `Zero()`, `One(false)`, `One(true)`, `NaN()` | `ZERO`, `ONE`, `-ONE`, `NAN`; also `MAX` and `MIN`; `Default` is zero |
//! | `FromString`, `FromBytes`, `UnmarshalText` | [`str::parse`] through `FromStr`, and `from_ascii`, returning `Result` |
//! | `Parse`, `ParseBytes` | `from_str_exact`, `from_ascii_exact` |
//! | `MustFromString(s)` | `s.parse().unwrap()` |
//! | `FromInt`, `FromI128`, `FromU128` | `From`, for every native integer and for [`I128`] and [`U128`] |
//! | `ValidateIntRange`, `ValidateFloatRange` | convert, then test `has_overflow` |
//! | `FromFloat64`, `Float64` | `from_f64`, `to_f64` |
//! | `Add`, `Sub`, `Mul`, `Div`, `Mod`, `Neg` | `+`, `-`, `*`, `/`, `%`, unary `-`, and the assigning forms |
//! | `DivRem`, `Pow`, `Abs` | `div_rem`, `pow`, `abs` |
//! | `Round`, `Truncate`, `RoundSignificant` | `round`, `trunc`, `round_significant` |
//! | `Floor`, `Ceil`, `Quantize` | `floor`, `ceil`, `quantize` |
//! | `RoundTowards` … `RoundFloor` | [`RoundMode::Towards`] … [`RoundMode::Floor`] |
//! | `Precision`, `Scale` | `precision`, `scale` |
//! | `Cmp` | `Ord`: `cmp`, `<`, `==`, sorting, and use as a key |
//! | `IsEqual`, `IsLessThan` and the rest | `checked_cmp`, `None` when either is NaN |
//! | `Min`, `Max` | `min`, `max` |
//! | `Sign`, `IsZero`, `IsNegative`, `IsPositive`, `IsInteger` | `signum`, `is_zero`, `is_negative`, `is_positive`, `is_integer` |
//! | `IsNaN`, `HasOverflow`, `HasUnderflow` | `is_nan`, `has_overflow`, `has_underflow` |
//! | `IsTruncated`, `IsApproximate`, `IsExact`, `AsExact` | `is_truncated`, `is_approximate`, `is_exact`, `as_exact` |
//! | `IsUnderOverNaN` | `!x.is_exact()` |
//! | `Int()`, `Int64()` | `to_i64_saturating`, `i64::try_from(x)` |
//! | `x.I128()`, `x.U128()` returning `(v, ok)` | `I128::try_from(x)`, `U128::try_from(x)`, and the same for `i128` and `u128` |
//! | `String`, `AppendText`, `MarshalText` | `Display`: `to_string`, `write!` |
//! | `StringFixed(2)`, `AppendFixed`, `%.2f` | a precision: `format!("{x:.2}")` |
//! | `Format` with widths and flags, `%e` | the usual format flags, `LowerExp`, `UpperExp` |
//! | `Sum(vals...)`, `Avg(vals...)` | `sum`, `avg`, `Iterator::sum` |
//! | `Band`, `BandFunc` | `band`, `band_by`, and `band_in_place`, `band_in_place_by` |
//! | `AppendBinary`, `MarshalBinary` | `to_be_bytes` |
//! | `UnmarshalBinary` | `from_be_bytes`, or `TryFrom<&[u8]>` |
//! | `MarshalJSON`, `UnmarshalJSON` | `Serialize`, `Deserialize` with the `serde` feature |
//! | `nproto.NewN256`, `AsN256` and the rest | `From` and `TryFrom` on `proto::N256` and the rest, with the `proto` feature |
//! | `nproto.NewDecimalN256`, `FromDecimalN256` and the rest | `TryFrom` both ways on `proto::Decimal`, which is `google.type.Decimal` |
//!
//! These points differ in more than name.
//!
//! - **Readers return `Result`.** Go returns NaN together with an error.
//!   Here text that is not a number is an `Err`, and NaN is returned only
//!   for text that says so: `NaN`, or nothing at all. `Ok` still does not
//!   mean exact, as in Go: marks are read, and digits that do not fit set
//!   one. Use `from_str_exact` on text that is not trusted.
//! - **`==` is the total order.** `Eq`, `Ord` and `Hash` follow Go's `Cmp`,
//!   under which NaN equals itself and sorts first, and a mark makes no
//!   difference: an exact 1 equals a truncated `~1`. That is what lets a
//!   decimal be sorted and used as a key. `checked_cmp` is Go's `IsEqual`
//!   and `IsLessThan`, for which NaN compares with nothing. To tell two
//!   values apart, marks and all, compare their `to_be_bytes`.
//! - **`min` and `max` are Go's.** They return NaN if either value is NaN,
//!   and mark the result approximate where the answer is not certain. They
//!   are the methods of the type, which take the place of `Ord::min` and
//!   `Ord::max`.
//! - **The operators never panic,** unlike those of the integers. A sum
//!   beyond the range is an overflow and a division by zero is NaN, as in
//!   Go.
//! - **A precision pads with zeros.** `format!("{x:.20}")` writes twenty
//!   decimal places, where Go's `StringFixed` stops at the places the type
//!   holds. NaN and an overflow are written as their canonical text.
//!
//! ## Integers
//!
//! | Go | Rust |
//! |---|---|
//! | `i128.Int`, `u128.UInt` | [`i128::Int`], [`u128::UInt`] |
//! | `i256.Int`, `u256.UInt` | [`i256::Int`], [`u256::UInt`] |
//! | `numeric.I128`, `numeric.U128`, `numeric.I256`, `numeric.U256` | [`I128`], [`U128`], [`I256`], [`U256`] |
//! | `Zero()`, `One()`, `MinValue()`, `MaxValue()` | `ZERO`, `ONE`, `MIN`, `MAX`; `Default` is zero |
//! | `Bits`, `Size` | `BITS`, `BYTES` |
//! | `FromUint64`, `FromInt64` | `From` where every value fits, `TryFrom` where not |
//! | `i128.FromU128`, `x.U128()`, `i256.FromU256`, `x.U256()` | `TryFrom`; `cast_signed` and `cast_unsigned` for the wrapped bits |
//! | `i256.FromI128`, `u256.FromU128`, `x.I128()`, `x.U128()` | `From` to the wider type, `TryFrom` to the narrower |
//! | `FromWords`, `Words` | `from_words`, `words`, on the unsigned types |
//! | `FromBig`, `Big` | `new` and `get`, with the native `i128` and `u128`; the 256-bit types have neither, and take a native integer with `From` |
//! | `FromFloat64`, `Float64` | `from_f64` returning `Option`, `to_f64` |
//! | `FromString`, `Parse`, `UnmarshalText` | [`str::parse`], through `FromStr` |
//! | `FromBytes`, `ParseBytes` | `from_ascii` |
//! | `MustFromString(s)` | `s.parse().unwrap()`, or `new` with a literal |
//! | `x.Add(y)` returning `(sum, ok)` | `checked_add` returning `Option`, or `overflowing_add` |
//! | `WrappingAdd` | `wrapping_add` |
//! | `DivRem`, `Div`, `Mod` | `checked_div_rem`, `checked_div`, `checked_rem` |
//! | `Neg`, `Abs`, `Pow` | `checked_neg`, `checked_abs`, `checked_pow` |
//! | `Sum(vals...)` | `checked_sum`, `overflowing_sum`; `Iterator::sum` panics on overflow |
//! | `And`, `Or`, `Xor`, `Not` | `&`, `\|`, `^`, `!` |
//! | `Lsh`, `Rsh` | `<<`, `>>`, `unbounded_shl`, `unbounded_shr` |
//! | `Bit`, `BitLen`, `TrailingZeros` | `bit`, `bit_len`, `trailing_zeros` |
//! | `Cmp`, `IsEqual`, `IsLessThan`, `Min`, `Max` | `Ord` and `Eq`: `cmp`, `==`, `<`, `min`, `max` |
//! | `IsZero`, `Sign`, `IsNegative`, `IsPositive` | `is_zero`, `signum`, `is_negative`, `is_positive` |
//! | `Int64()`, `Uint64()` returning `(v, ok)` | `i64::try_from(x)`, `u64::try_from(x)` |
//! | `String`, `AppendText`, `MarshalText` | `Display`: `to_string`, `write!` |
//! | `Format` with `%x`, `%X`, widths and flags | `LowerHex`, `UpperHex`, and the usual format flags |
//! | `AppendBinary`, `MarshalBinary` | `to_be_bytes` |
//! | `UnmarshalBinary` | `from_be_bytes`, or `TryFrom<&[u8]>` |
//! | `MarshalJSON`, `UnmarshalJSON` | `Serialize`, `Deserialize` with the `serde` feature |
//! | `nproto.NewI128`, `AsI128` | `From` and `TryFrom` on `proto::I128`, with the `proto` feature; likewise `U128`, `I256` and `U256` |
//! | `nproto.NewDecimalI128`, `FromDecimalI128` and the rest | `From` and `TryFrom` on `proto::Decimal`, which is `google.type.Decimal` |
//! | `n256.FromI256(v)`, `x.I256()` | `Numeric::from(v)`, `I256::try_from(x)`; likewise every decimal and integer |
//!
//! Three points differ in more than name.
//!
//! - **The overflow flag is the other way up.** Go returns `ok`, true when
//!   the result fits. The `overflowing_` methods follow the standard library
//!   and return true when it does not. The `checked_` methods avoid the
//!   question by returning `Option`.
//! - **The operators panic.** `x + y` panics when the result is out of
//!   range, in every build profile, and `x / y` panics for a zero divisor.
//!   Use the `checked_` methods wherever the inputs are not known to be
//!   safe. The shifts never panic: `<<` and `>>` shift everything out for a
//!   count of the type's width or more.
//! - **Errors do not quote the input.** [`Error`] is a small `Copy` enum
//!   whose messages are those of the Go error constants.
//!
//! Where an operation fails, Go also returns a value: zero for a division by
//! zero, the wrapped bits otherwise. Those wrapped bits are what the
//! `overflowing_` and `wrapping_` methods return.
//!
//! # Features
//!
//! - `serde`: `Serialize` and `Deserialize`. Readable formats such as JSON
//!   carry a decimal string, which is what the Go module writes, and read a
//!   string or a bare number. Other formats carry the fixed-size bytes. A
//!   decimal reads a bare number with a fraction only if it has at most 15
//!   significant digits, which is what survives the float a JSON decoder
//!   hands over; write longer numbers as strings, or turn on `serde_json`'s
//!   `arbitrary_precision` feature, with which every bare number is read
//!   exactly.
//! - `proto`: the protocol buffer messages of the Go module's
//!   `encoding/nproto` package, and conversions to and from them. They
//!   implement `prost::Message` and are written out by hand, so the
//!   feature brings `prost` alone and needs no `protoc`. It also brings
//!   `google.type.Decimal`, Google's message for a decimal number as text,
//!   which every type converts to and from.
//!
//! Neither is on by default, and without them the crate has no
//! dependencies. `serde` brings the `serde` crate and nothing else;
//! `proto` brings `prost` and the `bytes` crate it is built on.

#![forbid(unsafe_code)]

mod convert;
mod dec;
mod error;
mod macros;
mod round;
mod text;
mod wide;

pub mod i128;
pub mod i256;
pub mod n128;
pub mod n192;
pub mod n256;
pub mod n384;
pub mod n512;
pub mod u128;
pub mod u256;

#[cfg(feature = "proto")]
pub mod proto;

#[cfg(feature = "serde")]
mod serde_impl;

/// The examples of the README, compiled and run as documentation tests so
/// that they stay true.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

pub use error::Error;
pub use round::RoundMode;

/// A signed 128-bit integer: [`i128::Int`].
pub type I128 = i128::Int;

/// An unsigned 128-bit integer: [`u128::UInt`].
pub type U128 = u128::UInt;

/// A signed 256-bit integer: [`i256::Int`].
pub type I256 = i256::Int;

/// An unsigned 256-bit integer: [`u256::UInt`].
pub type U256 = u256::UInt;

/// A decimal of 18 digits and 18 decimal places, in 16 bytes:
/// [`n128::Numeric`].
pub type N128 = n128::Numeric;

/// A decimal of 18 digits and 36 decimal places, in 24 bytes:
/// [`n192::Numeric`].
pub type N192 = n192::Numeric;

/// A decimal of 36 digits and 36 decimal places, in 32 bytes:
/// [`n256::Numeric`].
pub type N256 = n256::Numeric;

/// A decimal of 36 digits and 72 decimal places, in 48 bytes:
/// [`n384::Numeric`].
pub type N384 = n384::Numeric;

/// A decimal of 72 digits and 72 decimal places, in 64 bytes:
/// [`n512::Numeric`].
pub type N512 = n512::Numeric;

/// The default decimal, as in the Go module: [`n256::Numeric`], with 36
/// digits and 36 decimal places.
pub type Numeric = n256::Numeric;
