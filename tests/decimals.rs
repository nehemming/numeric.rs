//! The decimal types against an arbitrary-precision reference, and the laws
//! their arithmetic must keep.
//!
//! The reference holds an exact value as the integer count of its last
//! decimal place. The same checks run for each type.

mod common;

use common::{Rng, cases, laws};
use num_bigint::BigInt;
use num_traits::{Signed, Zero};
use numeric::RoundMode;
use std::cmp::Ordering;
use std::hash::{BuildHasher, RandomState};

fn pow10(n: u32) -> BigInt {
    num_traits::pow(BigInt::from(10), n as usize)
}

/// Division cut toward zero, and whether anything was cut.
fn div_trunc(a: &BigInt, b: &BigInt) -> (BigInt, bool) {
    let q = a / b;
    let exact = (&q * b) == *a;
    (q, !exact)
}

/// `v` divided by `unit` and rounded to a whole number by `mode`.
fn round_big(v: &BigInt, unit: &BigInt, mode: RoundMode) -> BigInt {
    let q = v / unit; // toward zero
    let rem = (v - &q * unit).abs();
    if rem.is_zero() {
        return q;
    }
    let twice = &rem * 2;
    let away = match mode {
        RoundMode::Towards => false,
        RoundMode::Away => true,
        RoundMode::HalfDown => twice > *unit,
        RoundMode::HalfUp => twice >= *unit,
        RoundMode::HalfEven => twice > *unit || twice == *unit && (&q % 2) != BigInt::zero(),
        RoundMode::Ceiling => !v.is_negative(),
        RoundMode::Floor => v.is_negative(),
    };
    if !away {
        q
    } else if v.is_negative() {
        q - 1
    } else {
        q + 1
    }
}

macro_rules! decimal_suite {
    ($name:ident, $ty:ty) => {
        mod $name {
            use super::*;

            type T = $ty;
            const WHOLE: u32 = T::WHOLE_DIGITS;
            const PLACES: u32 = T::DECIMAL_PLACES;

            /// One, as a count of the last decimal place.
            fn unit() -> BigInt {
                pow10(PLACES)
            }

            /// The first count that is out of range.
            fn limit() -> BigInt {
                pow10(WHOLE + PLACES)
            }

            fn fits(v: &BigInt) -> bool {
                v.abs() < limit()
            }

            /// The text of the exact value with the count `v`.
            fn text(v: &BigInt) -> String {
                let digits = v.abs().to_string();
                let places = PLACES as usize;
                let digits = format!("{digits:0>width$}", width = places + 1);
                let (whole, frac) = digits.split_at(digits.len() - places);
                let frac = frac.trim_end_matches('0');
                let sign = if v.is_negative() { "-" } else { "" };
                if frac.is_empty() {
                    format!("{sign}{whole}")
                } else {
                    format!("{sign}{whole}.{frac}")
                }
            }

            /// The exact value with the count `v`, which must be in range.
            fn from(v: &BigInt) -> T {
                let s = text(v);
                let x = T::from_str_exact(&s).unwrap_or_else(|e| panic!("{s}: {e}"));
                assert_eq!(x.to_string(), s);
                x
            }

            /// The count of a value that stands for a number.
            fn big(x: T) -> BigInt {
                assert!(!x.is_nan() && !x.has_overflow(), "{x} is not a number");
                let s = x.as_exact().to_string();
                let (whole, frac) = s.split_once('.').unwrap_or((&s, ""));
                let digits = format!("{whole}{frac:0<width$}", width = PLACES as usize);
                digits.parse().unwrap()
            }

            /// A count in range, of a random number of digits, with the
            /// values at the edges turning up often.
            fn random(r: &mut Rng) -> BigInt {
                match r.below(24) {
                    0 => return limit() - 1,
                    1 => return 1 - limit(),
                    2 => return BigInt::from(r.below(5) as i64 - 2),
                    3 => return (BigInt::from(r.below(7) as i64 - 3)) * unit(),
                    4 => return limit() - 1 - BigInt::from(r.below(3)),
                    _ => {}
                }
                let mut v = BigInt::zero();
                let digits = r.below((WHOLE + PLACES) as u64 + 1);
                for _ in 0..digits {
                    let d = match r.below(8) {
                        0 => 0,
                        1 => 9,
                        _ => r.below(10),
                    };
                    v = v * 10 + d;
                }
                // Often a value with few decimal places.
                if r.below(3) == 0 {
                    let cut = pow10(r.below(PLACES as u64 + 1) as u32);
                    v = &v / &cut * &cut;
                }
                if r.below(2) == 0 {
                    v = -v;
                }
                v
            }

            /// Checks a result that is exact when the true count `want` is
            /// in range, and an overflow of its sign when it is not.
            #[track_caller]
            fn check_exact(what: &str, got: T, want: &BigInt) {
                if fits(want) {
                    assert!(got.is_exact(), "{what}: {got} is not exact");
                    assert_eq!(big(got), *want, "{what}");
                } else {
                    assert!(got.has_overflow(), "{what}: {got} is not an overflow");
                    assert_eq!(got.is_negative(), want.is_negative(), "{what}: {got}");
                }
            }

            /// Checks a result that is the true value cut toward zero:
            /// `want` is the count after cutting and `cut` whether anything
            /// was lost.
            #[track_caller]
            fn check_cut(what: &str, got: T, want: &BigInt, cut: bool) {
                if fits(want) {
                    assert!(!got.is_nan() && !got.has_overflow(), "{what}: {got}");
                    assert_eq!(big(got), *want, "{what}: {got}");
                    assert_eq!(got.is_truncated(), cut, "{what}: {got}");
                    assert_eq!(got.is_exact(), !cut, "{what}: {got}");
                    assert!(!got.is_approximate(), "{what}: {got}");
                } else {
                    assert!(got.has_overflow(), "{what}: {got} is not an overflow");
                }
            }

            #[test]
            fn constants() {
                assert_eq!(size_of::<T>(), T::BYTES);
                assert_eq!(T::default(), T::ZERO);
                assert_eq!(T::default().to_be_bytes(), [0; T::BYTES]);
                assert_eq!(big(T::ONE), unit());
                assert_eq!(big(T::MAX), limit() - 1);
                assert_eq!(big(T::MIN), 1 - limit());
                assert!(T::NAN.is_nan());
                assert!(T::ZERO.is_zero() && T::ZERO.is_exact());
                assert_eq!(T::WHOLE_DIGITS + T::DECIMAL_PLACES, T::MAX.precision());
            }

            #[test]
            fn whole_numbers_convert_to_and_from_the_integers() {
                use num_traits::ToPrimitive;
                use numeric::{Error, I128, I256, U128, U256};
                let mut r = Rng::new(21);
                for _ in 0..cases(20_000) {
                    let v = random(&mut r);
                    let x = from(&v);
                    // The whole part, cut toward zero.
                    let whole = &v / unit();
                    let s = whole.to_string();

                    // The widest integers hold the whole part of any value.
                    assert_eq!(I256::try_from(x).map(|i| i.to_string()), Ok(s.clone()), "{x}");
                    let unsigned = U256::try_from(x).map(|i| i.to_string()).ok();
                    assert_eq!(unsigned, (!whole.is_negative()).then(|| s.clone()), "{x}");
                    let narrow = I128::try_from(x).map(|i| i.get()).ok();
                    assert_eq!(narrow, whole.to_i128(), "{x}");
                    let narrow = U128::try_from(x).map(|i| i.get()).ok();
                    assert_eq!(narrow, whole.to_u128(), "{x}");
                    assert_eq!(i64::try_from(x).ok(), whole.to_i64(), "{x}");

                    // And the integer comes back as the whole part alone.
                    let back = &whole * unit();
                    let i: I256 = s.parse().unwrap();
                    assert_eq!(big(T::from(i)), back, "{s}");
                    if let Ok(u) = s.parse::<U256>() {
                        assert_eq!(big(T::from(u)), back, "{s}");
                    }
                }

                // An integer too large for the type is an overflow of its
                // sign, and the limits of the integers are too large for
                // every type but for the largest's signed 128 bits.
                assert!(T::from(I256::MAX).has_overflow());
                assert!(T::from(U256::MAX).has_overflow());
                let low = T::from(I256::MIN);
                assert!(low.has_overflow() && low.is_negative());
                let edge: I256 = limit().to_string()[..WHOLE as usize + 1].parse().unwrap();
                assert!(T::from(edge).has_overflow());
                assert!(T::from(-edge).has_overflow());
                assert_eq!(big(T::from(edge - I256::ONE)), limit() - unit());
                assert_eq!(big(T::from(I256::ONE - edge)), unit() - limit());
                assert_eq!(T::from(I256::ZERO), T::ZERO);

                // What is not a number has no whole part.
                assert_eq!(I256::try_from(T::NAN), Err(Error::IntegerOutOfRange));
                assert_eq!(U256::try_from(T::NAN), Err(Error::IntegerOutOfRange));
                assert_eq!(I256::try_from(T::MAX + T::MAX), Err(Error::IntegerOutOfRange));
                assert_eq!(U256::try_from(T::MAX + T::MAX), Err(Error::IntegerOutOfRange));
                // A negative fraction has a whole part of zero.
                let small: T = "-0.5".parse().unwrap();
                assert_eq!(U256::try_from(small), Ok(U256::ZERO));
                assert_eq!(I256::try_from(small), Ok(I256::ZERO));
            }

            #[test]
            fn arithmetic() {
                let mut r = Rng::new(11);
                for _ in 0..cases(40_000) {
                    let (bx, by) = (random(&mut r), random(&mut r));
                    check_pair(&bx, &by);
                }
            }

            /// A count whose words of eighteen digits are each at an edge:
            /// nothing, all nines, a half, or one either side of those. Long
            /// multiplication and division have steps that only such words
            /// reach: a carry out of every column, a quotient word of all
            /// nines, an estimate one too large.
            fn edgy(r: &mut Rng) -> BigInt {
                let word = pow10(18);
                let mut v = BigInt::zero();
                for _ in 0..(WHOLE + PLACES) / 18 {
                    let w: BigInt = match r.below(12) {
                        0 | 1 => BigInt::zero(),
                        2 | 3 => &word - 1,
                        4 => &word - 2,
                        5 => BigInt::from(1),
                        6 => &word / 2,
                        7 => &word / 2 - 1,
                        8 => &word / 2 + 1,
                        9 => pow10(r.below(18) as u32),
                        _ => BigInt::from(r.below(1_000_000_000_000_000_000)),
                    };
                    v = v * &word + w;
                }
                if r.below(2) == 0 {
                    v = -v;
                }
                v
            }

            #[test]
            fn arithmetic_at_the_edges_of_words() {
                let mut r = Rng::new(17);
                for _ in 0..cases(40_000) {
                    let (bx, by) = (edgy(&mut r), edgy(&mut r));
                    check_pair(&bx, &by);
                    // A dividend that is nearly a multiple of the divisor.
                    if !by.is_zero() {
                        let near = &by * BigInt::from(r.below(1000)) + BigInt::from(r.below(3) as i64 - 1);
                        if fits(&near) {
                            check_pair(&near, &by);
                        }
                        let (q, _) = div_trunc(&(limit() - 1), &by);
                        let near = &q * &by / unit() + BigInt::from(r.below(3) as i64 - 1);
                        if fits(&near) {
                            check_pair(&near, &by);
                        }
                    }
                }
            }

            fn check_pair(bx: &BigInt, by: &BigInt) {
                let (bx, by) = (bx.clone(), by.clone());
                {
                    let (x, y) = (from(&bx), from(&by));

                    check_exact(&format!("{x} + {y}"), x + y, &(&bx + &by));
                    check_exact(&format!("{x} - {y}"), x - y, &(&bx - &by));
                    check_exact(&format!("-{x}"), -x, &-&bx);
                    check_exact(&format!("abs {x}"), x.abs(), &bx.abs());
                    assert_eq!(x.cmp(&y), bx.cmp(&by), "{x} cmp {y}");
                    assert_eq!(x.checked_cmp(y), Some(bx.cmp(&by)));
                    assert_eq!(x == y, bx == by);
                    assert_eq!(big(x.min(y)), bx.clone().min(by.clone()));
                    assert_eq!(big(x.max(y)), bx.clone().max(by.clone()));
                    assert_eq!(x.signum(), bx.signum().to_string().parse::<i32>().unwrap());
                    assert_eq!(x.is_integer(), (&bx % unit()).is_zero());

                    let (p, cut) = div_trunc(&(&bx * &by), &unit());
                    check_cut(&format!("{x} * {y}"), x * y, &p, cut);

                    if by.is_zero() {
                        assert!((x / y).is_nan(), "{x} / 0");
                        assert!((x % y).is_nan(), "{x} % 0");
                        let (q, rem) = x.div_rem(y);
                        assert!(q.is_nan() && rem.is_nan());
                    } else {
                        let (q, cut) = div_trunc(&(&bx * unit()), &by);
                        check_cut(&format!("{x} / {y}"), x / y, &q, cut);

                        // The whole quotient, and a remainder with the sign
                        // of the dividend.
                        let whole = &bx / &by;
                        let rest = &bx - &whole * &by;
                        let (q, rem) = x.div_rem(y);
                        check_exact(&format!("{x} div_rem {y}"), q, &(&whole * unit()));
                        assert!(rem.is_exact(), "{x} % {y} = {rem}");
                        assert_eq!(big(rem), rest, "{x} % {y}");
                        assert_eq!((x % y).to_be_bytes(), rem.to_be_bytes());
                    }
                }
            }

            #[test]
            fn rounding() {
                let mut r = Rng::new(12);
                for _ in 0..cases(40_000) {
                    let bx = random(&mut r);
                    let x = from(&bx);
                    let mode = RoundMode::ALL[r.below(7) as usize];
                    let places = r.below((WHOLE + PLACES + 4) as u64) as i32 - WHOLE as i32 - 2;

                    // The size of one unit of the place rounded to.
                    let shift = PLACES as i32 - places;
                    let want = if shift <= 0 {
                        bx.clone()
                    } else {
                        let step = pow10(shift as u32);
                        round_big(&bx, &step, mode) * step
                    };
                    check_exact(&format!("round({x}, {places}, {mode})"), x.round(places, mode), &want);

                    // Rounding to a quantum is the same, in units of it.
                    let quantum = random(&mut r);
                    let q = from(&quantum);
                    let got = x.quantize(q, mode);
                    if quantum.is_zero() {
                        assert!(got.is_nan(), "quantize({x}, 0)");
                    } else {
                        let step = quantum.abs();
                        let want = round_big(&bx, &step, mode) * step;
                        check_exact(&format!("quantize({x}, {q}, {mode})"), got, &want);
                    }

                    assert_eq!(x.trunc(places).to_be_bytes(), x.round(places, RoundMode::Towards).to_be_bytes());
                    assert_eq!(x.floor().to_be_bytes(), x.round(0, RoundMode::Floor).to_be_bytes());
                    assert_eq!(x.ceil().to_be_bytes(), x.round(0, RoundMode::Ceiling).to_be_bytes());
                }
            }

            #[test]
            fn digits() {
                let mut r = Rng::new(13);
                for _ in 0..cases(20_000) {
                    let bx = random(&mut r);
                    let x = from(&bx);
                    let s = bx.abs().to_string();
                    let trailing = s.len() - s.trim_end_matches('0').len();
                    if bx.is_zero() {
                        assert_eq!((x.precision(), x.scale()), (1, 0));
                        continue;
                    }
                    let below = trailing.min(PLACES as usize);
                    assert_eq!(x.scale() as usize, PLACES as usize - below, "scale of {x}");
                    // From the leading digit down to the last place in use.
                    assert_eq!(x.precision() as usize, s.len() - below, "precision of {x}");

                    // Rounding to significant digits rounds at the place
                    // that many digits below the leading one.
                    let digits = 1 + r.below((WHOLE + PLACES + 2) as u64) as u32;
                    let mode = RoundMode::ALL[r.below(7) as usize];
                    let drop = s.len() as i64 - digits as i64;
                    let want = if drop <= 0 {
                        bx.clone()
                    } else {
                        let step = pow10(drop as u32);
                        round_big(&bx, &step, mode) * step
                    };
                    check_exact(
                        &format!("round_significant({x}, {digits}, {mode})"),
                        x.round_significant(digits, mode),
                        &want,
                    );
                }
            }

            #[test]
            fn powers() {
                let mut r = Rng::new(14);
                for _ in 0..cases(4_000) {
                    // A base of a few digits, so that powers stay in range
                    // often enough to be worth checking.
                    let digits = 1 + r.below(8) as u32;
                    let mut bx = BigInt::from(r.below(10u64.pow(digits)));
                    bx *= pow10(PLACES - r.below(digits as u64 + 3).min(PLACES as u64) as u32);
                    if r.below(2) == 0 {
                        bx = -bx;
                    }
                    if !fits(&bx) {
                        continue;
                    }
                    let x = from(&bx);
                    let exp = r.below(25) as i32 - 12;
                    let got = x.pow(exp);
                    let what = format!("{x}.pow({exp})");
                    if exp == 0 {
                        assert_eq!(got.to_be_bytes(), T::ONE.to_be_bytes(), "{what}");
                        continue;
                    }
                    let n = exp.unsigned_abs();
                    let power = num_traits::pow(bx.clone(), n as usize);
                    if exp > 0 {
                        // (x / u)^n * u = x^n / u^(n-1)
                        let (want, cut) = div_trunc(&power, &num_traits::pow(unit(), n as usize - 1));
                        check_cut(&what, got, &want, cut);
                    } else if bx.is_zero() {
                        assert!(got.is_nan(), "{what} = {got}");
                    } else {
                        // u^(n+1) / x^n
                        let (want, cut) = div_trunc(&num_traits::pow(unit(), n as usize + 1), &power);
                        check_cut(&what, got, &want, cut);
                    }
                }
            }

            #[test]
            fn sums_are_exact_in_any_order() {
                let mut r = Rng::new(15);
                for _ in 0..cases(8_000) {
                    let n = r.below(12) as usize;
                    let counts: Vec<BigInt> = (0..n).map(|_| random(&mut r)).collect();
                    let mut vals: Vec<T> = counts.iter().map(from).collect();
                    let total: BigInt = counts.iter().sum();

                    let sum = T::sum(&vals);
                    check_exact("sum", sum, &total);
                    assert_eq!(vals.iter().copied().sum::<T>().to_be_bytes(), sum.to_be_bytes());
                    let avg = T::avg(&vals);
                    if n == 0 {
                        assert!(avg.is_nan());
                    } else {
                        let (want, cut) = div_trunc(&total, &BigInt::from(n));
                        check_cut("avg", avg, &want, cut);
                    }

                    vals.reverse();
                    assert_eq!(T::sum(&vals).to_be_bytes(), sum.to_be_bytes());
                    assert_eq!(T::avg(&vals).to_be_bytes(), avg.to_be_bytes());
                }
            }

            #[test]
            fn text_and_bytes_round_trip() {
                let mut r = Rng::new(16);
                for _ in 0..cases(20_000) {
                    let bx = random(&mut r);
                    let x = from(&bx);
                    let marked = [x, x / T::from(3), x / T::from(3) * T::from(7), x * T::MAX, T::NAN];
                    for v in marked {
                        let s = v.to_string();
                        let back: T = s.parse().unwrap();
                        assert_eq!(back.to_be_bytes(), v.to_be_bytes(), "{s}");
                        assert_eq!(T::from_be_bytes(v.to_be_bytes()).unwrap().to_be_bytes(), v.to_be_bytes());
                        assert_eq!(T::try_from(&v.to_be_bytes()[..]).unwrap().to_be_bytes(), v.to_be_bytes());
                        assert_eq!(T::from_str_exact(&s).is_ok(), v.is_exact(), "{s}");
                    }

                    // With a precision the digits are those of rounding half
                    // away from zero, with every place written.
                    let places = r.below(PLACES as u64 + 1) as usize;
                    let step = pow10(PLACES - places as u32);
                    let rounded = round_big(&bx, &step, RoundMode::HalfUp);
                    let digits = format!("{:0>width$}", rounded.abs().to_string(), width = places + 1);
                    let (whole, frac) = digits.split_at(digits.len() - places);
                    let sign = if rounded.is_negative() { "-" } else { "" };
                    let want = if places == 0 { format!("{sign}{whole}") } else { format!("{sign}{whole}.{frac}") };
                    assert_eq!(format!("{x:.places$}"), want, "{x} to {places} places");
                }
            }

            #[test]
            fn formatting_honours_width_and_flags() {
                let x: T = "-1.5".parse().unwrap();
                let third = T::ONE / T::from(3);
                assert_eq!(format!("{x:>8}|{x:<8}|{x:^8}|{x:*>8}"), "    -1.5|-1.5    |  -1.5  |****-1.5");
                assert_eq!(format!("{x:08}|{x:08.2}|{:+08.2}", -x), "-00001.5|-0001.50|+0001.50");
                assert_eq!(format!("{:+}|{:+}|{:+.1}", -x, x, T::ZERO), "+1.5|-1.5|+0.0");
                assert_eq!(format!("{:.3}|{:8.3}|{:<8.3}|", third, third, third), "0.333|   0.333|0.333   |");
                assert_eq!(format!("{:6}|{:<6}|{:06}", T::NAN, T::NAN, T::NAN), "   NaN|NaN   |   NaN");
                assert_eq!(format!("{:.2}", T::NAN), "NaN");
                assert_eq!(format!("{:.1}", T::MAX + T::ONE), (T::MAX + T::ONE).to_string());
                assert_eq!(format!("{x:?}"), "-1.5");
                assert_eq!(format!("{:e}|{:E}", T::from(1500), T::from(1500)), "1.5e3|1.5E3");
                // Places beyond those the type holds are zeros.
                let width = T::DECIMAL_PLACES as usize + 3;
                let padded = format!("{x:.width$}");
                assert_eq!(padded.len(), "-1.".len() + width);
                assert!(padded.starts_with("-1.5") && padded.ends_with("000"));
                assert_eq!(format!("{:.width$}", T::ZERO).len(), "0.".len() + width);
            }

            /// Any value at all: exact, marked, out of range or not a number.
            fn value(r: &mut Rng) -> T {
                let count = match r.below(6) {
                    0..=3 => random(r),
                    4 => BigInt::from(r.below(19) as i64 - 9),
                    _ => BigInt::from(r.below(19) as i64 - 9) * unit(),
                };
                let x = from(&count);
                match r.below(12) {
                    0 => x / T::from(3),
                    1 => x / T::from(3) * T::from(3),
                    2 => x + T::MAX,
                    3 => x - T::MAX - T::MAX,
                    4 => T::NAN,
                    5 => (x / T::from(7)) * T::MAX * T::MAX,
                    _ => x,
                }
            }

            fn same(a: T, b: T) -> bool {
                a.to_be_bytes() == b.to_be_bytes()
            }

            laws! {
                fn addition_and_multiplication_commute(a in value, b in value) {
                    assert!(same(a + b, b + a), "{} + {}", a, b);
                    assert!(same(a * b, b * a), "{} * {}", a, b);
                    assert!(same(a.min(b), b.min(a)), "min {} {}", a, b);
                    assert!(same(a.max(b), b.max(a)), "max {} {}", a, b);
                }

                fn subtraction_is_adding_the_negation(a in value, b in value) {
                    assert!(same(a - b, a + -b), "{} - {}", a, b);
                    assert!(same(-(-a), a), "{}", a);
                    // A zero that was cut short keeps the sign it came from.
                    let magnitude = if a.to_string().contains('-') { -a } else { a };
                    assert!(same(a.abs(), magnitude), "abs {}", a);
                }

                fn identities(a in value) {
                    assert!(same(a + T::ZERO, a), "{} + 0", a);
                    assert!(same(a * T::ONE, a), "{} * 1", a);
                    assert!(same(a / T::ONE, a), "{} / 1", a);
                    assert!(same(a.pow(1), a), "{} ^ 1", a);
                    if a.is_exact() || a.is_truncated() {
                        assert!(same(a.pow(0), T::ONE), "{} ^ 0", a);
                    } else if a.is_approximate() {
                        // A value that claims nothing gives a one that
                        // claims nothing.
                        assert!(a.pow(0).is_approximate() && a.pow(0) == T::ONE, "{} ^ 0", a);
                    }
                    assert!((a / T::ZERO).is_nan());
                }

                fn the_order_is_total(a in value, b in value, c in value) {
                    assert_eq!(a.cmp(&b), b.cmp(&a).reverse());
                    assert_eq!(a.cmp(&a), Ordering::Equal);
                    if a <= b && b <= c {
                        assert!(a <= c);
                    }
                    assert_eq!(a == b, a.cmp(&b) == Ordering::Equal);
                    assert_eq!(a.partial_cmp(&b), Some(a.cmp(&b)));
                    // Not a number sorts below everything else.
                    if !a.is_nan() {
                        assert!(T::NAN < a);
                    }
                    assert_eq!(a.checked_cmp(b).is_none(), a.is_nan() || b.is_nan());
                }

                fn equal_values_hash_alike(a in value, b in value) {
                    let state = RandomState::new();
                    // The marks play no part in the comparison, so they play
                    // none in the hash.
                    assert_eq!(a, a.as_exact());
                    assert_eq!(state.hash_one(a), state.hash_one(a.as_exact()));
                    if a == b {
                        assert_eq!(state.hash_one(a), state.hash_one(b));
                    }
                    let zero = T::ZERO / T::from(3) - T::ONE / T::from(3) + T::ONE / T::from(3);
                    if zero.is_zero() {
                        assert_eq!(state.hash_one(zero), state.hash_one(T::ZERO));
                    }
                }

                fn the_marks_agree_with_the_text(a in value) {
                    // The text says which.
                    let s = a.to_string();
                    let (marked, over) = (s.starts_with('~'), s.contains('<'));
                    assert_eq!(a.is_nan(), s == "NaN");
                    assert_eq!(a.has_overflow(), over);
                    assert_eq!(a.has_underflow(), marked);
                    assert_eq!(a.is_approximate(), s.starts_with("~~"));
                    assert_eq!(a.is_truncated(), marked && !over && !s.starts_with("~~"));
                    assert_eq!(a.is_exact(), !marked && !over && s != "NaN");
                    assert_eq!(a.signum() < 0, a.is_negative());
                    assert_eq!(a.signum() > 0, a.is_positive());
                    assert_eq!(a.signum() == 0, a.is_zero() || a.is_nan());
                }

                fn text_reads_back_to_the_same_value(a in value) {
                    let s = a.to_string();
                    let back: T = s.parse().unwrap();
                    assert!(same(back, a), "{}", s);
                    assert!(same(T::from_ascii(s.as_bytes()).unwrap(), a));
                    assert!(same(T::from_be_bytes(a.to_be_bytes()).unwrap(), a));
                }

                fn rounding_gives_a_value_no_finer_than_asked(a in value, places in |r: &mut Rng| r.below(120) as i32 - 40, mode in |r: &mut Rng| r.below(7) as usize) {
                    let r = a.round(places, RoundMode::ALL[mode]);
                    assert!(!r.is_truncated(), "{} rounded is {}", a, r);
                    if !r.is_nan() && !r.has_overflow() && places >= 0 {
                        assert!(r.scale() as i32 <= places.max(0) || r.is_approximate(), "{} at {} is {}", a, places, r);
                    }
                    // Rounding twice changes nothing more.
                    if r.is_exact() {
                        assert!(same(r.round(places, RoundMode::ALL[mode]), r));
                    }
                }

                fn garbage_never_panics(text in |r: &mut Rng| r.byte_vec(79)) {
                    let _ = T::from_ascii(&text);
                    let _ = T::from_ascii_exact(&text);
                    let _ = T::try_from(text.as_slice());
                }

                fn number_like_text_never_panics(text in |r: &mut Rng| r.text("-+~<0123456789.eE ", 60)) {
                    if let Ok(v) = text.parse::<T>() {
                        let s = v.to_string();
                        assert!(same(s.parse::<T>().unwrap(), v), "{} -> {}", text, s);
                    }
                }

                fn floats_never_panic(bits in Rng::next_u64) {
                    let f = f64::from_bits(bits);
                    let x = T::from_f64(f);
                    assert_eq!(x.is_nan(), f.is_nan());
                    let back = x.to_f64();
                    if x.is_exact() {
                        // The shortest decimal of a float reads back as it.
                        assert_eq!(back.to_bits(), (f + 0.0).to_bits(), "{:e} -> {}", f, x);
                    }
                }
            }
        }
    };
}

decimal_suite!(n128, numeric::n128::Numeric);
decimal_suite!(n192, numeric::n192::Numeric);
decimal_suite!(n256, numeric::n256::Numeric);
decimal_suite!(n384, numeric::n384::Numeric);
decimal_suite!(n512, numeric::n512::Numeric);

mod between {
    //! Conversions between the decimal types.

    use crate::common::{Rng, laws};
    use numeric::{N128, N192, N256};

    fn text<T: core::str::FromStr>(s: &str) -> T
    where
        T::Err: core::fmt::Debug,
    {
        s.parse().unwrap()
    }

    #[test]
    fn widening_keeps_every_digit() {
        for s in [
            "0",
            "1",
            "-1",
            "12.5",
            "-999999999999999999.999999999999999999",
        ] {
            let x: N128 = text(s);
            assert_eq!(N192::from(x).to_string(), s);
            assert_eq!(N256::from(x).to_string(), s);
            assert_eq!(N128::from(N192::from(x)).to_be_bytes(), x.to_be_bytes());
            assert_eq!(N128::from(N256::from(x)).to_be_bytes(), x.to_be_bytes());
        }
        let x: N192 = text("-999999999999999999.999999999999999999999999999999999999");
        assert_eq!(N256::from(x).to_string(), x.to_string());
        assert_eq!(N192::from(N256::from(x)).to_be_bytes(), x.to_be_bytes());
    }

    #[test]
    fn narrowing_marks_what_it_loses() {
        // Decimals past those the type holds are cut off and marked.
        let x: N256 = text("1.0000000000000000005");
        assert_eq!(N128::from(x).to_string(), "~1");
        assert_eq!(N192::from(x).to_string(), "1.0000000000000000005");
        let x: N256 = text("-0.9999999999999999999");
        assert_eq!(N128::from(x).to_string(), "~-0.999999999999999999");
        // A whole part that does not fit is an overflow.
        let x: N256 = text("1000000000000000000");
        assert!(N128::from(x).has_overflow());
        assert!(N192::from(x).has_overflow());
        assert_eq!(N192::from(x).to_string(), N192::from(u64::MAX).to_string());
        let x: N256 = text("-1000000000000000000.5");
        assert!(N128::from(x).has_overflow() && N128::from(x).is_negative());
    }

    #[test]
    fn marks_carry_across() {
        // NaN stays NaN.
        assert!(N256::from(N128::NAN).is_nan());
        assert!(N128::from(N256::NAN).is_nan());
        // An overflow of a narrower range may be in the wider one: NaN.
        let over = N128::MAX + N128::ONE;
        assert!(N256::from(over).is_nan());
        // With the same whole digits it is still beyond the range.
        assert!(N192::from(over).has_overflow());
        assert!(N128::from(N256::MAX + N256::ONE).has_overflow());
        // A truncated value given more decimal places is only approximate
        // there.
        let third = N128::ONE / N128::from(3);
        assert_eq!(N192::from(third).to_string(), "~~0.333333333333333333");
        assert_eq!(N256::from(third).to_string(), "~~0.333333333333333333");
        // With the same decimal places it is truncated still.
        let third = N192::ONE / N192::from(3);
        assert!(N256::from(third).is_truncated());
        assert!(!N256::from(third).is_approximate());
        assert!(N192::from(N256::ONE / N256::from(3)).is_truncated());
    }

    laws! {
        fn a_value_survives_the_wider_type(whole in |r: &mut Rng| r.next_u64() as i64, frac in |r: &mut Rng| r.below(1_000_000_000_000_000_000)) {
            let s = format!("{}.{frac:018}", whole / 100);
            let x: N128 = s.parse().unwrap();
            assert_eq!(N128::from(N192::from(x)), x);
            assert_eq!(N128::from(N256::from(x)), x);
            assert_eq!(N256::from(N192::from(x)), N256::from(x));
            // Arithmetic agrees where both types hold the result.
            let y = N128::from(whole % 1000);
            assert_eq!(N256::from(x) + N256::from(y), N256::from(x + y));
            assert_eq!(N192::from(x) - N192::from(y), N192::from(x - y));
        }
    }
}

#[test]
#[allow(clippy::excessive_precision)] // each float is written out in full, exactly
fn a_float_half_way_between_two_decimals_takes_the_even_one() {
    use numeric::N256;
    for (v, want) in [
        (1125899906842624.25, "1125899906842624.2"),
        (1125899906842624.75, "1125899906842624.8"),
        (1125899906842625.25, "1125899906842625.2"),
        (-1125899906842625.75, "-1125899906842625.8"),
        (562949953421312.25, "562949953421312.2"),
        (140737488355328.125, "140737488355328.12"),
        (140737488355328.375, "140737488355328.38"),
        // Not ties: the float is the decimal.
        (0.25, "0.25"),
        (2.5, "2.5"),
        (2251799813685248.5, "2251799813685248.5"),
        (0.1, "0.1"),
    ] {
        assert_eq!(N256::from_f64(v).to_string(), want);
        assert_eq!(numeric::N192::from_f64(v).to_string(), want);
        // Either neighbour reads back as the same float.
        assert_eq!(want.parse::<f64>().unwrap(), v);
    }
}
