//! The integers against an arbitrary-precision reference, and the laws
//! their arithmetic must keep.
//!
//! The same checks run for each type. They find out from the type what they
//! are testing, its size and whether it is signed.

mod common;

use common::{Rng, cases, laws};
use num_bigint::{BigInt, Sign};
use num_traits::{FromPrimitive, One, Signed, ToPrimitive, Zero};
use numeric::Error;

/// Characters for text that is mostly not a number: the printable ASCII
/// ones, with digits and signs repeated so that some of it is nearly one,
/// and letters, digits and marks from beyond ASCII.
const ANY_TEXT: &str = concat!(
    " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~",
    "0123456789+-0123456789+-",
    "\u{a0}\u{b1}\u{e9}\u{3a9}\u{660}\u{669}\u{966}\u{2212}\u{2014}\u{ff10}\u{ff19}\u{1d7d8}\u{1f600}\u{feff}",
);

macro_rules! int_suite {
    ($name:ident, $ty:ty, $narrower:expr) => {
        mod $name {
            use super::*;

            type T = $ty;

            fn min_value() -> BigInt {
                big(T::MIN)
            }

            fn max_value() -> BigInt {
                big(T::MAX)
            }

            fn modulus() -> BigInt {
                BigInt::one() << T::BITS
            }

            fn signed() -> bool {
                T::MIN != T::ZERO
            }

            fn in_range(v: &BigInt) -> bool {
                *v >= min_value() && *v <= max_value()
            }

            /// Returns `v` as the type holds it when it is out of range:
            /// reduced modulo two to the power of its size, into its range.
            fn wrap(v: &BigInt) -> BigInt {
                let m = modulus();
                let mut w = ((v % &m) + &m) % &m;
                if w > max_value() {
                    w -= m;
                }
                w
            }

            /// Returns the value `v`, which must be in range, read from its
            /// decimal text.
            fn from(v: &BigInt) -> T {
                let x: T = v.to_string().parse().unwrap_or_else(|e| panic!("{v}: {e}"));
                assert_eq!(big(x), *v);
                x
            }

            /// The value of `x`, worked out from its binary form alone.
            fn big(x: T) -> BigInt {
                let bytes = x.to_be_bytes();
                if signed() {
                    BigInt::from_signed_bytes_be(&bytes)
                } else {
                    BigInt::from_bytes_be(Sign::Plus, &bytes)
                }
            }

            /// Returns a value in range, of a random length in bits, with
            /// the values at the edges turning up often.
            fn random(r: &mut Rng) -> BigInt {
                match r.below(24) {
                    0 => return max_value(),
                    1 => return min_value(),
                    2 => return wrap(&BigInt::from(r.below(5) as i64 - 2)),
                    3 => return wrap(&(max_value() + BigInt::from(r.below(5) as i64 - 2))),
                    _ => {}
                }
                let mut v = BigInt::zero();
                for _ in 0..T::BITS / 64 {
                    let w = match r.below(6) {
                        0 => 0,
                        1 => u64::MAX,
                        _ => r.next_u64(),
                    };
                    v = (v << 64u32) + BigInt::from(w);
                }
                v >>= r.below(T::BITS as u64 + 1);
                if signed() && r.below(2) == 0 {
                    v = -v;
                }
                wrap(&v)
            }

            /// Returns a value whose 64-bit words sit at the edges where a
            /// long division has to correct its estimate: all ones, a lone
            /// top bit, one either side of those, and the small numbers.
            fn edgy(r: &mut Rng) -> BigInt {
                const EDGES: [u64; 12] = [
                    0,
                    1,
                    2,
                    u64::MAX,
                    u64::MAX - 1,
                    1 << 63,
                    (1 << 63) - 1,
                    (1 << 63) + 1,
                    1 << 32,
                    (1 << 32) - 1,
                    u32::MAX as u64 + 2,
                    0x5555_5555_5555_5555,
                ];
                let mut v = BigInt::zero();
                for _ in 0..T::BITS / 64 {
                    let w = match r.below(8) {
                        0 => r.next_u64(),
                        1 => 0,
                        _ => EDGES[r.below(EDGES.len() as u64) as usize],
                    };
                    v = (v << 64u32) + BigInt::from(w);
                }
                v >>= r.below(4) * 64;
                if signed() && r.below(2) == 0 {
                    v = -v;
                }
                wrap(&v)
            }

            #[test]
            fn division_at_the_edges_of_words() {
                let mut r = Rng::new(11);
                for _ in 0..cases(200_000) {
                    let (bx, by) = (edgy(&mut r), edgy(&mut r));
                    let (x, y) = (from(&bx), from(&by));
                    if by.is_zero() {
                        assert_eq!(x.checked_div_rem(y), None);
                        continue;
                    }
                    // Division in BigInt cuts toward zero, as it does here.
                    let (q, m) = (&bx / &by, &bx % &by);
                    let want = in_range(&q).then(|| (q.clone(), m.clone()));
                    let got = x.checked_div_rem(y).map(|(q, m)| (big(q), big(m)));
                    assert_eq!(got, want, "{bx} / {by}");
                    assert_eq!(x.checked_rem(y).map(big), Some(m), "{bx} % {by}");
                    // And the product of the two gives the first back.
                    let (p, over) = x.overflowing_mul(y);
                    assert_eq!((big(p), over), (wrap(&(&bx * &by)), !in_range(&(&bx * &by))), "{bx} * {by}");
                    if !over && !y.is_zero() {
                        assert_eq!(p.checked_div_rem(y), Some((x, T::ZERO)), "{bx} * {by} / {by}");
                    }
                }
            }

            #[test]
            fn size_and_limits() {
                assert_eq!(size_of::<T>(), T::BYTES);
                assert_eq!(T::BYTES * 8, T::BITS as usize);
                assert_eq!(big(T::MIN), min_value());
                assert_eq!(big(T::MAX), max_value());
                assert!(T::ZERO.is_zero());
                assert_eq!(T::ZERO, T::default());
                assert_eq!(T::ONE.to_string(), "1");
            }

            #[test]
            fn arithmetic() {
                let mut r = Rng::new(1);
                for _ in 0..cases(60_000) {
                    let (bx, by) = (random(&mut r), random(&mut r));
                    let (x, y) = (from(&bx), from(&by));
                    let check = |op: &str, got: (T, bool), want: BigInt| {
                        assert_eq!(
                            (big(got.0), got.1),
                            (wrap(&want), !in_range(&want)),
                            "{bx} {op} {by}"
                        );
                    };
                    let checked = |op: &str, got: Option<T>, want: BigInt| {
                        assert_eq!(got.map(big), in_range(&want).then_some(want), "checked {bx} {op} {by}");
                    };

                    check("+", x.overflowing_add(y), &bx + &by);
                    checked("+", x.checked_add(y), &bx + &by);
                    assert_eq!(big(x.wrapping_add(y)), wrap(&(&bx + &by)));
                    check("-", x.overflowing_sub(y), &bx - &by);
                    checked("-", x.checked_sub(y), &bx - &by);
                    assert_eq!(big(x.wrapping_sub(y)), wrap(&(&bx - &by)));
                    check("*", x.overflowing_mul(y), &bx * &by);
                    checked("*", x.checked_mul(y), &bx * &by);
                    assert_eq!(big(x.wrapping_mul(y)), wrap(&(&bx * &by)));
                    check("neg", x.overflowing_neg(), -&bx);
                    checked("neg", x.checked_neg(), -&bx);
                    assert_eq!(big(x.wrapping_neg()), wrap(&-&bx));
                    checked("abs", x.checked_abs(), bx.abs());
                    check("sum", T::overflowing_sum([x, y]), &bx + &by);
                    checked("sum", T::checked_sum([x, y]), &bx + &by);

                    if by.is_zero() {
                        assert_eq!(x.checked_div_rem(y), None);
                        assert_eq!(x.checked_div(y), None);
                        assert_eq!(x.checked_rem(y), None);
                    } else {
                        // Toward zero, the remainder taking the sign of the
                        // dividend. Only the smallest value over minus one
                        // is out of range, and its remainder is still zero.
                        let (wq, wm) = (&bx / &by, &bx % &by);
                        let fits = in_range(&wq);
                        assert_eq!(
                            x.checked_div_rem(y).map(|(q, m)| (big(q), big(m))),
                            fits.then(|| (wq.clone(), wm.clone())),
                            "{bx} / {by}"
                        );
                        checked("/", x.checked_div(y), wq);
                        assert_eq!(x.checked_rem(y).map(big), Some(wm), "{bx} % {by}");
                    }

                    assert_eq!(x.cmp(&y), bx.cmp(&by));
                    assert_eq!(x == y, bx == by);
                    assert_eq!(x < y, bx < by);
                    assert_eq!(x <= y, bx <= by);
                    assert_eq!(x > y, bx > by);
                    assert_eq!(x >= y, bx >= by);
                    assert_eq!(big(x.min(y)), (&bx).min(&by).clone());
                    assert_eq!(big(x.max(y)), (&bx).max(&by).clone());
                    assert_eq!(x.is_zero(), bx.is_zero());
                    assert_eq!(x.signum(), bx.signum().to_i32().unwrap());
                    assert_eq!(x.is_negative(), bx.is_negative());
                    assert_eq!(x.is_positive(), bx.is_positive());

                    assert_eq!(big(x & y), &bx & &by);
                    assert_eq!(big(x | y), &bx | &by);
                    assert_eq!(big(x ^ y), &bx ^ &by);
                    assert_eq!(big(!x), wrap(&!&bx)); // -x - 1, which for an unsigned type wraps
                    let n = r.below(T::BITS as u64 + 70) as u32;
                    assert_eq!(big(x << n), wrap(&(&bx << n)), "{bx} << {n}");
                    assert_eq!(big(x.unbounded_shl(n)), wrap(&(&bx << n)));
                    assert_eq!(big(x >> n), &bx >> n, "{bx} >> {n}");
                    assert_eq!(big(x.unbounded_shr(n)), &bx >> n);
                    let i = r.below(T::BITS as u64 + 10) as u32;
                    let want_bit = i < T::BITS && (((&bx % modulus()) + modulus()) >> i) % 2u32 == BigInt::one();
                    assert_eq!(x.bit(i), want_bit, "bit {i} of {bx}");
                    let tz = if bx.is_zero() {
                        T::BITS
                    } else {
                        bx.trailing_zeros().unwrap() as u32
                    };
                    assert_eq!(x.bit_len() as u64, bx.bits(), "bit_len of {bx}");
                    assert_eq!(x.trailing_zeros(), tz, "trailing_zeros of {bx}");
                }
            }

            #[test]
            fn pow() {
                let mut r = Rng::new(2);
                for _ in 0..cases(20_000) {
                    let mut bx = random(&mut r);
                    if r.below(2) == 0 {
                        bx = BigInt::from(r.below(41) as i64 - 20);
                        if !signed() {
                            bx = bx.abs();
                        }
                    }
                    let exp = r.below(70) as u32;
                    let want = bx.pow(exp);
                    let x = from(&bx);
                    assert_eq!(
                        x.overflowing_pow(exp),
                        (from(&wrap(&want)), !in_range(&want)),
                        "{bx} to the power {exp}"
                    );
                    assert_eq!(x.checked_pow(exp).map(big), in_range(&want).then_some(want));
                }
                assert_eq!(T::ZERO.checked_pow(0), Some(T::ONE));
            }

            #[test]
            fn sum_reports_a_running_overflow() {
                assert_eq!(T::checked_sum([T::MAX, T::ONE]), None);
                assert!(T::overflowing_sum([T::MAX, T::ONE]).1);
                assert_eq!(T::checked_sum([]), Some(T::ZERO));
                assert_eq!(T::overflowing_sum([]), (T::ZERO, false));
                let three = T::checked_sum([T::ONE, T::ONE, T::ONE]).unwrap();
                assert_eq!(three.to_string(), "3");
                assert_eq!([T::ONE, T::ONE, T::ONE].iter().sum::<T>(), three);
                assert_eq!([three, three].into_iter().product::<T>().to_string(), "9");
            }

            #[test]
            fn conversions() {
                let mut r = Rng::new(3);
                for _ in 0..cases(60_000) {
                    let mut bx = random(&mut r);
                    if r.below(3) == 0 {
                        let v = (r.next_u64() >> r.below(64)) as i64;
                        bx = BigInt::from(if r.below(2) == 0 { v } else { v.wrapping_neg() });
                        if !signed() {
                            bx = bx.abs();
                        }
                    }
                    let x = from(&bx);
                    assert_eq!(i64::try_from(x).ok(), bx.to_i64(), "i64 of {bx}");
                    assert_eq!(u64::try_from(x).ok(), bx.to_u64(), "u64 of {bx}");
                    assert_eq!(i32::try_from(x).ok(), bx.to_i32(), "i32 of {bx}");
                    assert_eq!(u8::try_from(x).ok(), bx.to_u8(), "u8 of {bx}");
                    let narrower: fn(T, &BigInt) = $narrower;
                    narrower(x, &bx);

                    // The nearest float64 is the one the standard library
                    // reads from the digits, which rounds correctly at any
                    // length. The reference integers are not used for this:
                    // their own conversion looks at one bit of each lower
                    // word when it rounds, and so sends a value just past
                    // half way down when those bits are zero.
                    let f = x.to_f64();
                    let nearest: f64 = bx.to_string().parse().unwrap();
                    assert_eq!(f.to_bits(), nearest.to_bits(), "f64 of {bx}");
                    // A float64 comes back as the integer it holds.
                    let held = BigInt::from_f64(f).unwrap();
                    assert_eq!(T::from_f64(f).map(big), in_range(&held).then_some(held), "from_f64({f:e})");

                    assert_eq!(x.to_string(), bx.to_string());
                    assert_eq!(format!("{x:?}"), bx.to_string());
                    let plus = format!("+{}", bx.abs());
                    if !bx.is_negative() {
                        assert_eq!(T::from_ascii(plus.as_bytes()), Ok(x));
                    }

                    // The binary form is the value in two's complement,
                    // most significant byte first.
                    let bin = x.to_be_bytes();
                    let unsigned = ((&bx % modulus()) + modulus()) % modulus();
                    let (_, mut want) = unsigned.to_bytes_be();
                    while want.len() < T::BYTES {
                        want.insert(0, 0);
                    }
                    assert_eq!(bin.as_slice(), want.as_slice(), "{bx} in binary");
                    assert_eq!(T::from_be_bytes(bin), x);
                    assert_eq!(T::try_from(bin.as_slice()), Ok(x));
                    assert_eq!(T::from(bin), x);
                    assert_eq!(<[u8; T::BYTES]>::from(x), bin);
                }
            }

            #[test]
            fn from_smaller_types() {
                for v in [0i64, 1, -1, 42, -42, i64::MAX, i64::MIN] {
                    let got = T::try_from(v).ok().map(big);
                    assert_eq!(got, (signed() || v >= 0).then(|| BigInt::from(v)), "from {v}");
                }
                for v in [0u64, 1, i64::MAX as u64, i64::MAX as u64 + 1, u64::MAX] {
                    assert_eq!(big(T::from(v)), BigInt::from(v));
                }
                assert_eq!(big(T::from(7u8)), BigInt::from(7));
                assert_eq!(big(T::from(7u16)), BigInt::from(7));
                assert_eq!(big(T::from(7u32)), BigInt::from(7));

                let top = 2f64.powi(T::BITS as i32);
                for f in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, top, -top * 2.0] {
                    assert_eq!(T::from_f64(f), None, "from_f64({f})");
                }
                for (f, want) in [
                    (0.0, "0"),
                    (0.99, "0"),
                    (-0.99, "0"),
                    (1.0, "1"),
                    (2.5, "2"),
                    (1e15 + 0.5, "1000000000000000"),
                    (2f64.powi(70), "1180591620717411303424"),
                ] {
                    assert_eq!(T::from_f64(f).map(|x| x.to_string()).as_deref(), Some(want), "from_f64({f})");
                }
                let below = T::from_f64(-2.5).map(|x| x.to_string());
                assert_eq!(below.as_deref(), signed().then_some("-2"));
            }

            #[test]
            fn parse() {
                let (lo, hi) = (min_value().to_string(), max_value().to_string());
                for ok in ["0", "+0", "-0", "7", "+7", "0007", hi.as_str(), lo.as_str()] {
                    let want: BigInt = ok.parse().unwrap();
                    assert_eq!(ok.parse::<T>().map(big), Ok(want.clone()), "{ok:?}");
                    assert_eq!(T::from_ascii(ok.as_bytes()).map(big), Ok(want), "{ok:?}");
                }
                let above = (max_value() + BigInt::one()).to_string();
                let below = (min_value() - BigInt::one()).to_string();
                let longer = format!("{hi}0");
                for (bad, want) in [
                    ("", Error::NoDigitsInInput),
                    ("+", Error::NoDigitsInInput),
                    ("-", Error::NoDigitsInInput),
                    ("1.0", Error::InvalidCharacter),
                    ("1 2", Error::InvalidCharacter),
                    ("1e3", Error::InvalidCharacter),
                    ("0x10", Error::InvalidCharacter),
                    ("--1", Error::InvalidCharacter),
                    ("1_000", Error::InvalidCharacter),
                    ("NaN", Error::InvalidCharacter),
                    (above.as_str(), Error::IntegerOutOfRange),
                    (below.as_str(), Error::IntegerOutOfRange),
                    (longer.as_str(), Error::IntegerOutOfRange),
                ] {
                    assert_eq!(bad.parse::<T>(), Err(want), "{bad:?}");
                    assert_eq!(T::from_ascii(bad.as_bytes()), Err(want), "{bad:?}");
                }
                assert!(T::from_ascii(&[0u8; 500]).is_err());
                for n in [0, T::BYTES - 1, T::BYTES + 1] {
                    assert_eq!(T::try_from(vec![0u8; n].as_slice()), Err(Error::InvalidBinary), "{n} bytes");
                }
            }

            #[test]
            fn errors_read_as_the_go_module_writes_them() {
                assert_eq!(Error::NoDigitsInInput.to_string(), "no digits in input");
                assert_eq!(Error::InvalidCharacter.to_string(), "invalid character");
                assert_eq!(
                    Error::IntegerOutOfRange.to_string(),
                    "integer value out of range for the numeric type"
                );
                assert_eq!(Error::InvalidBinary.to_string(), "invalid numeric binary encoding");
                let boxed: Box<dyn std::error::Error> = Box::new("x".parse::<T>().unwrap_err());
                assert_eq!(boxed.to_string(), "invalid character");
            }

            #[test]
            fn format() {
                let mut r = Rng::new(4);
                for _ in 0..cases(10_000) {
                    let bx = random(&mut r);
                    let x = from(&bx);
                    let (got, want) = match r.below(12) {
                        0 => (format!("{x}"), format!("{bx}")),
                        1 => (format!("{x:+}"), format!("{bx:+}")),
                        2 => (format!("{x:x}"), format!("{bx:x}")),
                        3 => (format!("{x:X}"), format!("{bx:X}")),
                        4 => (format!("{x:#x}"), format!("{bx:#x}")),
                        5 => (format!("{x:90}"), format!("{bx:90}")),
                        6 => (format!("{x:<90}|"), format!("{bx:<90}|")),
                        7 => (format!("{x:090}"), format!("{bx:090}")),
                        8 => (format!("{x:+085}"), format!("{bx:+085}")),
                        9 => (format!("{x:#070x}"), format!("{bx:#070x}")),
                        10 => (format!("{x:*^50}"), format!("{bx:*^50}")),
                        _ => (format!("{x:#X}"), format!("{bx:#X}")),
                    };
                    assert_eq!(got, want, "{bx}");
                }
                let x = T::from(42u8);
                assert_eq!(format!("{x:?}|{x:5}|{x:<5}|{x:05}|{x:x}"), "42|   42|42   |00042|2a");
            }

            #[test]
            fn operators() {
                let (a, b) = (T::from(17u8), T::from(5u8));
                assert_eq!((a + b).to_string(), "22");
                assert_eq!((a - b).to_string(), "12");
                assert_eq!((a * b).to_string(), "85");
                assert_eq!((a / b).to_string(), "3");
                assert_eq!((a % b).to_string(), "2");
                let mut c = a;
                c += b;
                c -= T::ONE;
                c *= b;
                c /= T::from(3u8);
                c %= T::from(100u8);
                assert_eq!(c.to_string(), "35");
                c &= T::from(0b110u8);
                c |= T::ONE;
                c ^= T::from(0b1000u8);
                c <<= 4;
                c >>= 1;
                assert_eq!(c.to_string(), "88");
            }

            #[test]
            #[should_panic(expected = "attempt to add with overflow")]
            fn add_panics_out_of_range() {
                let _ = T::MAX + T::ONE;
            }

            #[test]
            #[should_panic(expected = "attempt to subtract with overflow")]
            fn sub_panics_out_of_range() {
                let _ = T::MIN - T::ONE;
            }

            #[test]
            #[should_panic(expected = "attempt to multiply with overflow")]
            fn mul_panics_out_of_range() {
                let _ = T::MAX * T::from(2u8);
            }

            #[test]
            #[should_panic(expected = "attempt to divide by zero")]
            fn div_panics_for_zero() {
                let _ = T::ONE / T::ZERO;
            }

            #[test]
            #[should_panic(expected = "divisor of zero")]
            fn rem_panics_for_zero() {
                let _ = T::ONE % T::ZERO;
            }

            /// Any value, with the ends of the range and the small ones
            /// turning up often.
            fn value(r: &mut Rng) -> T {
                match r.below(8) {
                    0..=2 => T::from_be_bytes(r.bytes()),
                    3..=5 => T::from_be_bytes(r.bytes()) >> (r.below(u64::from(T::BITS)) as u32),
                    6 => [T::MIN, T::MAX][r.below(2) as usize],
                    _ => [T::ZERO, T::ONE][r.below(2) as usize],
                }
            }

            laws! {
                fn wrapping_arithmetic_is_a_ring(a in value, b in value, c in value) {
                    assert_eq!(a.wrapping_add(b), b.wrapping_add(a));
                    assert_eq!(a.wrapping_mul(b), b.wrapping_mul(a));
                    assert_eq!(a.wrapping_add(b).wrapping_add(c), a.wrapping_add(b.wrapping_add(c)));
                    assert_eq!(a.wrapping_mul(b).wrapping_mul(c), a.wrapping_mul(b.wrapping_mul(c)));
                    assert_eq!(a.wrapping_mul(b.wrapping_add(c)), a.wrapping_mul(b).wrapping_add(a.wrapping_mul(c)));
                    assert_eq!(a.wrapping_add(T::ZERO), a);
                    assert_eq!(a.wrapping_mul(T::ONE), a);
                    assert_eq!(a.wrapping_add(a.wrapping_neg()), T::ZERO);
                    assert_eq!(a.wrapping_sub(b), a.wrapping_add(b.wrapping_neg()));
                }

                fn checked_agrees_with_overflowing(a in value, b in value) {
                    let (v, over) = a.overflowing_add(b);
                    assert_eq!(a.checked_add(b), (!over).then_some(v));
                    assert_eq!(a.wrapping_add(b), v);
                    let (v, over) = a.overflowing_sub(b);
                    assert_eq!(a.checked_sub(b), (!over).then_some(v));
                    let (v, over) = a.overflowing_mul(b);
                    assert_eq!(a.checked_mul(b), (!over).then_some(v));
                    let (v, over) = a.overflowing_neg();
                    assert_eq!(a.checked_neg(), (!over).then_some(v));
                }

                fn addition_and_subtraction_undo_each_other(a in value, b in value) {
                    if let Some(sum) = a.checked_add(b) {
                        assert_eq!(sum.checked_sub(b), Some(a));
                    }
                    if let Some(diff) = a.checked_sub(b) {
                        assert_eq!(diff.checked_add(b), Some(a));
                    }
                }

                fn division_gives_back_the_dividend(a in value, b in value) {
                    match a.checked_div_rem(b) {
                        Some((q, m)) => {
                            assert_eq!(q.checked_mul(b).and_then(|p| p.checked_add(m)), Some(a));
                            assert!(m.is_zero() || m.is_negative() == a.is_negative());
                            assert!(m.unsigned_abs_for_test() < b.unsigned_abs_for_test());
                            assert_eq!(a.checked_div(b), Some(q));
                            assert_eq!(a.checked_rem(b), Some(m));
                        }
                        None => assert!(b.is_zero() || (a == T::MIN && b.checked_add(T::ONE) == Some(T::ZERO))),
                    }
                }

                fn order_is_total_and_agrees_with_subtraction(a in value, b in value, c in value) {
                    assert_eq!(a.cmp(&b), b.cmp(&a).reverse());
                    if a <= b && b <= c {
                        assert!(a <= c);
                    }
                    if let Some(diff) = a.checked_sub(b) {
                        assert_eq!(diff.signum(), a.cmp(&b) as i32);
                    }
                    assert_eq!(a.min(b).max(a.max(b)), a.max(b));
                }

                fn text_and_bytes_round_trip(a in value) {
                    assert_eq!(a.to_string().parse::<T>(), Ok(a));
                    assert_eq!(T::from_be_bytes(a.to_be_bytes()), a);
                    assert_eq!(T::try_from(a.to_be_bytes().as_slice()), Ok(a));
                }

                fn bytes_order_as_values_do_for_one_sign(a in value, b in value) {
                    if a.is_negative() == b.is_negative() {
                        assert_eq!(a.to_be_bytes().cmp(&b.to_be_bytes()), a.cmp(&b));
                    }
                }

                fn shifts_are_powers_of_two(a in value, n in |r: &mut Rng| r.below(140) as u32) {
                    let two = T::from(2u8);
                    if n < T::BITS - 1 {
                        assert_eq!(a << n, a.wrapping_mul(two.overflowing_pow(n).0));
                    }
                    assert_eq!((a << n) >> n << n, a << n);
                    if n >= T::BITS {
                        assert_eq!(a << n, T::ZERO);
                        assert_eq!(a >> n, if a.is_negative() { !T::ZERO } else { T::ZERO });
                    }
                }

                fn parsing_never_panics(s in |r: &mut Rng| r.text(ANY_TEXT, 60)) {
                    let _ = s.parse::<T>();
                    let _ = T::from_ascii(s.as_bytes());
                }

                fn parsing_accepts_exactly_the_decimal_integers(s in |r: &mut Rng| format!("{}{}", ["", "", "-", "+"][r.below(4) as usize], r.text("0123456789", 45))) {
                    let digits = s.trim_start_matches(['+', '-']);
                    let want = if digits.is_empty() {
                        Err(Error::NoDigitsInInput)
                    } else {
                        let v: BigInt = s.trim_start_matches('+').parse().unwrap();
                        if in_range(&v) { Ok(v) } else { Err(Error::IntegerOutOfRange) }
                    };
                    assert_eq!(s.parse::<T>().map(big), want);
                }
            }

            /// The magnitude, for comparing a remainder with a divisor
            /// whatever their signs.
            trait Magnitude {
                fn unsigned_abs_for_test(self) -> BigInt;
            }

            impl Magnitude for T {
                fn unsigned_abs_for_test(self) -> BigInt {
                    big(self).abs()
                }
            }
        }
    };
}

int_suite!(signed128, numeric::I128, |x, bx| {
    assert_eq!(BigInt::from(i128::from(x)), *bx);
    assert_eq!(numeric::I128::new(x.get()), x);
});
int_suite!(unsigned128, numeric::U128, |x, bx| {
    assert_eq!(BigInt::from(u128::from(x)), *bx);
    assert_eq!(numeric::U128::new(x.get()), x);
});
int_suite!(signed256, numeric::I256, |x, bx| {
    // The narrower types take the value when it fits them, and give it back.
    assert_eq!(i128::try_from(x).ok(), bx.to_i128(), "i128 of {bx}");
    assert_eq!(u128::try_from(x).ok(), bx.to_u128(), "u128 of {bx}");
    let narrow = numeric::I128::try_from(x).ok();
    assert_eq!(narrow.map(|v| v.get()), bx.to_i128());
    if let Some(v) = narrow {
        assert_eq!(numeric::I256::from(v), x);
        assert_eq!(numeric::I256::from(v.get()), x);
    }
    let narrow = numeric::U128::try_from(x).ok();
    assert_eq!(narrow.map(|v| v.get()), bx.to_u128());
    if let Some(v) = narrow {
        assert_eq!(numeric::I256::from(v), x);
        assert_eq!(numeric::I256::from(v.get()), x);
    }
    let unsigned = numeric::U256::try_from(x).ok();
    assert_eq!(unsigned.is_some(), !bx.is_negative());
    if let Some(v) = unsigned {
        assert_eq!(v.to_string(), bx.to_string());
        assert_eq!(numeric::I256::try_from(v), Ok(x));
    }
    assert_eq!(x.cast_unsigned().cast_signed(), x);
});
int_suite!(unsigned256, numeric::U256, |x, bx| {
    assert_eq!(i128::try_from(x).ok(), bx.to_i128(), "i128 of {bx}");
    assert_eq!(u128::try_from(x).ok(), bx.to_u128(), "u128 of {bx}");
    let narrow = numeric::U128::try_from(x).ok();
    assert_eq!(narrow.map(|v| v.get()), bx.to_u128());
    if let Some(v) = narrow {
        assert_eq!(numeric::U256::from(v), x);
        assert_eq!(numeric::U256::from(v.get()), x);
    }
    let narrow = numeric::I128::try_from(x).ok();
    assert_eq!(narrow.map(|v| v.get()), bx.to_i128());
    if let Some(v) = narrow {
        assert_eq!(numeric::U256::try_from(v), Ok(x));
        assert_eq!(numeric::U256::try_from(v.get()), Ok(x));
    }
    let signed = numeric::I256::try_from(x).ok();
    assert_eq!(signed.is_some(), bx.bits() < 256);
    if let Some(v) = signed {
        assert_eq!(v.to_string(), bx.to_string());
        assert_eq!(numeric::U256::try_from(v), Ok(x));
    }
    assert_eq!(x.cast_signed().cast_unsigned(), x);
    assert_eq!(numeric::U256::from_words(x.words()), x);
});

mod signed_only {
    use numeric::{Error, I128, U128};

    #[test]
    fn one_past_the_largest_wraps_to_the_smallest() {
        assert_eq!(I128::MAX.checked_add(I128::ONE), None);
        assert_eq!(I128::MAX.overflowing_add(I128::ONE), (I128::MIN, true));
    }

    #[test]
    fn the_smallest_value_has_no_negation_in_range() {
        assert!(I128::MIN.is_negative());
        assert_eq!(I128::MIN.checked_neg(), None);
        assert_eq!(I128::MIN.checked_abs(), None);
        assert_eq!(I128::MIN.wrapping_neg(), I128::MIN);
        assert_eq!(
            I128::MIN.unsigned_abs().to_string(),
            "170141183460469231731687303715884105728"
        );
        assert_eq!(I128::MIN.checked_div(I128::from(-1)), None);
        assert_eq!(I128::MIN.checked_rem(I128::from(-1)), Some(I128::ZERO));
        assert_eq!(I128::MIN % I128::from(-1), I128::ZERO);
    }

    #[test]
    fn negation_and_absolute_value() {
        assert_eq!(I128::from(5).checked_neg(), Some(I128::from(-5)));
        assert_eq!(-I128::from(5), I128::from(-5));
        assert_eq!(I128::from(-5).wrapping_neg(), I128::from(5));
        assert_eq!(I128::from(-5).checked_abs(), Some(I128::from(5)));
        assert_eq!(!I128::ZERO, I128::from(-1));
        assert_eq!(!I128::from(5), I128::from(-6));
    }

    #[test]
    #[should_panic(expected = "attempt to negate with overflow")]
    fn negating_the_smallest_value_panics() {
        let _ = -I128::MIN;
    }

    #[test]
    #[should_panic(expected = "attempt to divide with overflow")]
    fn dividing_the_smallest_value_by_minus_one_panics() {
        let _ = I128::MIN / I128::from(-1);
    }

    #[test]
    fn division_truncates_toward_zero() {
        let (q, r) = I128::from(-17).checked_div_rem(I128::from(5)).unwrap();
        assert_eq!((q, r), (I128::from(-3), I128::from(-2)));
        assert_eq!(I128::from(-17) >> 2, I128::from(-5));
        assert_eq!(I128::from(-17).signum(), -1);
    }

    #[test]
    fn hexadecimal_is_the_magnitude_after_the_sign() {
        let x = I128::from(-255);
        assert_eq!(
            format!("{x:x}|{x:X}|{x:#x}|{x:#010x}|{x:6x}"),
            "-ff|-FF|-0xff|-0x00000ff|   -ff"
        );
        assert_eq!(
            format!("{:x}", x.cast_unsigned()),
            "ffffffffffffffffffffffffffffff01"
        );
        assert_eq!(
            format!("{:x}", I128::MIN),
            "-80000000000000000000000000000000"
        );
    }

    #[test]
    fn to_and_from_the_unsigned_type() {
        assert_eq!(I128::try_from(U128::from(42u8)), Ok(I128::from(42)));
        assert_eq!(I128::try_from(U128::MAX), Err(Error::IntegerOutOfRange));
        assert_eq!(U128::MAX.cast_signed(), I128::from(-1));
        assert_eq!(U128::try_from(I128::from(42)), Ok(U128::from(42u8)));
        assert_eq!(
            U128::try_from(I128::from(-1)),
            Err(Error::IntegerOutOfRange)
        );
        assert_eq!(I128::from(-1).cast_unsigned(), U128::MAX);
        assert_eq!(I128::try_from(u128::MAX), Err(Error::IntegerOutOfRange));
        assert_eq!(
            u128::try_from(I128::from(-1)),
            Err(Error::IntegerOutOfRange)
        );
    }
}

mod unsigned_only {
    use numeric::U128;

    #[test]
    fn there_is_nothing_below_zero() {
        assert_eq!(U128::MAX.checked_add(U128::ONE), None);
        assert_eq!(U128::MAX.wrapping_add(U128::ONE), U128::ZERO);
        assert_eq!(U128::MIN, U128::ZERO);
        assert_eq!(U128::from(5u8).checked_neg(), None);
        assert_eq!(U128::ZERO.checked_neg(), Some(U128::ZERO));
        assert_eq!(U128::ONE.wrapping_neg(), U128::MAX);
        assert_eq!(U128::from(5u8).checked_abs(), Some(U128::from(5u8)));
        assert!(!U128::MAX.is_negative());
        assert_eq!(!U128::ZERO, U128::MAX);
    }

    #[test]
    fn words() {
        assert_eq!(U128::from_words(1, 0).to_string(), "18446744073709551616");
        let x: U128 = "18446744073709551617".parse().unwrap();
        assert_eq!(x.words(), (1, 1));
        assert_eq!(U128::from_words(u64::MAX, u64::MAX), U128::MAX);
    }
}

mod wide {
    use numeric::{Error, I128, I256, U128, U256};

    const TWO_255: &str =
        "57896044618658097711785492504343953926634992332820282019728792003956564819968";
    const TWO_256_LESS_1: &str =
        "115792089237316195423570985008687907853269984665640564039457584007913129639935";

    #[test]
    fn the_limits_are_those_of_256_bits() {
        assert_eq!(U256::MAX.to_string(), TWO_256_LESS_1);
        assert_eq!(I256::MIN.to_string(), format!("-{TWO_255}"));
        assert_eq!(I256::MIN.unsigned_abs().to_string(), TWO_255);
        assert_eq!(I256::MAX.checked_add(I256::ONE), None);
        assert_eq!(I256::MAX.overflowing_add(I256::ONE), (I256::MIN, true));
        assert_eq!(U256::MAX.wrapping_add(U256::ONE), U256::ZERO);
        assert_eq!(U256::ONE.wrapping_neg(), U256::MAX);
        assert_eq!(U256::from(5u8).checked_neg(), None);
        assert_eq!(U256::ZERO.checked_neg(), Some(U256::ZERO));
        assert_eq!(!U256::ZERO, U256::MAX);
        assert_eq!(!I256::ZERO, I256::from(-1));
    }

    #[test]
    fn the_smallest_value_has_no_negation_in_range() {
        assert_eq!(I256::MIN.checked_neg(), None);
        assert_eq!(I256::MIN.checked_abs(), None);
        assert_eq!(I256::MIN.wrapping_neg(), I256::MIN);
        assert_eq!(I256::MIN.overflowing_neg(), (I256::MIN, true));
        let minus_one = I256::from(-1);
        assert_eq!(I256::MIN.checked_div(minus_one), None);
        assert_eq!(I256::MIN.checked_div_rem(minus_one), None);
        assert_eq!(I256::MIN.checked_rem(minus_one), Some(I256::ZERO));
        assert_eq!(I256::MIN % minus_one, I256::ZERO);
        assert_eq!(I256::MIN.checked_mul(minus_one), None);
        assert_eq!(I256::MIN.overflowing_mul(minus_one), (I256::MIN, true));
        assert_eq!(I256::MIN.checked_mul(I256::ONE), Some(I256::MIN));
        assert_eq!(
            I256::MIN.checked_div(I256::from(2)).map(|v| v.to_string()),
            Some(
                "-28948022309329048855892746252171976963317496166410141009864396001978282409984"
                    .to_string()
            )
        );
    }

    #[test]
    fn division_cuts_toward_zero() {
        let (seven, two) = (I256::from(7), I256::from(2));
        assert_eq!(seven.checked_div_rem(two), Some((I256::from(3), I256::ONE)));
        assert_eq!(
            (-seven).checked_div_rem(two),
            Some((I256::from(-3), I256::from(-1)))
        );
        assert_eq!(
            seven.checked_div_rem(-two),
            Some((I256::from(-3), I256::ONE))
        );
        assert_eq!(
            (-seven).checked_div_rem(-two),
            Some((I256::from(3), I256::from(-1)))
        );
        assert_eq!(seven.checked_div_rem(I256::ZERO), None);
        assert_eq!(U256::from(7u8).checked_rem(U256::ZERO), None);
    }

    #[test]
    fn shifts_past_the_width() {
        let x = U256::MAX;
        assert_eq!(x << 256, U256::ZERO);
        assert_eq!(x >> 256, U256::ZERO);
        assert_eq!(x << 1000, U256::ZERO);
        assert_eq!((x >> 255).to_string(), "1");
        assert_eq!((U256::ONE << 255).to_string(), TWO_255);
        assert_eq!(U256::ONE << 0, U256::ONE);
        // A signed shift down keeps the sign, so it rounds down.
        assert_eq!(I256::from(-5) >> 1, I256::from(-3));
        assert_eq!(I256::from(-5) >> 256, I256::from(-1));
        assert_eq!(I256::from(5) >> 256, I256::ZERO);
        assert_eq!(I256::MIN >> 255, I256::from(-1));
        assert_eq!(I256::ONE << 255, I256::MIN);
        assert_eq!(I256::from(-1) << 256, I256::ZERO);
        for n in [0u32, 1, 63, 64, 65, 127, 128, 129, 191, 192, 193, 255] {
            assert_eq!((U256::ONE << n) >> n, U256::ONE, "{n}");
            assert_eq!((U256::ONE << n).trailing_zeros(), n);
            assert_eq!((U256::ONE << n).bit_len(), n + 1);
            assert!((U256::ONE << n).bit(n));
            assert_eq!((I256::MIN >> n).bit_len(), 256 - n);
        }
        assert_eq!(U256::ZERO.trailing_zeros(), 256);
        assert!(!U256::MAX.bit(256));
        assert!(I256::from(-1).bit(255));
    }

    #[test]
    fn powers() {
        let two = U256::from(2u8);
        assert_eq!(two.checked_pow(255).unwrap().to_string(), TWO_255);
        assert_eq!(two.checked_pow(256), None);
        assert_eq!(two.overflowing_pow(256), (U256::ZERO, true));
        assert_eq!(U256::ZERO.checked_pow(0), Some(U256::ONE));
        assert_eq!(U256::MAX.checked_pow(1), Some(U256::MAX));
        // 16^64 is one past the type, and its low bits are zero, so only the
        // range flag says so.
        assert_eq!(U256::from(16u8).overflowing_pow(64), (U256::ZERO, true));
        assert_eq!(U256::from(16u8).overflowing_pow(65), (U256::ZERO, true));

        let minus_two = I256::from(-2);
        assert_eq!(minus_two.checked_pow(255), Some(I256::MIN));
        assert_eq!(minus_two.checked_pow(256), None);
        assert_eq!(I256::from(2).checked_pow(255), None);
        assert_eq!(I256::from(2).overflowing_pow(255), (I256::MIN, true));
        assert_eq!(I256::from(-3).checked_pow(3), Some(I256::from(-27)));
        assert_eq!(I256::from(-3).checked_pow(4), Some(I256::from(81)));
    }

    #[test]
    fn formatting_follows_the_native_integers() {
        let x = I256::from(-255);
        assert_eq!(format!("{x}"), "-255");
        assert_eq!(format!("{x:?}"), "-255");
        assert_eq!(format!("{x:>8}"), "    -255");
        assert_eq!(format!("{x:<8}|"), "-255    |");
        assert_eq!(format!("{x:08}"), "-0000255");
        assert_eq!(format!("{:+}", I256::from(255)), "+255");
        assert_eq!(format!("{x:x}"), "-ff");
        assert_eq!(format!("{x:#X}"), "-0xFF");
        assert_eq!(format!("{:x}", x.cast_unsigned()), "f".repeat(62) + "01");
        assert_eq!(format!("{:#x}", U256::from(255u8)), "0xff");
        assert_eq!(format!("{:x}", U256::ZERO), "0");
        assert_eq!(format!("{:X}", U256::MAX), "F".repeat(64));
        assert_eq!(format!("{:x}", I256::MIN), format!("-8{}", "0".repeat(63)));

        // Values either side of where the machine's own integers stop.
        for text in [
            "170141183460469231731687303715884105727",
            "170141183460469231731687303715884105728",
            "340282366920938463463374607431768211455",
            "340282366920938463463374607431768211456",
            "10000000000000000000",
            "100000000000000000000000000000000000000",
            "99999999999999999999999999999999999999",
            "1000000000000000000000000000000000000000000000000000000000",
            TWO_255,
        ] {
            let u: U256 = text.parse().unwrap();
            assert_eq!(u.to_string(), text);
            assert_eq!(format!("{u:>80}"), format!("{text:>80}"));
            let i: I256 = format!("-{text}").parse().unwrap();
            assert_eq!(i.to_string(), format!("-{text}"));
            assert_eq!(format!("{i:085}"), format!("-{text:0>84}"));
        }
    }

    #[test]
    fn text_is_read_as_the_go_module_reads_it() {
        assert_eq!("-0".parse::<U256>(), Ok(U256::ZERO));
        assert_eq!("-1".parse::<U256>(), Err(Error::IntegerOutOfRange));
        assert_eq!("+-1".parse::<U256>(), Err(Error::InvalidCharacter));
        assert_eq!("--1".parse::<I256>(), Err(Error::InvalidCharacter));
        assert_eq!(TWO_255.parse::<I256>(), Err(Error::IntegerOutOfRange));
        assert_eq!(format!("-{TWO_255}").parse::<I256>(), Ok(I256::MIN));
        assert_eq!(
            format!("{TWO_256_LESS_1}0").parse::<U256>(),
            Err(Error::IntegerOutOfRange)
        );
        // Wrong in two ways: the first to be met is the one reported.
        assert_eq!(
            format!("{}x", "9".repeat(76)).parse::<U256>(),
            Err(Error::InvalidCharacter)
        );
        assert_eq!(
            format!("{}x", "9".repeat(96)).parse::<U256>(),
            Err(Error::IntegerOutOfRange)
        );
    }

    #[test]
    fn the_sizes_convert() {
        assert_eq!(I256::from(I128::MIN).to_string(), I128::MIN.to_string());
        assert_eq!(I256::from(U128::MAX).to_string(), U128::MAX.to_string());
        assert_eq!(U256::from(U128::MAX).to_string(), U128::MAX.to_string());
        assert_eq!(
            U256::try_from(I128::from(-1)),
            Err(Error::IntegerOutOfRange)
        );
        assert_eq!(I128::try_from(I256::from(I128::MIN)), Ok(I128::MIN));
        assert_eq!(
            I128::try_from(I256::from(I128::MIN) - I256::ONE),
            Err(Error::IntegerOutOfRange)
        );
        assert_eq!(
            U128::try_from(U256::from(U128::MAX) + U256::ONE),
            Err(Error::IntegerOutOfRange)
        );
        assert_eq!(
            U128::try_from(I256::from(-1)),
            Err(Error::IntegerOutOfRange)
        );
        assert_eq!(I256::try_from(U256::MAX), Err(Error::IntegerOutOfRange));
        assert_eq!(U256::try_from(I256::MIN), Err(Error::IntegerOutOfRange));
        assert_eq!(I256::from(-1).cast_unsigned(), U256::MAX);
        assert_eq!(U256::MAX.cast_signed(), I256::from(-1));
        assert_eq!(i64::try_from(I256::from(i64::MIN)), Ok(i64::MIN));
        assert_eq!(
            u8::try_from(U256::from(256u16)),
            Err(Error::IntegerOutOfRange)
        );
        assert_eq!(I256::from(u128::MAX).to_string(), u128::MAX.to_string());
        assert_eq!(
            i128::try_from(I256::from(u128::MAX)),
            Err(Error::IntegerOutOfRange)
        );
    }

    #[test]
    fn floats() {
        assert_eq!(U256::MAX.to_f64(), 2f64.powi(256));
        assert_eq!(I256::MIN.to_f64(), -(2f64.powi(255)));
        assert_eq!(I256::MAX.to_f64(), 2f64.powi(255));
        assert_eq!(I256::from_f64(-(2f64.powi(255))), Some(I256::MIN));
        assert_eq!(I256::from_f64(2f64.powi(255)), None);
        assert_eq!(U256::from_f64(2f64.powi(256)), None);
        assert_eq!(U256::from_f64(-0.5), Some(U256::ZERO));
        assert_eq!(U256::from_f64(-1.0), None);
        assert_eq!(U256::from_f64(2f64.powi(200)), Some(U256::ONE << 200));
        // Half way between two floats goes to the even one.
        let tie = (U256::ONE << 200) + (U256::ONE << 147);
        assert_eq!(tie.to_f64(), 2f64.powi(200));
        assert_eq!((tie + U256::ONE).to_f64(), 2f64.powi(200) + 2f64.powi(148));
        let tie = (U256::ONE << 200) + (U256::from(3u8) << 147);
        assert_eq!(tie.to_f64(), 2f64.powi(200) + 2f64.powi(149));
    }

    /// Values just past half way between two floats, where the digit that
    /// decides the rounding lies words below the ones the float keeps and
    /// the words between are zero.
    #[test]
    fn floats_just_past_half_way() {
        for (text, want) in [
            ("389790259084225070040291339952", 3.897902590842251e29_f64),
            (
                "11938676479049668274796283311620787731722677100293931338966",
                1.1938676479049669e58,
            ),
        ] {
            let u: U256 = text.parse().unwrap();
            assert_eq!(u.to_f64().to_bits(), want.to_bits(), "{text}");
            let i: I256 = text.parse().unwrap();
            assert_eq!(i.to_f64().to_bits(), want.to_bits(), "{text}");
            assert_eq!((-i).to_f64().to_bits(), (-want).to_bits(), "-{text}");
        }
        // One above an exact tie, at every distance the type allows.
        for low in 0..147 {
            let v = (U256::ONE << 200) + (U256::ONE << 147) + (U256::ONE << low);
            assert_eq!(v.to_f64(), 2f64.powi(200) + 2f64.powi(148), "bit {low}");
        }
    }
}
