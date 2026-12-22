//! The serde forms: a decimal string in readable formats, the fixed-size
//! bytes in the others, and what is accepted when reading.
#![cfg(feature = "serde")]

use numeric::{I128, I256, U128, U256};
use serde_test::{Configure, Token, assert_de_tokens, assert_de_tokens_error, assert_tokens};

#[test]
fn readable_formats_carry_a_decimal_string() {
    let x: I128 = "-170141183460469231731687303715884105728".parse().unwrap();
    assert_tokens(
        &x.readable(),
        &[Token::Str("-170141183460469231731687303715884105728")],
    );
    let y: U128 = "340282366920938463463374607431768211455".parse().unwrap();
    assert_tokens(
        &y.readable(),
        &[Token::Str("340282366920938463463374607431768211455")],
    );
}

#[test]
fn other_formats_carry_the_bytes() {
    let x = I128::from(-2);
    let mut bytes = [0xff_u8; 16];
    bytes[15] = 0xfe;
    assert_tokens(&x.compact(), &[Token::Bytes(Box::leak(Box::new(bytes)))]);
    let y = U128::from(258u32);
    let mut bytes = [0u8; 16];
    bytes[14] = 1;
    bytes[15] = 2;
    assert_tokens(&y.compact(), &[Token::Bytes(Box::leak(Box::new(bytes)))]);
    assert_de_tokens_error::<serde_test::Compact<U128>>(
        &[Token::Bytes(&[1, 2, 3])],
        "invalid numeric binary encoding",
    );
}

#[test]
fn the_256_bit_integers_have_the_same_forms() {
    const MIN: &str =
        "-57896044618658097711785492504343953926634992332820282019728792003956564819968";
    const MAX: &str =
        "115792089237316195423570985008687907853269984665640564039457584007913129639935";
    assert_tokens(&I256::MIN.readable(), &[Token::Str(MIN)]);
    assert_tokens(&U256::MAX.readable(), &[Token::Str(MAX)]);

    let mut bytes = [0xff_u8; 32];
    bytes[31] = 0xfe;
    assert_tokens(
        &I256::from(-2).compact(),
        &[Token::Bytes(Box::leak(Box::new(bytes)))],
    );
    let mut bytes = [0u8; 32];
    bytes[30] = 1;
    bytes[31] = 2;
    assert_tokens(
        &U256::from(258u32).compact(),
        &[Token::Bytes(Box::leak(Box::new(bytes)))],
    );
    assert_de_tokens_error::<serde_test::Compact<I256>>(
        &[Token::Bytes(&[0; 16])],
        "invalid numeric binary encoding",
    );

    assert_de_tokens(&I256::from(-42).readable(), &[Token::I64(-42)]);
    assert_de_tokens(&U256::from(42u8).readable(), &[Token::U64(42)]);
    assert_de_tokens(&U256::from(42u8).readable(), &[Token::I64(42)]);
    assert_de_tokens_error::<serde_test::Readable<U256>>(
        &[Token::I64(-42)],
        "integer value out of range for the numeric type",
    );
    // One past the largest signed value.
    assert_de_tokens_error::<serde_test::Readable<I256>>(
        &[Token::Str(&MIN[1..])],
        "integer value out of range for the numeric type",
    );
    assert_de_tokens_error::<serde_test::Readable<U256>>(
        &[Token::F64(1.5)],
        "invalid type: floating point `1.5`, expected an unsigned 256-bit integer, as a decimal string or a number",
    );

    // A number of any length, as serde_json hands it over with its
    // arbitrary_precision feature.
    assert_de_tokens(
        &I256::MIN.readable(),
        &[
            Token::Map { len: Some(1) },
            Token::Str("$serde_json::private::Number"),
            Token::Str(MIN),
            Token::MapEnd,
        ],
    );

    let json = serde_json::to_string(&[U256::MAX, U256::ZERO]).unwrap();
    assert_eq!(json, format!("[\"{MAX}\",\"0\"]"));
    assert_eq!(
        serde_json::from_str::<[U256; 2]>(&json).unwrap(),
        [U256::MAX, U256::ZERO]
    );
    assert_eq!(serde_json::from_str::<Option<I256>>("null").unwrap(), None);
}

#[test]
fn bare_numbers_are_read() {
    assert_de_tokens(&I128::from(-42).readable(), &[Token::I64(-42)]);
    assert_de_tokens(&I128::from(42).readable(), &[Token::U64(42)]);
    assert_de_tokens(&U128::from(42u8).readable(), &[Token::U64(42)]);
    assert_de_tokens(&U128::from(42u8).readable(), &[Token::I64(42)]);
    assert_de_tokens(&I128::from(7).readable(), &[Token::I8(7)]);
    assert_de_tokens_error::<serde_test::Readable<U128>>(
        &[Token::I64(-42)],
        "integer value out of range for the numeric type",
    );
}

#[test]
fn a_number_of_any_length_is_read_from_its_digits() {
    // What serde_json hands over with its arbitrary_precision feature.
    let tokens = |digits: &'static str| {
        [
            Token::Map { len: Some(1) },
            Token::Str("$serde_json::private::Number"),
            Token::Str(digits),
            Token::MapEnd,
        ]
    };
    assert_de_tokens(
        &U128::MAX.readable(),
        &tokens("340282366920938463463374607431768211455"),
    );
    assert_de_tokens(
        &I128::MIN.readable(),
        &tokens("-170141183460469231731687303715884105728"),
    );
    assert_de_tokens_error::<serde_test::Readable<U128>>(&tokens("1.5"), "invalid character");
    assert_de_tokens_error::<serde_test::Readable<I128>>(
        &[Token::Map { len: Some(1) }, Token::Str("other")],
        "invalid type: map, expected a number",
    );
}

#[test]
fn what_is_not_a_whole_number_is_refused() {
    assert_de_tokens_error::<serde_test::Readable<I128>>(
        &[Token::F64(1.5)],
        "invalid type: floating point `1.5`, expected a signed 128-bit integer, as a decimal string or a number",
    );
    assert_de_tokens_error::<serde_test::Readable<U128>>(&[Token::Str("1e3")], "invalid character");
    assert_de_tokens_error::<serde_test::Readable<U128>>(&[Token::Str("")], "no digits in input");
    assert_de_tokens_error::<serde_test::Readable<U128>>(
        &[Token::Bool(true)],
        "invalid type: boolean `true`, expected an unsigned 128-bit integer, as a decimal string or a number",
    );
}

#[test]
fn json_documents() {
    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
    struct Order {
        price: I128,
        qty: U128,
        note: Option<I128>,
    }
    let order = Order {
        price: I128::from(-4242),
        qty: U128::from(3u8),
        note: None,
    };
    let text = serde_json::to_string(&order).unwrap();
    assert_eq!(text, r#"{"price":"-4242","qty":"3","note":null}"#);
    assert_eq!(serde_json::from_str::<Order>(&text).unwrap(), order);
    assert_eq!(
        serde_json::from_str::<Order>(r#"{"price":-4242,"qty":3,"note":null}"#).unwrap(),
        order
    );
    // Read from a stream, where no text can be borrowed.
    let from_reader: Order = serde_json::from_reader(text.as_bytes()).unwrap();
    assert_eq!(from_reader, order);
}

macro_rules! decimal_serde {
    ($name:ident, $ty:ty) => {
        mod $name {
            use super::*;

            type T = $ty;

            fn p(s: &str) -> T {
                s.parse().unwrap()
            }

            /// Compares the bytes, since `==` does not see the marks.
            fn read(json: &str) -> Result<String, String> {
                serde_json::from_str::<T>(json)
                    .map(|v| v.to_string())
                    .map_err(|e| e.to_string())
            }

            #[test]
            fn readable_formats_carry_the_canonical_text() {
                assert_tokens(&p("-19.99").readable(), &[Token::Str("-19.99")]);
                assert_tokens(&T::NAN.readable(), &[Token::Str("NaN")]);
                for text in ["0", "~0.333", "~~-2.5", "NaN"] {
                    let json = serde_json::to_string(&p(text)).unwrap();
                    assert_eq!(json, format!("\"{text}\""));
                    assert_eq!(read(&json).unwrap(), text);
                }
                let over = T::MAX + T::ONE;
                let json = serde_json::to_string(&over).unwrap();
                assert_eq!(json, format!("\"{over}\""));
                assert_eq!(read(&json).unwrap(), over.to_string());
            }

            #[test]
            fn other_formats_carry_the_bytes() {
                let x = p("-12.5");
                let bytes: &'static [u8] = Box::leak(Box::new(x.to_be_bytes()));
                assert_tokens(&x.compact(), &[Token::Bytes(bytes)]);
                assert_de_tokens_error::<serde_test::Compact<T>>(
                    &[Token::Bytes(&[1, 2, 3])],
                    "invalid numeric binary encoding",
                );
            }

            #[test]
            fn whole_bare_numbers_are_exact() {
                assert_de_tokens(&T::from(-42).readable(), &[Token::I64(-42)]);
                assert_de_tokens(&T::from(42).readable(), &[Token::U64(42)]);
                assert_eq!(read("999999999999999999").unwrap(), "999999999999999999");
                assert_eq!(read("-999999999999999999").unwrap(), "-999999999999999999");
                // One too large for the type is an overflow, as from text.
                let huge = read("18446744073709551615").unwrap();
                assert_eq!(huge, T::from(u64::MAX).to_string());
            }

            #[test]
            fn a_float_is_read_only_if_it_kept_its_digits() {
                // Up to 15 significant digits survive a float.
                assert_eq!(read("19.99").unwrap(), "19.99");
                assert_eq!(read("-0.1").unwrap(), "-0.1");
                assert_eq!(read("1e3").unwrap(), "1000");
                assert_eq!(read("123456789.012345").unwrap(), "123456789.012345");
                assert_eq!(read("0.000001234").unwrap(), "0.000001234");
                assert_de_tokens(&p("2.5").readable(), &[Token::F64(2.5)]);
                assert_de_tokens(&p("0.25").readable(), &[Token::F32(0.25)]);
                // More may not have, and the number is refused, not rounded.
                for json in ["0.1234567890123456", "1234567890.1234567", "0.30000000000000004"] {
                    let err = read(json).unwrap_err();
                    assert!(err.contains("may have lost digits"), "{json}: {err}");
                }
                // As a string every digit is kept.
                assert_eq!(read("\"0.1234567890123456\"").unwrap(), "0.1234567890123456");
                // A format that can carry them gives NaN and an overflow.
                assert_de_tokens(&T::NAN.readable(), &[Token::F64(f64::NAN)]);
                assert_de_tokens(&(T::MAX + T::ONE).readable(), &[Token::F64(f64::INFINITY)]);
            }

            #[test]
            fn a_number_of_any_length_is_read_from_its_digits() {
                // What serde_json hands over with its arbitrary_precision
                // feature.
                let tokens = |digits: &'static str| {
                    [
                        Token::Map { len: Some(1) },
                        Token::Str("$serde_json::private::Number"),
                        Token::Str(digits),
                        Token::MapEnd,
                    ]
                };
                assert_de_tokens(
                    &p("0.123456789012345678").readable(),
                    &tokens("0.123456789012345678"),
                );
                assert_de_tokens(&p("1250").readable(), &tokens("1.25e3"));
                assert_de_tokens_error::<serde_test::Readable<T>>(
                    &[Token::Map { len: Some(1) }, Token::Str("other")],
                    "invalid type: map, expected a number",
                );
            }

            #[test]
            fn what_is_not_a_number_is_refused() {
                assert_de_tokens_error::<serde_test::Readable<T>>(
                    &[Token::Str("1.2.3")],
                    "invalid decimal points",
                );
                assert_de_tokens_error::<serde_test::Readable<T>>(
                    &[Token::Bool(true)],
                    "invalid type: boolean `true`, expected a decimal number, as a string or a number",
                );
                assert!(read("null").is_err());
                assert_eq!(serde_json::from_str::<Option<T>>("null").unwrap(), None);
            }

            #[test]
            fn json_documents() {
                #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
                struct Order {
                    price: T,
                    qty: T,
                    limit: Option<T>,
                }
                let order = Order {
                    price: p("101.25"),
                    qty: T::from(3),
                    limit: None,
                };
                let text = serde_json::to_string(&order).unwrap();
                assert_eq!(text, r#"{"price":"101.25","qty":"3","limit":null}"#);
                assert_eq!(serde_json::from_str::<Order>(&text).unwrap(), order);
                assert_eq!(
                    serde_json::from_str::<Order>(r#"{"price":101.25,"qty":3,"limit":null}"#)
                        .unwrap(),
                    order
                );
                let from_reader: Order = serde_json::from_reader(text.as_bytes()).unwrap();
                assert_eq!(from_reader, order);
            }
        }
    };
}

decimal_serde!(n128, numeric::N128);
decimal_serde!(n192, numeric::N192);
decimal_serde!(n256, numeric::N256);
decimal_serde!(n384, numeric::N384);
decimal_serde!(n512, numeric::N512);
