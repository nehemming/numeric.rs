//! Benchmarks of whole pieces of work, where the others time one operation
//! on one pair of operands. They are those the Go module's README reports,
//! on the same inputs: a running balance, a division by a long divisor,
//! the banding of a thousand price levels, and widening two values before
//! multiplying them.

#[path = "harness/mod.rs"]
mod harness;

use std::hint::black_box;

use harness::Bench;
use numeric::{N192, N256, N384, N512, RoundMode};

/// A full-period generator, for an order that does not repeat within a run:
/// a processor learns a short repeating sequence of branches by heart, and
/// would then show none of the cost of guessing wrong.
fn next(i: u32) -> u32 {
    i.wrapping_mul(1_664_525).wrapping_add(1_013_904_223)
}

/// A generator for the inputs, the same on every run.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
}

#[derive(Clone, Copy)]
struct Level {
    price: N256,
    qty: N256,
}

fn bench_balance(c: &mut Bench) {
    // Exact amounts in cents, credits and debits mixed, in a table that
    // fits the first-level cache.
    const VARIED: usize = 2048;
    let mut r = Rng(1);
    let cents: Vec<N256> = (0..VARIED)
        .map(|_| N256::from(r.below(2_000_000) as i64 - 1_000_000) / N256::from(100))
        .collect();

    let mut g = c.benchmark_group("n256");
    g.bench_function("balance", |bench| {
        // Each sum waits for the one before, as in a ledger, and only the
        // last is looked at.
        let (mut acc, mut i) = (N256::ZERO, 0u32);
        bench.iter(|| {
            acc += cents[(i >> 16) as usize % VARIED];
            i = next(i);
        });
        black_box(acc);
    });
    g.finish();
}

fn bench_divide(c: &mut Bench) {
    let wide: N256 = "123456789012345678901234567890123456.123456789012345678901234567890123456"
        .parse()
        .unwrap();
    let long: N256 = "7.000000001000000002000000003".parse().unwrap();
    let price: N256 = "12345.6789".parse().unwrap();

    let mut g = c.benchmark_group("n256");
    g.bench_function("div_by_long_divisor", |bench| {
        bench.iter(|| black_box(wide) / black_box(long))
    });
    g.bench_function("to_string", |bench| {
        bench.iter(|| black_box(price).to_string())
    });
    g.finish();
}

fn bench_band(c: &mut Bench) {
    // A thousand price levels a cent apart, banded into ticks of 0.25 as a
    // level-2 feed would be: once in price order, which is a single pass,
    // and once shuffled. The time is for the whole list.
    let sorted: Vec<Level> = (0..1000)
        .map(|i| Level {
            price: N256::from(10_000 + i) / N256::from(100),
            qty: N256::from(i + 1),
        })
        .collect();
    let mut shuffled = sorted.clone();
    let mut r = Rng(1);
    for i in (1..shuffled.len()).rev() {
        shuffled.swap(i, r.below(i as u64 + 1) as usize);
    }
    let tick: N256 = "0.25".parse().unwrap();
    let mut out: Vec<Level> = Vec::with_capacity(sorted.len());

    let mut g = c.benchmark_group("n256");
    for (name, levels) in [("band_sorted", &sorted), ("band_shuffled", &shuffled)] {
        g.bench_function(name, |bench| {
            bench.iter(|| {
                out.clear();
                N256::band(
                    &mut out,
                    levels.iter().copied(),
                    tick,
                    RoundMode::Floor,
                    |l| &mut l.price,
                    |band, l| band.qty += l.qty,
                );
                out.len()
            })
        });
    }
    g.finish();
}

fn bench_widen(c: &mut Bench) {
    // Starting at storage precision, widen both factors before multiplying.
    let x: N192 = "12345.6789".parse().unwrap();
    let y: N192 = "987.654".parse().unwrap();
    let (u, v) = (N256::from(x), N256::from(y));

    let mut g = c.benchmark_group("widen_and_multiply");
    g.bench_function("n192_to_n384", |bench| {
        bench.iter(|| N384::from(black_box(x)) * N384::from(black_box(y)))
    });
    g.bench_function("n256_to_n512", |bench| {
        bench.iter(|| N512::from(black_box(u)) * N512::from(black_box(v)))
    });
    g.finish();
}

fn main() {
    let mut c = Bench::from_args();
    bench_balance(&mut c);
    bench_divide(&mut c);
    bench_band(&mut c);
    bench_widen(&mut c);
}
