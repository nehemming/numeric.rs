//! The integer types against golden vectors written by the Go module: every
//! value must print, encode and decode to the same text and bytes, and every
//! operation must give the same result and the same range flag.
//!
//! See tests/golden/README.md for how the vectors are produced.

mod common;

use common::{Record, golden, hex};
use numeric::Error;

/// The error a golden file names.
fn error(kind: &str) -> Error {
    match kind {
        "no_digits" => Error::NoDigitsInInput,
        "invalid_character" => Error::InvalidCharacter,
        "out_of_range" => Error::IntegerOutOfRange,
        "invalid_binary" => Error::InvalidBinary,
        other => panic!("unknown error kind {other}"),
    }
}

/// What a reader should return for a record with an `out` or an `err`
/// field.
fn outcome<T: std::str::FromStr<Err = Error>>(r: &Record) -> Result<T, Error> {
    match (r.find("out"), r.find("err")) {
        (Some(text), None) => Ok(text.parse().expect("a golden value")),
        (None, Some(kind)) => Err(error(kind)),
        _ => panic!("line {}: neither out nor err", r.line),
    }
}

macro_rules! golden_int {
    ($name:ident, $ty:ty, $file:literal, $message:ident, $narrow_i:ty, $narrow_u:ty) => {
        mod $name {
            use super::*;

            type T = $ty;

            fn parse(s: &str) -> T {
                s.parse()
                    .unwrap_or_else(|e| panic!("golden value {s}: {e}"))
            }

            /// Checks a result Go gives as a value and an ok flag against
            /// the overflowing and the checked forms.
            fn flagged(r: &Record, name: &str, overflowing: (T, bool), checked: Option<T>) {
                let (value, ok) = r.flagged(name);
                let want = parse(value);
                assert_eq!(overflowing, (want, !ok), "line {}: {name}", r.line);
                assert_eq!(
                    checked,
                    ok.then_some(want),
                    "line {}: checked {name}",
                    r.line
                );
            }

            #[test]
            fn values() {
                let mut count = 0;
                for r in golden($file).iter().filter(|r| r.kind == "value") {
                    let text = r.get("text");
                    let x = parse(text);
                    assert_eq!(x.to_string(), text, "line {}", r.line);
                    assert_eq!(T::from_ascii(text.as_bytes()), Ok(x), "line {}", r.line);

                    // The binary form, in both directions.
                    let bin = r.bytes("bin");
                    assert_eq!(hex(&x.to_be_bytes()), r.get("bin"), "line {}", r.line);
                    assert_eq!(T::try_from(bin.as_slice()), Ok(x), "line {}", r.line);

                    assert_eq!(format!("{x:x}"), r.get("hex"), "line {}", r.line);
                    assert_eq!(format!("{x:X}"), r.get("upper_hex"), "line {}", r.line);

                    let (v, ok) = r.flagged("i64");
                    assert_eq!(
                        i64::try_from(x).ok(),
                        ok.then(|| v.parse().unwrap()),
                        "line {}: i64",
                        r.line
                    );
                    let (v, ok) = r.flagged("u64");
                    assert_eq!(
                        u64::try_from(x).ok(),
                        ok.then(|| v.parse().unwrap()),
                        "line {}: u64",
                        r.line
                    );

                    let bits = u64::from_str_radix(r.get("f64"), 16).unwrap();
                    assert_eq!(x.to_f64().to_bits(), bits, "line {}: f64", r.line);
                    assert_eq!(x.bit_len().to_string(), r.get("bit_len"), "line {}", r.line);
                    assert_eq!(
                        x.trailing_zeros().to_string(),
                        r.get("trailing_zeros"),
                        "line {}",
                        r.line
                    );
                    assert_eq!(x.signum().to_string(), r.get("sign"), "line {}", r.line);
                    let (i, bit) = r.get("bit").split_once(',').unwrap();
                    assert_eq!(
                        x.bit(i.parse().unwrap()),
                        bit == "1",
                        "line {}: bit {i}",
                        r.line
                    );
                    count += 1;
                }
                assert!(count >= 250, "only {count} value vectors");
                println!("{}: {count} value vectors", $file);
            }

            #[test]
            fn operations() {
                let mut count = 0;
                for r in golden($file).iter().filter(|r| r.kind == "op") {
                    let (a, b) = (parse(r.get("a")), parse(r.get("b")));
                    let line = r.line;

                    flagged(r, "add", a.overflowing_add(b), a.checked_add(b));
                    flagged(r, "sub", a.overflowing_sub(b), a.checked_sub(b));
                    flagged(r, "mul", a.overflowing_mul(b), a.checked_mul(b));
                    assert_eq!(
                        a.wrapping_add(b),
                        parse(r.get("wrapping_add")),
                        "line {line}"
                    );
                    assert_eq!(
                        a.wrapping_sub(b),
                        parse(r.get("wrapping_sub")),
                        "line {line}"
                    );
                    assert_eq!(
                        a.wrapping_mul(b),
                        parse(r.get("wrapping_mul")),
                        "line {line}"
                    );

                    // Division. Where Go reports failure it also returns
                    // values, which the checked forms leave out.
                    let fields: Vec<&str> = r.get("div_rem").split(',').collect();
                    let want = (fields[2] == "true").then(|| (parse(fields[0]), parse(fields[1])));
                    assert_eq!(a.checked_div_rem(b), want, "line {line}: div_rem");
                    let (v, ok) = r.flagged("div");
                    assert_eq!(a.checked_div(b), ok.then(|| parse(v)), "line {line}: div");
                    let (v, ok) = r.flagged("rem");
                    assert_eq!(a.checked_rem(b), ok.then(|| parse(v)), "line {line}: rem");

                    flagged(r, "neg", a.overflowing_neg(), a.checked_neg());
                    assert_eq!(
                        a.wrapping_neg(),
                        parse(r.get("wrapping_neg")),
                        "line {line}"
                    );
                    let (v, ok) = r.flagged("abs");
                    assert_eq!(a.checked_abs(), ok.then(|| parse(v)), "line {line}: abs");

                    let cmp: i32 = r.get("cmp").parse().unwrap();
                    assert_eq!(a.cmp(&b) as i32, cmp, "line {line}: cmp");
                    assert_eq!(a.min(b), parse(r.get("min")), "line {line}");
                    assert_eq!(a.max(b), parse(r.get("max")), "line {line}");

                    assert_eq!(a & b, parse(r.get("and")), "line {line}");
                    assert_eq!(a | b, parse(r.get("or")), "line {line}");
                    assert_eq!(a ^ b, parse(r.get("xor")), "line {line}");
                    assert_eq!(!a, parse(r.get("not")), "line {line}");
                    let n: u32 = r.get("shift").parse().unwrap();
                    assert_eq!(a << n, parse(r.get("shl")), "line {line}: << {n}");
                    assert_eq!(a >> n, parse(r.get("shr")), "line {line}: >> {n}");

                    let base = parse(r.get("pow_base"));
                    let exp: u32 = r.get("pow_exp").parse().unwrap();
                    flagged(r, "pow", base.overflowing_pow(exp), base.checked_pow(exp));
                    flagged(
                        r,
                        "sum_aba",
                        T::overflowing_sum([a, b, a]),
                        T::checked_sum([a, b, a]),
                    );
                    count += 1;
                }
                assert!(count >= 250, "only {count} operation vectors");
                println!("{}: {count} operation vectors", $file);
            }

            #[test]
            fn text() {
                let mut count = 0;
                for r in golden($file).iter().filter(|r| r.kind == "parse") {
                    let input = r.bytes("in");
                    let want = outcome::<T>(r);
                    assert_eq!(
                        T::from_ascii(&input),
                        want,
                        "line {}: {:?}",
                        r.line,
                        String::from_utf8_lossy(&input)
                    );
                    if let Ok(s) = std::str::from_utf8(&input) {
                        assert_eq!(s.parse::<T>(), want, "line {}: {s:?}", r.line);
                    }
                    count += 1;
                }
                assert!(count >= 100, "only {count} text vectors");
                println!("{}: {count} text vectors", $file);
            }

            #[test]
            fn floats() {
                let mut count = 0;
                for r in golden($file).iter().filter(|r| r.kind == "float") {
                    let f = f64::from_bits(u64::from_str_radix(r.get("bits"), 16).unwrap());
                    let want = (!r.has("none")).then(|| parse(r.get("out")));
                    assert_eq!(T::from_f64(f), want, "line {}: {f:e}", r.line);
                    count += 1;
                }
                assert!(count >= 80, "only {count} float vectors");
                println!("{}: {count} float vectors", $file);
            }

            #[cfg(feature = "serde")]
            #[test]
            fn json() {
                let mut count = 0;
                for r in golden($file).iter().filter(|r| r.kind == "value") {
                    let x = parse(r.get("text"));
                    assert_eq!(
                        serde_json::to_string(&x).unwrap(),
                        r.get("json"),
                        "line {}",
                        r.line
                    );
                    assert_eq!(
                        serde_json::from_str::<T>(r.get("json")).unwrap(),
                        x,
                        "line {}",
                        r.line
                    );
                    count += 1;
                }
                for r in golden($file).iter().filter(|r| r.kind == "json") {
                    let doc = r.bytes("in");
                    let shown = String::from_utf8_lossy(&doc).into_owned();
                    let got = serde_json::from_slice::<T>(&doc).ok();
                    count += 1;

                    // null leaves a Go value as it was. Here that is what an
                    // Option is for.
                    if r.has("unchanged") {
                        assert_eq!(got, None, "line {}: {shown}", r.line);
                        assert_eq!(serde_json::from_slice::<Option<T>>(&doc).unwrap(), None);
                        continue;
                    }
                    let want = outcome::<T>(r).ok();
                    let bare = !shown.starts_with('"');
                    match want {
                        // A JSON decoder resolves an escape before the text
                        // is seen, where Go refuses a string that holds one.
                        _ if shown.contains('\\') => {
                            let plain: String = serde_json::from_slice(&doc).unwrap();
                            assert_eq!(got, plain.parse().ok(), "line {}: {shown}", r.line);
                        }
                        // serde_json reads a bare number through a 64-bit
                        // integer, and anything else as a float, which is
                        // refused here and not rounded. Minus zero is a
                        // float to it as well.
                        Some(v)
                            if bare
                                && (shown == "-0"
                                    || !(<$narrow_i>::try_from(v).is_ok()
                                        || <$narrow_u>::try_from(v).is_ok())) =>
                        {
                            assert_eq!(got, None, "line {}: {shown}", r.line);
                        }
                        want => assert_eq!(got, want, "line {}: {shown}", r.line),
                    }
                }
                assert!(count >= 280, "only {count} JSON vectors");
                println!("{}: {count} JSON vectors", $file);
            }

            #[cfg(feature = "proto")]
            #[test]
            fn messages() {
                use numeric::proto::$message as Msg;
                use prost::Message;

                let mut count = 0;
                for r in golden($file).iter().filter(|r| r.kind == "value") {
                    let x = parse(r.get("text"));
                    let wire = r.bytes("proto");
                    assert_eq!(
                        hex(&Msg::from(x).encode_to_vec()),
                        r.get("proto"),
                        "line {}",
                        r.line
                    );
                    let msg = Msg::decode(wire.as_slice()).expect("a golden message");
                    assert_eq!(T::try_from(&msg), Ok(x), "line {}", r.line);

                    let mut reused = Msg::from(T::MAX);
                    reused.set(x);
                    assert_eq!(reused, msg, "line {}", r.line);
                    count += 1;
                }
                for r in golden($file).iter().filter(|r| r.kind == "message") {
                    let msg = Msg {
                        value: r.bytes("value"),
                    };
                    assert_eq!(
                        T::try_from(&msg),
                        outcome::<T>(r),
                        "line {}: {}",
                        r.line,
                        r.get("value")
                    );
                    assert_eq!(T::try_from(msg), outcome::<T>(r), "line {}", r.line);
                    count += 1;
                }
                assert!(count >= 290, "only {count} message vectors");
                println!("{}: {count} message vectors", $file);
            }
        }
    };
}

golden_int!(signed128, numeric::I128, "i128.tsv", I128, i64, u64);
golden_int!(unsigned128, numeric::U128, "u128.tsv", U128, i64, u64);
golden_int!(signed256, numeric::I256, "i256.tsv", I256, i64, u64);
golden_int!(unsigned256, numeric::U256, "u256.tsv", U256, i64, u64);
