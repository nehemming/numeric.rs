//! `google.type.Decimal` against vectors written by the Go module: every
//! value must give the message Go gives, and every message must be read as
//! Go reads it.
//!
//! See tests/golden/README.md for how the vectors are produced.
#![cfg(feature = "proto")]

mod common;

use common::{Record, golden, hex, unhex};
use numeric::Error;
use numeric::proto::Decimal;
use prost::Message;

const FILE: &str = "google_decimal.tsv";

/// The name the generator gives an error.
fn error_name(e: Error) -> &'static str {
    match e {
        Error::MultipleUnderflowSymbols => "multiple_underflow",
        Error::MultipleOverflowSymbols => "multiple_overflow",
        Error::MultipleMinusSigns => "multiple_minus",
        Error::MultiplePlusSigns => "multiple_plus",
        Error::InvalidDecimalPoint => "decimal_point",
        Error::MultipleExponents => "multiple_exponents",
        Error::MultipleExponentSigns => "multiple_exponent_signs",
        Error::NoExponentValue => "no_exponent",
        Error::NoDigitsInInput => "no_digits",
        Error::InvalidCharacter => "invalid_character",
        Error::IntegerOutOfRange => "out_of_range",
        Error::NotExact => "not_exact",
        _ => "other",
    }
}

fn records(kind: &str, ty: &str) -> Vec<Record> {
    let records: Vec<Record> = golden(FILE)
        .into_iter()
        .filter(|r| r.kind == kind && r.get("type") == ty)
        .collect();
    assert!(!records.is_empty(), "{FILE}: no {kind} records for {ty}");
    records
}

macro_rules! google_golden {
    // How a value of the type is written in an `out` field.
    (@show decimal, $v:expr) => {
        hex(&$v.to_be_bytes())
    };
    (@show integer, $v:expr) => {
        $v.to_string()
    };
    (@make decimal, $v:expr) => {
        Decimal::try_from($v)
    };
    (@make integer, $v:expr) => {
        Ok::<Decimal, Error>(Decimal::from($v))
    };
    ($name:ident, $ty:ty, $kind:ident) => {
        mod $name {
            use super::*;

            type T = $ty;
            const TYPE: &str = stringify!($name);

            /// Checks what was read from a message against the record.
            #[track_caller]
            fn check(r: &Record, got: Result<T, Error>) {
                let got = match got {
                    Ok(v) => Ok(google_golden!(@show $kind, v)),
                    Err(e) => Err(error_name(e)),
                };
                let want = match (r.find("out"), r.find("err")) {
                    (Some(out), None) => Ok(out.to_string()),
                    (None, Some(err)) => Err(err),
                    _ => panic!("{FILE}:{}: neither out nor err", r.line),
                };
                assert_eq!(got, want, "{FILE}:{}", r.line);
            }

            #[test]
            fn values_to_messages() {
                let mut written = 0;
                for r in records("write", TYPE) {
                    let v: T = r.get("in").parse().expect("a golden value");
                    let made = google_golden!(@make $kind, v);
                    let Some(wire) = r.find("wire") else {
                        assert_eq!(
                            made.map_err(error_name),
                            Err(r.get("err")),
                            "{FILE}:{}",
                            r.line
                        );
                        continue;
                    };
                    let msg = made.unwrap_or_else(|e| panic!("{FILE}:{}: {e}", r.line));
                    assert_eq!(hex(&msg.encode_to_vec()), wire, "{FILE}:{}", r.line);

                    let back = Decimal::decode(unhex(wire).as_slice()).expect("a golden message");
                    assert_eq!(back, msg, "{FILE}:{}", r.line);
                    check(&r, T::try_from(&back));
                    assert_eq!(T::try_from(back), Ok(v), "{FILE}:{}", r.line);
                    written += 1;
                }
                assert!(written >= 60, "only {written} messages for {TYPE}");
            }

            #[test]
            fn messages_to_values() {
                let mut read = 0;
                for r in records("read", TYPE) {
                    // A string field holds UTF-8 only, in both languages: a
                    // message with other bytes does not decode at all.
                    let Ok(value) = String::from_utf8(r.bytes("text")) else {
                        continue;
                    };
                    let msg = Decimal { value };
                    check(&r, T::try_from(&msg));

                    // And through the bytes on the wire.
                    let back =
                        Decimal::decode(msg.encode_to_vec().as_slice()).expect("a valid message");
                    check(&r, T::try_from(back));
                    read += 1;
                }
                assert!(read >= 200, "only {read} messages for {TYPE}");
            }

            #[test]
            fn an_empty_message_is_zero() {
                assert_eq!(T::try_from(Decimal::default()), Ok(T::ZERO));
                assert_eq!(
                    T::try_from(Decimal::decode(&[][..]).expect("an empty message")),
                    Ok(T::ZERO)
                );
            }
        }
    };
}

google_golden!(n128, numeric::N128, decimal);
google_golden!(n192, numeric::N192, decimal);
google_golden!(n256, numeric::N256, decimal);
google_golden!(n384, numeric::N384, decimal);
google_golden!(n512, numeric::N512, decimal);
google_golden!(i128, numeric::I128, integer);
google_golden!(u128, numeric::U128, integer);
google_golden!(i256, numeric::I256, integer);
google_golden!(u256, numeric::U256, integer);

/// Go reads a message that is not there as zero. Rust has no such message;
/// the one with nothing in it is the nearest, and reads the same.
#[test]
fn the_absent_message() {
    let absent: Vec<Record> = golden(FILE)
        .into_iter()
        .filter(|r| r.kind == "absent")
        .collect();
    assert_eq!(absent.len(), 1);
    let zero = numeric::N256::try_from(Decimal::default()).expect("zero");
    assert_eq!(hex(&zero.to_be_bytes()), absent[0].get("out"));
}
