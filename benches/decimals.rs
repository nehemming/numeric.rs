//! Benchmarks of the decimal types. The first group of operands is that of
//! the Go module's own benchmarks, a price and a rate; the second fills the
//! type, so that the long paths of multiplication and division are timed
//! too. `benches/go` holds the same benchmarks for the Go module.

#[path = "harness/mod.rs"]
mod harness;

use std::hint::black_box;
use std::io::Write;

use harness::Bench;

use numeric::{N128, N192, N256, N384, N512, RoundMode};

/// Operands that fill a type of `whole` digits and `places` decimals: two
/// values of half the whole digits and every decimal place, so that their
/// product stays in range, and a divisor of many digits.
fn full(whole: usize, places: usize) -> (String, String) {
    const DIGITS: &str = "1234567890987654321";
    let digits =
        |n: usize, skip: usize| -> String { DIGITS.chars().cycle().skip(skip).take(n).collect() };
    let a = format!("{}.{}", digits(whole / 2, 0), digits(places, 3));
    let b = format!("{}.{}", digits(whole / 2 - 1, 7), digits(places, 11));
    (a, b)
}

macro_rules! bench_decimal {
    ($fn:ident, $ty:ty, $name:literal) => {
        fn $fn(c: &mut Bench) {
            type T = $ty;
            let a: T = "19456.123456".parse().unwrap();
            let b: T = "3.75".parse().unwrap();
            let (wide_a, wide_b) = full(T::WHOLE_DIGITS as usize, T::DECIMAL_PLACES as usize);
            let (x, y): (T, T) = (wide_a.parse().unwrap(), wide_b.parse().unwrap());
            assert!(x.is_exact() && y.is_exact() && !(x * y).has_overflow());
            let mut g = c.benchmark_group($name);

            g.bench_function("add", |bench| bench.iter(|| black_box(a) + black_box(b)));
            g.bench_function("sub", |bench| bench.iter(|| black_box(a) - black_box(b)));
            g.bench_function("mul", |bench| bench.iter(|| black_box(a) * black_box(b)));
            g.bench_function("div", |bench| bench.iter(|| black_box(a) / black_box(b)));
            g.bench_function("cmp", |bench| {
                bench.iter(|| black_box(a).cmp(&black_box(b)))
            });
            g.bench_function("round", |bench| {
                bench.iter(|| black_box(a).round(2, RoundMode::HalfEven))
            });
            g.bench_function("from_str", |bench| {
                bench.iter(|| black_box("19456.123456").parse::<T>())
            });
            g.bench_function("append_text", |bench| {
                let mut buf = Vec::with_capacity(256);
                bench.iter(|| {
                    buf.clear();
                    write!(buf, "{}", black_box(a)).unwrap();
                    black_box(buf.len())
                })
            });
            g.bench_function("sum", |bench| {
                let vals = [a, b, a, b, a, b, a, b];
                bench.iter(|| T::sum(black_box(&vals)))
            });

            g.bench_function("full_add", |bench| {
                bench.iter(|| black_box(x) + black_box(y))
            });
            g.bench_function("full_mul", |bench| {
                bench.iter(|| black_box(x) * black_box(y))
            });
            g.bench_function("full_div", |bench| {
                bench.iter(|| black_box(x) / black_box(y))
            });
            g.bench_function("full_div_rem", |bench| {
                bench.iter(|| black_box(x).div_rem(black_box(y)))
            });
            g.bench_function("full_round", |bench| {
                bench.iter(|| black_box(x).round(7, RoundMode::HalfEven))
            });
            g.bench_function("full_from_str", |bench| {
                bench.iter(|| black_box(wide_a.as_str()).parse::<T>())
            });
            g.bench_function("full_append_text", |bench| {
                let mut buf = Vec::with_capacity(256);
                bench.iter(|| {
                    buf.clear();
                    write!(buf, "{}", black_box(x)).unwrap();
                    black_box(buf.len())
                })
            });
            g.bench_function("pow_10", |bench| bench.iter(|| black_box(b).pow(10)));
            g.bench_function("to_be_bytes", |bench| {
                bench.iter(|| black_box(x).to_be_bytes())
            });
            g.finish();
        }
    };
}

bench_decimal!(bench_n128, N128, "n128");
bench_decimal!(bench_n192, N192, "n192");
bench_decimal!(bench_n256, N256, "n256");
bench_decimal!(bench_n384, N384, "n384");
bench_decimal!(bench_n512, N512, "n512");

fn main() {
    let mut c = Bench::from_args();
    bench_n128(&mut c);
    bench_n192(&mut c);
    bench_n256(&mut c);
    bench_n384(&mut c);
    bench_n512(&mut c);
}
