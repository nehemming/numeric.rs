//! Candidate kernels for the wide multiplication and division of the decimal
//! types and of the 256-bit integers, timed against each other. `benches/RESULTS.md` records the figures
//! and which kernel the crate uses as a result.
//!
//! Every candidate for the decimals works on the same value: four words of eighteen digits,
//! most significant first, the last two of them decimal places. That is the
//! magnitude of the 36.36 type. Each returns the product or quotient cut
//! short at the last decimal place, whether it was out of range, and whether
//! digits were dropped. The candidates are checked against each other before
//! anything is timed.

#[path = "../../benches/harness/mod.rs"]
mod harness;

use std::hint::black_box;
use std::io::Write;

use harness::Bench;

use ruint::Uint;

const R: u64 = 1_000_000_000_000_000_000;
const R9: u64 = 1_000_000_000;
/// floor(2^123 / 10^18).
const BARRETT: u64 = 10_633_823_966_279_326_983;

type W4 = [u64; 4];
type Out = (W4, bool, bool);
type U512 = Uint<512, 8>;

// ---- Multiplication ------------------------------------------------------

/// Limbs of nine digits in 32 bits, column sums in 64: the method of the Go
/// module's portable build.
fn mul_limbs9(x: &W4, y: &W4) -> Out {
    let split = |w: &W4| {
        let mut l = [0u64; 8];
        for i in 0..4 {
            l[2 * i] = w[i] / R9;
            l[2 * i + 1] = w[i] % R9;
        }
        l
    };
    let (a, b) = (split(x), split(y));
    let mut out = [0u64; 16];
    let mut carry = 0u64;
    for k in 0..15usize {
        let mut acc = carry;
        for i in k.saturating_sub(7)..=k.min(7) {
            acc += a[7 - i] * b[7 - (k - i)];
        }
        out[k] = acc % R9;
        carry = acc / R9;
    }
    out[15] = carry;
    let mut z = [0u64; 4];
    for i in 0..4 {
        z[i] = out[11 - 2 * i] * R9 + out[10 - 2 * i];
    }
    let inexact = out[..4].iter().any(|&v| v != 0);
    let over = out[12..].iter().any(|&v| v != 0);
    (z, over, inexact)
}

#[inline(always)]
fn div_r(n: u128) -> (u64, u64) {
    let q = (((n >> 59) as u64 as u128 * BARRETT as u128) >> 64) as u64;
    let r = (n as u64).wrapping_sub(q.wrapping_mul(R));
    if r >= R { (q + 1, r - R) } else { (q, r) }
}

/// Words of eighteen digits, column sums in 128 bits, each column reduced
/// after the carry of the one below has been added to it.
fn mul_words_serial(x: &W4, y: &W4) -> Out {
    let mut out = [0u64; 8];
    let mut carry = 0u64;
    for k in 0..7usize {
        let mut acc = carry as u128;
        for i in k.saturating_sub(3)..=k.min(3) {
            acc += x[3 - i] as u128 * y[3 - (k - i)] as u128;
        }
        let (q, r) = div_r(acc);
        out[k] = r;
        carry = q;
    }
    out[7] = carry;
    (
        [out[5], out[4], out[3], out[2]],
        out[6] | out[7] != 0,
        out[0] | out[1] != 0,
    )
}

/// The same words and columns, but every column is reduced on its own, to a
/// quotient and a remainder below 2 * 10^18, so that no reduction waits for
/// another. The carries are joined up afterwards with additions alone. This
/// is the method of the Go module on 64-bit machines.
fn mul_words_independent(x: &W4, y: &W4) -> Out {
    let mut t = [0u64; 8];
    let mut below = 0u64;
    for k in 0..7usize {
        let mut acc = 0u128;
        for i in k.saturating_sub(3)..=k.min(3) {
            acc += x[3 - i] as u128 * y[3 - (k - i)] as u128;
        }
        let q = (((acc >> 59) as u64 as u128 * BARRETT as u128) >> 64) as u64;
        t[k] = (acc as u64).wrapping_sub(q.wrapping_mul(R)) + below;
        below = q;
    }
    t[7] = below;
    let mut out = [0u64; 8];
    let (mut spill, mut carry) = (0u64, 0u64);
    for k in 0..8 {
        let e = t[k] / R;
        let mut d = t[k] - e * R + spill + carry;
        carry = (d >= R) as u64;
        d -= carry * R;
        out[k] = d;
        spill = e;
    }
    (
        [out[5], out[4], out[3], out[2]],
        out[6] | out[7] != 0,
        out[0] | out[1] != 0,
    )
}

fn to_binary(x: &W4) -> U512 {
    let r = U512::from(R);
    x.iter().fold(U512::ZERO, |acc, &w| acc * r + U512::from(w))
}

fn from_binary(mut v: U512) -> (W4, bool) {
    let r = U512::from(R);
    let mut z = [0u64; 4];
    for w in z.iter_mut().rev() {
        let (q, rem) = v.div_rem(r);
        *w = rem.as_limbs()[0];
        v = q;
    }
    (z, !v.is_zero())
}

/// Through a binary integer of 512 bits from the `ruint` crate: convert,
/// multiply, cut off the decimal places and convert back.
fn mul_binary(x: &W4, y: &W4) -> Out {
    let p = to_binary(x) * to_binary(y);
    let (q, rem) = p.div_rem(U512::from(R) * U512::from(R));
    let (z, over) = from_binary(q);
    (z, over, !rem.is_zero())
}

// ---- Division by one word --------------------------------------------------

/// Divides the five words of `u` by `d`, a word at a time, with `step` to
/// divide `rem * 10^18 + next` by `d`.
#[inline(always)]
fn div_by_word(u: &[u64; 5], mut step: impl FnMut(u64, u64) -> (u64, u64)) -> ([u64; 5], u64) {
    let mut q = [0u64; 5];
    let mut rem = 0u64;
    for (j, &next) in u.iter().enumerate() {
        let (digit, r) = step(rem, next);
        q[j] = digit;
        rem = r;
    }
    (q, rem)
}

/// The step as a 128-bit division, which the compiler turns into a call to
/// its general routine.
fn step_u128(rem: u64, next: u64, d: u64) -> (u64, u64) {
    let n = rem as u128 * R as u128 + next as u128;
    ((n / d as u128) as u64, (n % d as u128) as u64)
}

/// 128 bits by 64 as two divisions of 64 bits by 32: Knuth's algorithm D on
/// two digits, as in Go's `bits.Div64`. `hi` must be below `y`.
#[inline(always)]
fn div64(hi: u64, lo: u64, y: u64) -> (u64, u64) {
    const TWO32: u64 = 1 << 32;
    const MASK: u64 = TWO32 - 1;
    let s = y.leading_zeros();
    let y = y << s;
    let (yn1, yn0) = (y >> 32, y & MASK);
    let un32 = if s == 0 { hi } else { hi << s | lo >> (64 - s) };
    let un10 = lo << s;
    let (un1, un0) = (un10 >> 32, un10 & MASK);
    let mut q1 = un32 / yn1;
    let mut rhat = un32 - q1 * yn1;
    while q1 >= TWO32 || q1 * yn0 > TWO32 * rhat + un1 {
        q1 -= 1;
        rhat += yn1;
        if rhat >= TWO32 {
            break;
        }
    }
    let un21 = un32
        .wrapping_mul(TWO32)
        .wrapping_add(un1)
        .wrapping_sub(q1.wrapping_mul(y));
    let mut q0 = un21 / yn1;
    rhat = un21 - q0 * yn1;
    while q0 >= TWO32 || q0 * yn0 > TWO32 * rhat + un0 {
        q0 -= 1;
        rhat += yn1;
        if rhat >= TWO32 {
            break;
        }
    }
    let r = un21
        .wrapping_mul(TWO32)
        .wrapping_add(un0)
        .wrapping_sub(q0.wrapping_mul(y));
    (q1 * TWO32 + q0, r >> s)
}

fn step_div64(rem: u64, next: u64, d: u64) -> (u64, u64) {
    let n = rem as u128 * R as u128 + next as u128;
    div64((n >> 64) as u64, n as u64, d)
}

/// A divisor moved up until its top bit is set, with its reciprocal:
/// floor((2^128 - 1) / d) - 2^64.
struct Reciprocal {
    d: u64,
    v: u64,
    shift: u32,
}

fn reciprocal(d: u64) -> Reciprocal {
    let shift = d.leading_zeros();
    let d = d << shift;
    let (v, _) = div64(!d, !0, d);
    Reciprocal { d, v, shift }
}

/// The same reciprocal with no division: an estimate from a table, three
/// steps that each double the digits that are right, and an adjustment
/// (Möller and Granlund's algorithm 3). `d` must have its top bit set.
fn reciprocal_by_table(d: u64) -> u64 {
    const TABLE: [u16; 256] = {
        let mut t = [0u16; 256];
        let mut i = 0;
        while i < 256 {
            t[i] = (((1u32 << 19) - (3 << 8)) / (256 + i as u32)) as u16;
            i += 1;
        }
        t
    };
    let d0 = d & 1;
    let d9 = d >> 55;
    let d40 = (d >> 24) + 1;
    let d63 = (d >> 1) + d0;
    let v0 = TABLE[(d9 - 256) as usize] as u64;
    let v1 = (v0 << 11) - ((v0 * v0 * d40) >> 40) - 1;
    let v2 = (v1 << 13) + ((v1 * ((1 << 60) - v1 * d40)) >> 47);
    let e = ((v2 >> 1) & d0.wrapping_neg()).wrapping_sub(v2.wrapping_mul(d63));
    let v3 = (((v2 as u128 * e as u128) >> 65) as u64).wrapping_add(v2 << 31);
    let t = v3 as u128 * d as u128 + d as u128;
    v3.wrapping_sub((t >> 64) as u64).wrapping_sub(d)
}

/// The step as two multiplications by a reciprocal worked out once for the
/// divisor: Möller and Granlund, "Improved division by invariant integers".
#[inline(always)]
fn step_reciprocal(rem: u64, next: u64, k: &Reciprocal) -> (u64, u64) {
    let n = (rem as u128 * R as u128 + next as u128) << k.shift;
    let (u1, u0) = ((n >> 64) as u64, n as u64);
    let q = k.v as u128 * u1 as u128 + n;
    let (mut q1, q0) = (((q >> 64) as u64).wrapping_add(1), q as u64);
    let mut r = u0.wrapping_sub(q1.wrapping_mul(k.d));
    if r > q0 {
        q1 = q1.wrapping_sub(1);
        r = r.wrapping_add(k.d);
    }
    if r >= k.d {
        q1 += 1;
        r -= k.d;
    }
    (q1, r >> k.shift)
}

// ---- Division by a long divisor ----------------------------------------------

/// Through `ruint`: convert, scale, divide and convert back.
fn div_binary(x: &W4, y: &W4) -> Out {
    let scaled = to_binary(x) * U512::from(R) * U512::from(R);
    let (q, rem) = scaled.div_rem(to_binary(y));
    let (z, over) = from_binary(q);
    (z, over, !rem.is_zero())
}

fn bench(c: &mut Bench) {
    // Two values of 17 and 18 whole digits and 36 decimal places, whose
    // product fills the type without leaving it.
    let x: W4 = [
        0,
        12_345_678_909_876_543,
        212_345_678_909_876_543,
        211_234_567_890_987_654,
    ];
    let y: W4 = [
        0,
        890_987_654_321_123_456,
        789_098_765_432_112_345,
        678_909_876_543_211_234,
    ];
    let want = mul_limbs9(&x, &y);
    assert!(!want.1 && want.2);
    assert_eq!(mul_words_serial(&x, &y), want);
    assert_eq!(mul_words_independent(&x, &y), want);
    assert_eq!(mul_binary(&x, &y), want);
    // The carries that seldom happen.
    let nines: W4 = [0, R - 1, R - 1, R - 1];
    assert_eq!(
        mul_words_independent(&nines, &nines),
        mul_limbs9(&nines, &nines)
    );
    assert_eq!(mul_words_serial(&nines, &nines), mul_limbs9(&nines, &nines));

    let mut g = c.benchmark_group("mul");
    g.bench_function("limbs_of_9_digits", |b| {
        b.iter(|| mul_limbs9(black_box(&x), black_box(&y)))
    });
    g.bench_function("words_of_18_serial", |b| {
        b.iter(|| mul_words_serial(black_box(&x), black_box(&y)))
    });
    g.bench_function("words_of_18_independent", |b| {
        b.iter(|| mul_words_independent(black_box(&x), black_box(&y)))
    });
    g.bench_function("binary_ruint", |b| {
        b.iter(|| mul_binary(black_box(&x), black_box(&y)))
    });
    g.finish();

    // A dividend of five words and divisors of 3 and of 18 digits.
    let u: [u64; 5] = [
        0,
        1_945,
        612_345_600_000_000_000,
        123_456_789_012_345_678,
        987_654_321_098_765_432,
    ];
    let mut g = c.benchmark_group("div_by_word");
    for (name, d) in [("3_digits", 375u64), ("18_digits", 375_000_000_000_000_001)] {
        let want = div_by_word(&u, |rem, next| step_u128(rem, next, d));
        assert_eq!(div_by_word(&u, |rem, next| step_div64(rem, next, d)), want);
        let k = reciprocal(d);
        assert_eq!(
            div_by_word(&u, |rem, next| step_reciprocal(rem, next, &k)),
            want
        );

        g.bench_function(format!("u128_division/{name}"), |b| {
            b.iter(|| {
                let d = black_box(d);
                div_by_word(black_box(&u), |rem, next| step_u128(rem, next, d))
            })
        });
        g.bench_function(format!("two_32_bit_digits/{name}"), |b| {
            b.iter(|| {
                let d = black_box(d);
                div_by_word(black_box(&u), |rem, next| step_div64(rem, next, d))
            })
        });
        g.bench_function(format!("reciprocal/{name}"), |b| {
            b.iter(|| {
                let k = reciprocal(black_box(d));
                div_by_word(black_box(&u), |rem, next| step_reciprocal(rem, next, &k))
            })
        });
    }
    g.finish();

    // The reciprocal itself, for divisors with the top bit set.
    let mut g = c.benchmark_group("reciprocal");
    let divisors: [u64; 4] = [
        0x9e37_79b9_7f4a_7c15,
        0x8000_0000_0000_0001,
        0xffff_ffff_ffff_fffe,
        375_000_000_000_000_001 << 5,
    ];
    for d in divisors {
        assert_eq!(reciprocal_by_table(d), reciprocal(d).v);
    }
    g.bench_function("two_32_bit_digits", |b| {
        b.iter(|| {
            let mut sum = 0u64;
            for d in black_box(divisors) {
                sum = sum.wrapping_add(reciprocal(d).v);
            }
            sum
        })
    });
    g.bench_function("table", |b| {
        b.iter(|| {
            let mut sum = 0u64;
            for d in black_box(divisors) {
                sum = sum.wrapping_add(reciprocal_by_table(d));
            }
            sum
        })
    });
    g.finish();

    let mut g = c.benchmark_group("div_long");
    let (q, over, inexact) = div_binary(&x, &y);
    assert!(!over && inexact && q[1] == 0 && q[2] < R / 10);
    g.bench_function("binary_ruint", |b| {
        b.iter(|| div_binary(black_box(&x), black_box(&y)))
    });
    g.finish();
}

// ---- 256-bit integers ----------------------------------------------------

/// The 256-bit integers of the crate against two published ones: `ethnum`,
/// which holds two native 128-bit halves, and `ruint`, which holds four
/// 64-bit words as the crate does.
fn bench_int256(c: &mut Bench) {
    use numeric::U256;
    type R256 = Uint<256, 4>;

    // The operands, most significant word first: one that fills the type,
    // and divisors of one, two, three and four words.
    let full: [u64; 4] = [
        0x8f3a_11c2_95d7_40be,
        0x0123_4567_89ab_cdef,
        0xfedc_ba98_7654_3210,
        0x0f1e_2d3c_4b5a_6978,
    ];
    let divisors: [(&str, [u64; 4]); 4] = [
        ("1_word", [0, 0, 0, 0x9e37_79b9_7f4a_7c15]),
        (
            "2_words",
            [0, 0, 0x1234_5678_9abc_def0, 0x9e37_79b9_7f4a_7c15],
        ),
        (
            "3_words",
            [0, 0x0bad_cafe, 0x1234_5678_9abc_def0, 0x9e37_79b9_7f4a_7c15],
        ),
        (
            "4_words",
            [
                0x0000_0000_dead_beef,
                7,
                0x1234_5678_9abc_def0,
                0x9e37_79b9_7f4a_7c15,
            ],
        ),
    ];
    // Two of 128 bits, whose product fills the type and stays in it.
    let half_a: [u64; 4] = [0, 0, 0xfedc_ba98_7654_3210, 0x0f1e_2d3c_4b5a_6978];
    let half_b: [u64; 4] = [0, 0, 0x8f3a_11c2_95d7_40be, 0x0123_4567_89ab_cdef];

    let ours = |w: [u64; 4]| U256::from_words(w);
    let eth = |w: [u64; 4]| {
        ethnum::U256::from_words(
            (w[0] as u128) << 64 | w[1] as u128,
            (w[2] as u128) << 64 | w[3] as u128,
        )
    };
    let ru = |w: [u64; 4]| R256::from_limbs([w[3], w[2], w[1], w[0]]);
    let text = |w: [u64; 4]| ours(w).to_string();

    // The three agree before anything is timed.
    assert_eq!(eth(full).to_string(), text(full));
    assert_eq!(ru(full).to_string(), text(full));
    let product = ours(half_a).checked_mul(ours(half_b)).unwrap();
    assert_eq!((eth(half_a) * eth(half_b)).to_string(), product.to_string());
    assert_eq!((ru(half_a) * ru(half_b)).to_string(), product.to_string());
    let wrapped = ours(full).wrapping_mul(ours(full));
    assert_eq!(
        eth(full).wrapping_mul(eth(full)).to_string(),
        wrapped.to_string()
    );
    assert_eq!(
        ru(full).wrapping_mul(ru(full)).to_string(),
        wrapped.to_string()
    );
    for (_, d) in divisors {
        let (q, r) = ours(full).checked_div_rem(ours(d)).unwrap();
        assert_eq!((eth(full) / eth(d)).to_string(), q.to_string());
        assert_eq!((eth(full) % eth(d)).to_string(), r.to_string());
        let (rq, rr) = ru(full).div_rem(ru(d));
        assert_eq!(
            (rq.to_string(), rr.to_string()),
            (q.to_string(), r.to_string())
        );
    }

    let mut g = c.benchmark_group("int256_mul");
    {
        let (a, b) = (ours(half_a), ours(half_b));
        g.bench_function("words/128x128", |bench| {
            bench.iter(|| black_box(a).overflowing_mul(black_box(b)))
        });
        let (a, b) = (eth(half_a), eth(half_b));
        g.bench_function("ethnum/128x128", |bench| {
            bench.iter(|| black_box(a).overflowing_mul(black_box(b)))
        });
        let (a, b) = (ru(half_a), ru(half_b));
        g.bench_function("ruint/128x128", |bench| {
            bench.iter(|| black_box(a).overflowing_mul(black_box(b)))
        });
        let a = ours(full);
        g.bench_function("words/256x256", |bench| {
            bench.iter(|| black_box(a).overflowing_mul(black_box(a)))
        });
        let a = eth(full);
        g.bench_function("ethnum/256x256", |bench| {
            bench.iter(|| black_box(a).overflowing_mul(black_box(a)))
        });
        let a = ru(full);
        g.bench_function("ruint/256x256", |bench| {
            bench.iter(|| black_box(a).overflowing_mul(black_box(a)))
        });
    }
    g.finish();

    let mut g = c.benchmark_group("int256_div_rem");
    for (name, d) in divisors {
        let (a, b) = (ours(full), ours(d));
        g.bench_function(format!("words/{name}"), |bench| {
            bench.iter(|| black_box(a).checked_div_rem(black_box(b)))
        });
        let (a, b) = (eth(full), eth(d));
        g.bench_function(format!("ethnum/{name}"), |bench| {
            bench.iter(|| {
                let (a, b) = (black_box(a), black_box(b));
                (a / b, a % b)
            })
        });
        let (a, b) = (ru(full), ru(d));
        g.bench_function(format!("ruint/{name}"), |bench| {
            bench.iter(|| black_box(a).div_rem(black_box(b)))
        });
    }
    g.finish();

    let mut g = c.benchmark_group("int256_text");
    {
        let a = ours(full);
        let s = a.to_string();
        let mut buf = Vec::with_capacity(128);
        g.bench_function("words/format", |bench| {
            bench.iter(|| {
                buf.clear();
                write!(buf, "{}", black_box(a)).unwrap();
                black_box(buf.len())
            })
        });
        g.bench_function("words/parse", |bench| {
            bench.iter(|| black_box(s.as_str()).parse::<U256>())
        });
        let a = eth(full);
        g.bench_function("ethnum/format", |bench| {
            bench.iter(|| {
                buf.clear();
                write!(buf, "{}", black_box(a)).unwrap();
                black_box(buf.len())
            })
        });
        g.bench_function("ethnum/parse", |bench| {
            bench.iter(|| black_box(s.as_str()).parse::<ethnum::U256>())
        });
        let a = ru(full);
        g.bench_function("ruint/format", |bench| {
            bench.iter(|| {
                buf.clear();
                write!(buf, "{}", black_box(a)).unwrap();
                black_box(buf.len())
            })
        });
        g.bench_function("ruint/parse", |bench| {
            bench.iter(|| black_box(s.as_str()).parse::<R256>())
        });
    }
    g.finish();
}

fn main() {
    let mut c = Bench::from_args();
    bench(&mut c);
    bench_int256(&mut c);
}
