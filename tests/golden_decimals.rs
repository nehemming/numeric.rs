//! The decimal types against vectors written by the Go module: every value,
//! operation and reading must give the bytes Go gives.

mod common;

use common::{Record, golden, hex, unhex};
use numeric::{Error, RoundMode};

fn mode(name: &str) -> RoundMode {
    match name {
        "towards" => RoundMode::Towards,
        "away" => RoundMode::Away,
        "half_down" => RoundMode::HalfDown,
        "half_up" => RoundMode::HalfUp,
        "half_even" => RoundMode::HalfEven,
        "ceiling" => RoundMode::Ceiling,
        "floor" => RoundMode::Floor,
        _ => panic!("unknown mode {name}"),
    }
}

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
        Error::FloatOutOfRange => "float_out_of_range",
        Error::InvalidBinary => "invalid_binary",
        Error::NotExact => "not_exact",
        _ => "other",
    }
}

/// What the record expects of a reader: the bytes, or the name of an error.
fn expected<'a>(r: &'a Record, prefix: &str) -> Result<&'a str, &'a str> {
    match r.find(&format!("{prefix}out")) {
        Some(out) => Ok(out),
        None => Err(r.get(&format!("{prefix}err"))),
    }
}

/// Whether a bare JSON number survives being read through a float: it has
/// at most 15 significant digits, is within a float's range, and the JSON
/// decoder gives the float nearest to it. Without its `float_roundtrip`
/// feature `serde_json` can be one step out for a number with a long
/// exponent, and such a float no longer says which number was written.
#[cfg(feature = "serde")]
fn float_safe(text: &str) -> bool {
    let text = text.trim();
    if serde_json::from_str::<f64>(text).ok() != text.parse::<f64>().ok() {
        return false;
    }
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i64>().unwrap_or(i64::MAX)),
        None => (text, 0),
    };
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let significant = digits.trim_start_matches('0').len();
    significant <= 15 && exponent.abs() < 250
}

fn records(file: &str, kind: &str) -> Vec<Record> {
    let records: Vec<Record> = golden(file)
        .into_iter()
        .filter(|r| r.kind == kind)
        .collect();
    assert!(!records.is_empty(), "{file}: no {kind} records");
    records
}

macro_rules! decimal_golden {
    (@messages) => {};
    (@messages $message:ident) => {
        #[cfg(feature = "proto")]
        #[test]
        fn messages() {
            use numeric::proto::$message as Msg;
            use prost::Message;

            for r in records(FILE, "value") {
                let x = from_hex(r.get("bin"));
                let wire = r.bytes("proto");
                assert_eq!(
                    hex(&Msg::from(x).encode_to_vec()),
                    r.get("proto"),
                    "{FILE}:{}",
                    r.line
                );
                let msg = Msg::decode(wire.as_slice()).expect("a golden message");
                check_read(&r, "message", T::try_from(&msg), Ok(r.get("bin")));

                let mut reused = Msg::from(T::MAX);
                reused.set(x);
                assert_eq!(reused, msg, "{FILE}:{}", r.line);
            }
            for r in records(FILE, "message") {
                let msg = Msg {
                    value: r.bytes("value"),
                };
                check_read(&r, "message value", T::try_from(&msg), expected(&r, ""));
                check_read(&r, "message value", T::try_from(msg), expected(&r, ""));
            }
        }
    };
    (
        $name:ident, $ty:ty, $file:literal, places = $places:literal,
        others = [$($field:literal => $other:ty),*] $(, message = $message:ident)?
    ) => {
        mod $name {
            use super::*;

            type T = $ty;
            const FILE: &str = $file;
            const PLACES: usize = $places;

            fn p(s: &str) -> T {
                s.parse().unwrap_or_else(|e| panic!("{s}: {e}"))
            }

            fn b(v: T) -> String {
                hex(&v.to_be_bytes())
            }

            fn from_hex(s: &str) -> T {
                T::try_from(unhex(s).as_slice()).unwrap_or_else(|e| panic!("{s}: {e}"))
            }

            #[track_caller]
            fn check(r: &Record, what: &str, got: T, want: &str) {
                assert!(
                    b(got) == want,
                    "{FILE}:{} {what}: got {got} ({}), want {} ({want})",
                    r.line,
                    b(got),
                    from_hex(want),
                );
            }

            #[track_caller]
            fn check_read(r: &Record, what: &str, got: Result<T, Error>, want: Result<&str, &str>) {
                match (got, want) {
                    (Ok(got), Ok(want)) => check(r, what, got, want),
                    (Err(got), Err(want)) => {
                        assert_eq!(error_name(got), want, "{FILE}:{} {what}", r.line)
                    }
                    (got, want) => panic!("{FILE}:{} {what}: got {got:?}, want {want:?}", r.line),
                }
            }

            #[test]
            fn values() {
                for r in records(FILE, "value") {
                    let text = r.get("text");
                    let x = p(text);
                    check(&r, "parse", x, r.get("bin"));
                    let back = from_hex(r.get("bin"));
                    assert_eq!(back.to_string(), text, "{FILE}:{} text", r.line);
                    assert_eq!(format!("{back:?}"), text, "{FILE}:{} debug", r.line);

                    let is: String = [
                        x.is_nan(),
                        x.has_overflow(),
                        x.has_underflow(),
                        x.is_truncated(),
                        x.is_approximate(),
                        x.is_exact(),
                        x.is_zero(),
                        x.is_negative(),
                        x.is_positive(),
                        x.is_integer(),
                    ]
                    .iter()
                    .map(|&v| if v { '1' } else { '0' })
                    .collect();
                    assert_eq!(is, r.get("is"), "{FILE}:{} predicates of {text}", r.line);
                    assert_eq!(x.signum().to_string(), r.get("sign"), "{FILE}:{} sign", r.line);
                    assert_eq!(
                        x.precision().to_string(),
                        r.get("precision"),
                        "{FILE}:{} precision of {text}",
                        r.line
                    );
                    assert_eq!(x.scale().to_string(), r.get("scale"), "{FILE}:{} scale", r.line);

                    let (want, ok) = r.flagged("i64");
                    match i64::try_from(x) {
                        Ok(v) => assert!(ok && v.to_string() == want, "{FILE}:{} i64 {v}", r.line),
                        Err(e) => {
                            assert!(!ok, "{FILE}:{} i64 of {text}", r.line);
                            assert_eq!(e, Error::IntegerOutOfRange);
                        }
                    }
                    assert_eq!(
                        x.to_i64_saturating().to_string(),
                        r.get("int"),
                        "{FILE}:{} int of {text}",
                        r.line
                    );
                    // Every NaN is one NaN: the two languages spell it with
                    // different bits.
                    let want = f64::from_bits(u64::from_str_radix(r.get("f64"), 16).unwrap());
                    let got = x.to_f64();
                    assert!(
                        got.to_bits() == want.to_bits() || got.is_nan() && want.is_nan(),
                        "{FILE}:{} f64 of {text}: got {got:e}, want {want:e}",
                        r.line
                    );
                    let (want, ok) = r.flagged("i128");
                    match numeric::I128::try_from(x) {
                        Ok(v) => assert!(ok && v.to_string() == want, "{FILE}:{} i128 {v}", r.line),
                        Err(_) => assert!(!ok, "{FILE}:{} i128 of {text}", r.line),
                    }
                    assert_eq!(i128::try_from(x).is_ok(), ok);
                    let (want, ok) = r.flagged("u128");
                    match numeric::U128::try_from(x) {
                        Ok(v) => assert!(ok && v.to_string() == want, "{FILE}:{} u128 {v}", r.line),
                        Err(_) => assert!(!ok, "{FILE}:{} u128 of {text}", r.line),
                    }
                    assert_eq!(u128::try_from(x).is_ok(), ok);
                    let (want, ok) = r.flagged("i256");
                    match numeric::I256::try_from(x) {
                        Ok(v) => assert!(ok && v.to_string() == want, "{FILE}:{} i256 {v}", r.line),
                        Err(_) => assert!(!ok, "{FILE}:{} i256 of {text}", r.line),
                    }
                    let (want, ok) = r.flagged("u256");
                    match numeric::U256::try_from(x) {
                        Ok(v) => assert!(ok && v.to_string() == want, "{FILE}:{} u256 {v}", r.line),
                        Err(_) => assert!(!ok, "{FILE}:{} u256 of {text}", r.line),
                    }

                    let (places, want) = r.get("fixed").split_once(',').unwrap();
                    let places: usize = places.parse().unwrap();
                    if x.is_nan() || x.has_overflow() {
                        // Written as the canonical text. Go's StringFixed
                        // writes an overflow of the 16-byte type with the
                        // 36 places of the wider type it formats through.
                        for got in [format!("{x:.0}"), format!("{x:.2}"), format!("{x:.places$}")] {
                            assert_eq!(got, text, "{FILE}:{} fixed", r.line);
                        }
                        if PLACES == 36 {
                            assert_eq!(text, r.get("fixed0"), "{FILE}:{} fixed0", r.line);
                        }
                    } else {
                        assert_eq!(format!("{x:.0}"), r.get("fixed0"), "{FILE}:{} fixed0", r.line);
                        assert_eq!(format!("{x:.2}"), r.get("fixed2"), "{FILE}:{} fixed2", r.line);
                        // Go holds the places to those of the type; here the
                        // rest are written as zeros.
                        let mut want = want.to_string();
                        if places > PLACES {
                            want.push_str(&"0".repeat(places - PLACES));
                        }
                        assert_eq!(format!("{x:.places$}"), want, "{FILE}:{} fixed {places}", r.line);
                    }

                    // The value as each other decimal type, and back.
                    $(
                        let other = <$other>::from(x);
                        assert!(
                            hex(&other.to_be_bytes()) == r.get($field),
                            "{FILE}:{} {} of {text}: got {other}",
                            r.line,
                            $field,
                        );
                        if x.is_exact() && other.is_exact() {
                            check(&r, concat!($field, " and back"), T::from(other), r.get("bin"));
                        }
                    )*

                    check(&r, "neg", -x, r.get("neg"));
                    check(&r, "abs", x.abs(), r.get("abs"));
                    check(&r, "as_exact", x.as_exact(), r.get("as_exact"));
                    check(&r, "floor", x.floor(), r.get("floor"));
                    check(&r, "ceil", x.ceil(), r.get("ceil"));
                }
            }

            #[test]
            fn operations() {
                use std::cmp::Ordering;
                for r in records(FILE, "op") {
                    let (x, y) = (p(r.get("a")), p(r.get("b")));
                    check(&r, "add", x + y, r.get("add"));
                    check(&r, "sub", x - y, r.get("sub"));
                    check(&r, "mul", x * y, r.get("mul"));
                    check(&r, "div", x / y, r.get("div"));
                    let (q, rem) = x.div_rem(y);
                    let (want_q, want_rem) = r.get("div_rem").split_once(',').unwrap();
                    check(&r, "div_rem quotient", q, want_q);
                    check(&r, "div_rem remainder", rem, want_rem);
                    check(&r, "rem", x % y, r.get("rem"));
                    assert_eq!(
                        (x.cmp(&y) as i32).to_string(),
                        r.get("cmp"),
                        "{FILE}:{} cmp",
                        r.line
                    );
                    let c = x.checked_cmp(y);
                    let rel: String = [
                        c == Some(Ordering::Equal),
                        c == Some(Ordering::Less),
                        matches!(c, Some(Ordering::Less | Ordering::Equal)),
                        c == Some(Ordering::Greater),
                        matches!(c, Some(Ordering::Greater | Ordering::Equal)),
                    ]
                    .iter()
                    .map(|&v| if v { '1' } else { '0' })
                    .collect();
                    assert_eq!(rel, r.get("rel"), "{FILE}:{} relations", r.line);
                    assert_eq!(x == y, x.cmp(&y) == Ordering::Equal);
                    check(&r, "min", x.min(y), r.get("min"));
                    check(&r, "max", x.max(y), r.get("max"));

                    // The assigning and borrowing forms give the same.
                    let mut z = x;
                    z += y;
                    check(&r, "add_assign", z, r.get("add"));
                    check(&r, "mul by reference", &x * &y, r.get("mul"));
                }
            }

            #[test]
            fn rounding() {
                for r in records(FILE, "round") {
                    let x = p(r.get("a"));
                    let m = mode(r.get("mode"));
                    let places: i32 = r.get("places").parse().unwrap();
                    check(&r, "round", x.round(places, m), r.get("round"));
                    check(&r, "trunc", x.trunc(places), r.get("trunc"));
                    let digits: i32 = r.get("digits").parse().unwrap();
                    if let Ok(digits) = u32::try_from(digits) {
                        check(
                            &r,
                            "round_significant",
                            x.round_significant(digits, m),
                            r.get("significant"),
                        );
                    }
                    let q = p(r.get("quantum"));
                    check(&r, "quantize", x.quantize(q, m), r.get("quantize"));
                }
            }

            #[test]
            fn powers() {
                for r in records(FILE, "pow") {
                    let x = p(r.get("a"));
                    let exp: i32 = r.get("exp").parse().unwrap();
                    check(&r, "pow", x.pow(exp), r.get("pow"));
                }
            }

            #[test]
            fn parsing() {
                for r in records(FILE, "parse") {
                    let text = r.bytes("in");
                    check_read(&r, "from_ascii", T::from_ascii(&text), expected(&r, ""));
                    check_read(
                        &r,
                        "from_ascii_exact",
                        T::from_ascii_exact(&text),
                        expected(&r, "strict_"),
                    );
                    if let Ok(s) = std::str::from_utf8(&text) {
                        check_read(&r, "parse", s.parse(), expected(&r, ""));
                        check_read(&r, "from_str_exact", T::from_str_exact(s), expected(&r, "strict_"));
                    }
                }
            }

            #[test]
            fn floats() {
                for r in records(FILE, "float") {
                    let v = f64::from_bits(u64::from_str_radix(r.get("in"), 16).unwrap());
                    check(&r, &format!("from_f64({v:e})"), T::from_f64(v), r.get("out"));
                }
            }

            #[test]
            fn integers() {
                for r in records(FILE, "int") {
                    let v: i64 = r.get("in").parse().unwrap();
                    check(&r, "from i64", T::from(v), r.get("out"));
                    check(&r, "from i128", T::from(v as i128), r.get("out"));
                    if let Ok(v) = u64::try_from(v) {
                        check(&r, "from u64", T::from(v), r.get("out"));
                    }
                    if let Ok(v) = i32::try_from(v) {
                        check(&r, "from i32", T::from(v), r.get("out"));
                    }
                }
                for r in records(FILE, "from_i128") {
                    let v: numeric::I128 = r.get("in").parse().unwrap();
                    check(&r, "from I128", T::from(v), r.get("out"));
                    check(&r, "from i128", T::from(v.get()), r.get("out"));
                }
                for r in records(FILE, "from_u128") {
                    let v: numeric::U128 = r.get("in").parse().unwrap();
                    check(&r, "from U128", T::from(v), r.get("out"));
                    check(&r, "from u128", T::from(v.get()), r.get("out"));
                }
                let mut wide = 0;
                for r in records(FILE, "from_i256") {
                    let v: numeric::I256 = r.get("in").parse().unwrap();
                    check(&r, "from I256", T::from(v), r.get("out"));
                    wide += 1;
                }
                for r in records(FILE, "from_u256") {
                    let v: numeric::U256 = r.get("in").parse().unwrap();
                    check(&r, "from U256", T::from(v), r.get("out"));
                    wide += 1;
                }
                assert!(wide >= 100, "{FILE}: only {wide} conversions from 256 bits");
            }

            #[test]
            fn binary() {
                for r in records(FILE, "bin_in") {
                    let data = r.bytes("in");
                    check_read(&r, "try_from bytes", T::try_from(data.as_slice()), expected(&r, ""));
                    if let Ok(array) = <[u8; T::BYTES]>::try_from(data.as_slice()) {
                        check_read(&r, "from_be_bytes", T::from_be_bytes(array), expected(&r, ""));
                    }
                }
            }

            #[derive(Clone, Copy)]
            struct Level {
                price: T,
                qty: T,
            }

            #[test]
            fn bands() {
                for r in records(FILE, "band") {
                    let items: Vec<Level> = r
                        .get("in")
                        .split(',')
                        .filter(|s| !s.is_empty())
                        .map(|s| {
                            let (price, qty) = s.split_once(':').unwrap();
                            Level { price: p(price), qty: p(qty) }
                        })
                        .collect();
                    let step = p(r.get("step"));
                    let m = mode(r.get("mode"));
                    let show = |bands: &[Level]| -> String {
                        let parts: Vec<String> =
                            bands.iter().map(|l| format!("{}:{}", b(l.price), l.qty)).collect();
                        parts.join(",")
                    };
                    let want = r.get("out");

                    let mut out = Vec::new();
                    T::band(&mut out, items.iter().copied(), step, m, |l| &mut l.price, |band, l| {
                        band.qty += l.qty
                    });
                    assert_eq!(show(&out), want, "{FILE}:{} band", r.line);

                    let mut same = items.clone();
                    T::band_in_place(&mut same, step, m, |l| &mut l.price, |band, l| band.qty += l.qty);
                    assert_eq!(show(&same), want, "{FILE}:{} band_in_place", r.line);

                    // A function that rounds as the fixed step does gives
                    // the same bands, without the short cuts.
                    let mut by = Vec::new();
                    T::band_by(
                        &mut by,
                        items.iter().copied(),
                        |price| price.quantize(step, m),
                        |l| &mut l.price,
                        |band, l| band.qty += l.qty,
                    );
                    assert_eq!(show(&by), want, "{FILE}:{} band_by", r.line);

                    let mut by = items.clone();
                    T::band_in_place_by(
                        &mut by,
                        |price| price.quantize(step, m),
                        |l| &mut l.price,
                        |band, l| band.qty += l.qty,
                    );
                    assert_eq!(show(&by), want, "{FILE}:{} band_in_place_by", r.line);

                    // Bands already in the vector are left alone.
                    let mut after = vec![Level { price: T::ONE, qty: T::ONE }];
                    T::band(&mut after, items.iter().copied(), step, m, |l| &mut l.price, |band, l| {
                        band.qty += l.qty
                    });
                    assert_eq!(b(after[0].price), b(T::ONE));
                    assert_eq!(show(&after[1..]), want, "{FILE}:{} band after others", r.line);
                }
            }

            #[cfg(feature = "serde")]
            #[test]
            fn json() {
                for r in records(FILE, "value") {
                    let x = from_hex(r.get("bin"));
                    assert_eq!(serde_json::to_string(&x).unwrap(), r.get("json"), "{FILE}:{}", r.line);
                    // Go's encoding/json escapes the mark of an overflow.
                    // Either spelling reads back.
                    for field in ["json", "json_std"] {
                        let back = serde_json::from_str::<T>(r.get(field)).unwrap();
                        check(&r, field, back, r.get("bin"));
                    }
                }
                let (mut same, mut bare_differs) = (0, 0);
                for r in records(FILE, "json_in") {
                    let doc = r.bytes("in");
                    let shown = String::from_utf8_lossy(&doc).into_owned();
                    let got = serde_json::from_slice::<T>(&doc);
                    let want = expected(&r, "");

                    // null leaves a Go value as it was. Here that is what an
                    // Option is for.
                    if shown == "null" {
                        assert!(got.is_err(), "{FILE}:{} null", r.line);
                        assert!(serde_json::from_slice::<Option<T>>(&doc).unwrap().is_none());
                        continue;
                    }
                    let agrees = match (&got, &want) {
                        (Ok(got), Ok(want)) => b(*got) == *want,
                        (Err(_), Err(_)) => true,
                        _ => false,
                    };
                    if agrees {
                        same += 1;
                        continue;
                    }
                    // A string is read as Go reads it, always. A bare number
                    // is too, when it is one a JSON decoder can hand over
                    // whole: Go reads the text of any, where serde_json
                    // gives a float, or refuses what is not a JSON number.
                    let bare = !shown.trim_start().starts_with('"');
                    let proper = serde_json::from_slice::<serde_json::Value>(&doc).is_ok();
                    assert!(
                        bare && !(proper && float_safe(&shown)),
                        "{FILE}:{} {shown}: got {got:?}, want {want:?}",
                        r.line
                    );
                    // And it is never read as a different number without
                    // notice unless a float could not carry it.
                    if let (Ok(got), true) = (&got, float_safe(&shown)) {
                        panic!("{FILE}:{} {shown}: read as {got}", r.line);
                    }
                    bare_differs += 1;
                }
                assert!(same >= 80, "only {same} JSON readings agree");
                println!("{FILE}: {same} JSON readings agree, {bare_differs} bare numbers differ");
            }

            decimal_golden!(@messages $($message)?);

            #[test]
            fn sums() {
                for r in records(FILE, "sum") {
                    let vals: Vec<T> = r.get("in").split(',').filter(|s| !s.is_empty()).map(p).collect();
                    check(&r, "sum", T::sum(&vals), r.get("sum"));
                    check(&r, "iter sum", vals.iter().sum(), r.get("sum"));
                    check(&r, "avg", T::avg(&vals), r.get("avg"));
                }
            }
        }
    };
}

decimal_golden!(
    n128, numeric::n128::Numeric, "n128.tsv", places = 18,
    others = ["to_n192" => numeric::N192, "to_n256" => numeric::N256, "to_n384" => numeric::N384, "to_n512" => numeric::N512], message = N128
);
decimal_golden!(
    n192, numeric::n192::Numeric, "n192.tsv", places = 36,
    others = ["to_n128" => numeric::N128, "to_n256" => numeric::N256, "to_n384" => numeric::N384, "to_n512" => numeric::N512], message = N192
);
decimal_golden!(
    n256, numeric::n256::Numeric, "n256.tsv", places = 36,
    others = ["to_n128" => numeric::N128, "to_n192" => numeric::N192, "to_n384" => numeric::N384, "to_n512" => numeric::N512], message = N256
);
decimal_golden!(
    n384, numeric::n384::Numeric, "n384.tsv", places = 72,
    others = ["to_n128" => numeric::N128, "to_n192" => numeric::N192, "to_n256" => numeric::N256, "to_n512" => numeric::N512], message = N384
);
decimal_golden!(
    n512, numeric::n512::Numeric, "n512.tsv", places = 72,
    others = ["to_n128" => numeric::N128, "to_n192" => numeric::N192, "to_n256" => numeric::N256, "to_n384" => numeric::N384], message = N512
);
