//! Benchmarks of the integers, on the operands the Go module's
//! benchmarks use, so that the two can be read side by side.

#[path = "harness/mod.rs"]
mod harness;

use std::hint::black_box;
use std::io::Write;

use harness::Bench;

use numeric::{I128, I256, U128, U256};

const A: &str = "123456789012345678901234567890";
const B: &str = "987654321098765432";
const C: &str = "12345678901234567890123";

macro_rules! bench_int {
    ($fn:ident, $ty:ty, $name:literal) => {
        fn $fn(c: &mut Bench) {
            let a: $ty = A.parse().unwrap();
            let b: $ty = B.parse().unwrap();
            let two_words: $ty = C.parse().unwrap();
            let mut g = c.benchmark_group($name);

            g.bench_function("add", |bench| {
                bench.iter(|| black_box(a).checked_add(black_box(b)))
            });
            g.bench_function("sub", |bench| {
                bench.iter(|| black_box(a).checked_sub(black_box(b)))
            });
            g.bench_function("mul", |bench| {
                bench.iter(|| black_box(b).checked_mul(black_box(b)))
            });
            g.bench_function("div_by_one_word", |bench| {
                bench.iter(|| black_box(a).checked_div(black_box(b)))
            });
            g.bench_function("div_by_two_words", |bench| {
                bench.iter(|| black_box(a).checked_div(black_box(two_words)))
            });
            g.bench_function("cmp", |bench| {
                bench.iter(|| black_box(a).cmp(&black_box(b)))
            });
            g.bench_function("append_text", |bench| {
                let mut buf = Vec::with_capacity(128);
                bench.iter(|| {
                    buf.clear();
                    write!(buf, "{}", black_box(a)).unwrap();
                    black_box(buf.len())
                })
            });
            g.bench_function("from_str", |bench| {
                bench.iter(|| black_box(A).parse::<$ty>())
            });
            g.bench_function("to_be_bytes", |bench| {
                bench.iter(|| black_box(a).to_be_bytes())
            });
            g.finish();
        }
    };
}

bench_int!(bench_i128, I128, "i128");
bench_int!(bench_u128, U128, "u128");
bench_int!(bench_i256, I256, "i256");
bench_int!(bench_u256, U256, "u256");

fn main() {
    let mut c = Bench::from_args();
    bench_i128(&mut c);
    bench_u128(&mut c);
    bench_i256(&mut c);
    bench_u256(&mut c);
}
