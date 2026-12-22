//! A small benchmark harness on the standard library alone.
//!
//! It times a closure the way Go's `testing.B` does, so that the figures
//! read side by side with the Go module's: the closure is run in a loop
//! whose length is raised until one run takes the target time, and that run
//! is then repeated. The figure reported is the median, in nanoseconds for
//! one call.
//!
//! ```text
//! cargo bench --bench decimals              every benchmark of the file
//! cargo bench --bench decimals -- n256/div  those whose name contains this
//! ```
//!
//! Two variables change the measurement. `NUMERIC_BENCH_MS` is the target
//! time of a run in milliseconds, 250 unless set, and `NUMERIC_BENCH_RUNS`
//! is the number of runs, 3 unless set.
//!
//! `cargo test --all-targets` builds the benchmarks too and starts each
//! without the `--bench` flag that `cargo bench` passes. Each benchmark is
//! then run once and not timed, which shows that it still works.
#![allow(dead_code)]

use std::hint::black_box;
use std::time::{Duration, Instant};

/// The benchmarks of one program: what was asked for and how to time it.
pub struct Bench {
    /// Whether to time the benchmarks, or only to run each once.
    timed: bool,
    filters: Vec<String>,
    target: Duration,
    runs: usize,
}

impl Bench {
    /// Reads the filters from the command line and the timing from the
    /// environment.
    pub fn from_args() -> Bench {
        let number = |name: &str, default: u64| {
            std::env::var(name)
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|&v| v > 0)
                .unwrap_or(default)
        };
        Bench {
            timed: std::env::args().any(|a| a == "--bench"),
            // Cargo passes flags of its own, such as --bench.
            filters: std::env::args()
                .skip(1)
                .filter(|a| !a.starts_with('-'))
                .collect(),
            target: Duration::from_millis(number("NUMERIC_BENCH_MS", 250)),
            runs: number("NUMERIC_BENCH_RUNS", 3) as usize,
        }
    }

    /// Starts a group, whose name goes before the name of each benchmark.
    pub fn benchmark_group(&mut self, name: impl Into<String>) -> Group<'_> {
        Group {
            bench: self,
            name: name.into(),
        }
    }

    fn wanted(&self, name: &str) -> bool {
        self.filters.is_empty() || self.filters.iter().any(|f| name.contains(f.as_str()))
    }

    fn run(&self, name: &str, mut body: impl FnMut(&mut Bencher)) {
        if !self.wanted(name) {
            return;
        }
        let mut b = Bencher {
            iters: 1,
            elapsed: Duration::ZERO,
        };
        if !self.timed {
            body(&mut b);
            println!("{name} ... ok");
            return;
        }
        // Raise the length of the loop until one run takes the target time.
        loop {
            body(&mut b);
            if b.elapsed >= self.target || b.iters >= 1 << 40 {
                break;
            }
            let per = (b.elapsed.as_nanos() as f64 / b.iters as f64).max(0.01);
            let goal = (self.target.as_nanos() as f64 / per * 1.2) as u64;
            b.iters = goal.clamp(b.iters + 1, b.iters.saturating_mul(100));
        }
        let mut times: Vec<f64> = (0..self.runs)
            .map(|_| {
                body(&mut b);
                b.elapsed.as_nanos() as f64 / b.iters as f64
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let median = times[times.len() / 2];
        println!(
            "{name:<40} {median:>10.2} ns/op   ({:.2} to {:.2}, {} calls a run)",
            times[0],
            times[times.len() - 1],
            b.iters
        );
    }
}

/// A group of benchmarks that share the first part of their names.
pub struct Group<'a> {
    bench: &'a Bench,
    name: String,
}

impl Group<'_> {
    /// Times `body`, which calls [`Bencher::iter`] once.
    pub fn bench_function(
        &mut self,
        name: impl AsRef<str>,
        body: impl FnMut(&mut Bencher),
    ) -> &mut Self {
        let name = format!("{}/{}", self.name, name.as_ref());
        self.bench.run(&name, body);
        self
    }

    /// Ends the group.
    pub fn finish(self) {}
}

/// What a benchmark is handed to time itself with.
pub struct Bencher {
    iters: u64,
    elapsed: Duration,
}

impl Bencher {
    /// Runs `f` as many times as this run asks for, and times the lot. The
    /// result of each call is kept from the optimiser.
    pub fn iter<R>(&mut self, mut f: impl FnMut() -> R) {
        let start = Instant::now();
        for _ in 0..self.iters {
            black_box(f());
        }
        self.elapsed = start.elapsed();
    }
}
