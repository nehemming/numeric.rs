# Benchmark results

Times are median nanoseconds per operation across three 250 ms runs on an Apple M4 Pro (`darwin/arm64`), with Rust 1.100.1 and Go 1.27.2. Lower is better. The Go figures are from the Go module at `da46e9e`, run on the same machine in the same session. Nothing in either set allocates unless a row says so.

## Summary

How many times faster the Rust crate is than the Go module. A figure below 1.0× means the Go module is faster.

| Operation | N128 | N192 | N256 | N384 | N512 | I128 | U128 | I256 | U256 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Add | 1.2× | 1.1× | 1.1× | 5.8× | 5.6× | 2.9× | 2.7× | 1.4× | 1.3× |
| Subtract | 1.3× | 1.0× | 1.4× | 6.1× | 5.5× | 2.9× | 2.8× | 1.3× | 1.3× |
| Multiply | 1.1× | 1.0× | 0.8× | 7.2× | 6.6× | 4.2× | 2.8× | 1.1× | 0.7× |
| Divide | 1.6× | 1.2× | 1.0× | 1.7× | 1.7× | 1.3× | 1.0× | 2.3× | 2.3× |
| Compare | 2.8× | 2.1× | 1.9× | 5.3× | 4.9× | 3.2× | 3.1× | 1.4× | 1.4× |
| Parse | 1.7× | 1.8× | 1.7× | 1.8× | 1.9× | 1.5× | 1.3× | 1.5× | 1.5× |
| Format into a reusable buffer | 0.7× | 0.7× | 0.7× | 0.7× | 0.8× | 2.3× | 2.3× | 2.3× | 2.2× |

The two harnesses differ. Go's loop stores each result in a package variable, which costs about 1.7 ns per iteration and sets the floor for its fastest rows. This crate's [harness](harness/mod.rs) keeps the result from the optimiser with `black_box`, which costs about 0.5 ns. Read the add, subtract and compare rows as "both are a few machine instructions". The division, formatting and parsing rows are well clear of the floor.

## I128 and U128

The Rust types hold a native `i128` or `u128`. The Go types hold two 64-bit words and divide with Knuth's algorithm D.

| Operation | I128 Rust | I128 Go | U128 Rust | U128 Go |
|---|---:|---:|---:|---:|
| Add | 0.60 | 1.73 | 0.65 | 1.72 |
| Subtract | 0.59 | 1.71 | 0.60 | 1.69 |
| Multiply | 0.65 | 2.72 | 0.61 | 1.73 |
| Divide by one word | 4.95 | 6.30 | 4.03 | 4.23 |
| Divide by two words | 3.08 | 15.96 | 2.25 | 13.82 |
| Compare | 0.53 | 1.71 | 0.54 | 1.67 |
| Format into a reused buffer | 13.94 | 32.74 | 13.81 | 31.77 |
| Parse 30 digits | 17.96 | 26.11 | 18.32 | 24.05 |
| Binary form | 0.44 | 1.78 | 0.45 | 1.74 |

The operands are those of the Go benchmarks: `123456789012345678901234567890` and `987654321098765432`, with `12345678901234567890123` as the two-word divisor. Multiply squares the second.

## I256 and U256

Both languages hold four 64-bit words. The first table uses the operands of the Go module's own benchmarks, the same as for the 128-bit types above, so every value fits in two words.

| Operation | I256 Rust | I256 Go | U256 Rust | U256 Go |
|---|---:|---:|---:|---:|
| Add | 1.27 | 1.73 | 1.27 | 1.70 |
| Subtract | 1.29 | 1.73 | 1.36 | 1.70 |
| Multiply | 3.46 | 3.66 | 2.35 | 1.73 |
| Divide by one word | 8.81 | 19.86 | 7.03 | 16.36 |
| Divide by two words | 7.28 | 22.27 | 5.41 | 17.04 |
| Compare | 1.23 | 1.74 | 1.24 | 1.72 |
| Format into a reused buffer | 16.33 | 37.12 | 16.24 | 35.81 |
| Parse 30 digits | 19.08 | 28.91 | 18.35 | 27.53 |
| Binary form | 0.66 | 2.21 | 0.67 | 2.28 |

Rust is behind in one row: squaring a one-word value as a U256. Go's figure there is at the floor of its harness, and the Rust figure is about a nanosecond above the floor of its own, which is the call into the multiplication and a 32-byte result returned through memory.

The second table uses a value that fills the type, `0x8f3a11c2…4b5a6978`, and divisors of one to four words. The Go figures are from [`go/int256_test.go.tmpl`](go/int256_test.go.tmpl) and the Rust figures from the `int256` groups of [`checks/benches/kernels.rs`](../checks/benches/kernels.rs).

| Operation | Rust U256 | Go U256 |
|---|---:|---:|
| Multiply two 128-bit values | 2.01 | 13.27 |
| Multiply two full values, which wraps | 2.49 | 13.07 |
| Quotient and remainder by one word | 12.27 | 22.32 |
| Quotient and remainder by two words | 20.51 | 36.70 |
| Quotient and remainder by three words | 19.86 | 31.31 |
| Quotient and remainder by four words | 15.39 | 21.81 |
| Format 77 digits | 67.19 | 103 |
| Parse 77 digits | 51.30 | 66.40 |

## Decimals

Each type holds its digits in 64-bit words of eighteen. The first group of rows uses the operands of the Go module's own benchmarks, `19456.123456` and `3.75`. The rows marked Full use two values that fill the type: half its whole digits and all its decimal places, such as `123456789.098765432112345678` and `98765432.321123456789098765` for N128.

| Operation | N128 Rust | N128 Go | N192 Rust | N192 Go | N256 Rust | N256 Go |
|---|---:|---:|---:|---:|---:|---:|
| Add | 1.99 | 2.47 | 1.81 | 1.92 | 2.05 | 2.23 |
| Subtract | 2.23 | 2.90 | 2.29 | 2.34 | 2.09 | 2.84 |
| Multiply | 3.46 | 3.64 | 4.66 | 4.81 | 5.08 | 4.27 |
| Divide | 14.73 | 24.22 | 18.74 | 22.90 | 22.07 | 22.86 |
| Compare | 0.72 | 2.04 | 0.85 | 1.74 | 0.93 | 1.76 |
| Round to 2 places, half even | 6.53 | 6.17 | 5.71 | 5.55 | 5.70 | 5.49 |
| Parse | 17.82 | 30.46 | 17.37 | 31.72 | 17.46 | 29.90 |
| Format into a reused buffer | 27.27 | 18.13 | 25.94 | 18.06 | 26.90 | 18.03 |
| Sum of 8 | 8.22 | 19.27 | 10.24 | 19.05 | 17.34 | 20.62 |
| Tenth power of 3.75 | 24.13 | 53.33 | 22.56 | 52.06 | 32.54 | 60.80 |
| Binary form | 0.73 | 1.69 | 3.75 | 4.41 | 4.29 | 5.17 |
| Full: add | 2.00 | 2.47 | 1.75 | 1.97 | 2.00 | 2.26 |
| Full: multiply | 4.37 | 3.65 | 8.79 | 8.47 | 12.21 | 11.01 |
| Full: divide | 39.36 | 104 | 67.44 | 134 | 67.95 | 151 |
| Full: quotient and remainder | 40.81 | 55.66 | 44.97 | 70.03 | 45.13 | 82.09 |
| Full: round to 7 places | 6.83 | 6.43 | 5.94 | 5.79 | 6.14 | 5.78 |
| Full: parse | 42.03 | 60.87 | 75.33 | 95.95 | 86.65 | 117 |
| Full: format | 28.23 | 17.41 | 33.83 | 23.19 | 31.53 | 25.57 |

| Operation | N384 Rust | N384 Go | N512 Rust | N512 Go |
|---|---:|---:|---:|---:|
| Add | 2.73 | 15.83 | 3.87 | 21.67 |
| Subtract | 2.83 | 17.15 | 4.15 | 22.91 |
| Multiply | 6.28 | 45.24 | 7.96 | 52.43 |
| Divide | 32.48 | 53.64 | 34.83 | 60.42 |
| Compare | 1.14 | 6.06 | 1.76 | 8.65 |
| Round to 2 places, half even | 6.76 | 14.07 | 6.85 | 15.99 |
| Parse | 18.24 | 32.21 | 17.38 | 32.64 |
| Format into a reused buffer | 28.28 | 20.58 | 26.69 | 22.17 |
| Sum of 8 | 23.42 | 109 | 26.98 | 140 |
| Tenth power of 3.75 | 32.97 | 167 | 33.57 | 220 |
| Binary form | 6.25 | 7.47 | 8.34 | 10.10 |
| Full: add | 2.69 | 15.82 | 3.92 | 21.88 |
| Full: multiply | 32.41 | 79.59 | 41.14 | 103 |
| Full: divide | 130 | 300 | 148 | 349 |
| Full: quotient and remainder | 63.31 | 125 | 66.62 | 151 |
| Full: round to 7 places | 7.23 | 13.91 | 7.37 | 16.15 |
| Full: parse | 158 | 185 | 179 | 224 |
| Full: format | 36.54 | 37.98 | 44.16 | 45.60 |

The Go module holds N128, N192 and N256 in words of eighteen digits on 64-bit machines, and its arithmetic for them is the same as this crate's, word for word. N384 and N512 it holds in limbs of nine digits, with loops over the limbs. This crate uses one engine for all five, which is why the two widest types gain most: a full multiplication and a full division take under half the time, and addition a fifth.

In the three narrower types Rust is ahead by most where the work is longest. Dividing by a divisor of many digits takes about half the time or less, a power about half, and parsing 20% to 45% less.

The Go figures come from [`go`](go), which holds the same benchmarks written against the Go module, so that both sides time the same operands.

## Whole pieces of work

The work the Go module's README reports, on the same inputs, all in N256 but the last two rows. The Rust side is [`workloads.rs`](workloads.rs) and the Go side the module's own benchmarks.

| Work | Rust | Go | Unit |
|---|---:|---:|---|
| Running balance of mixed credits and debits, per entry | 10.10 | 8.09 | ns |
| Divide a full-width value by `7.000000001000000002000000003` | 82.28 | 168 | ns |
| Band 1,000 sorted price levels into ticks of 0.25 | 7.7 | 11.2 | µs |
| Band 1,000 shuffled price levels | 59.7 | 76.5 | µs |
| Text as a new string, which allocates once | 39.40 | 26.46 | ns |
| Widen two N192 values to N384 and multiply | 7.17 | 65.89 | ns |
| Widen two N256 values to N512 and multiply | 13.41 | 79.65 | ns |

## Where Rust is behind

- **Formatting a decimal,** by 20% to 60%. `Display` goes through the standard formatter, which costs about 6 ns before a digit is written, and safe code must check that the finished text is UTF-8, which costs about 4 ns more. Go appends bytes to a slice with neither step. The digits themselves take about the same time in both. A new string costs the same again on top.
- **Multiplying in N256,** by about a fifth, and a full multiplication in N128, N192 and N256 by 4% to 20%. Go passes a value of up to four words in registers. Rust passes anything over two words through memory.
- **A running balance,** by about a quarter. The entries change sign and size from one to the next, so each addition takes the general path, and that path is shorter in Go.
- **Rounding** in the three narrower types, by under half a nanosecond.
- **Squaring a one-word U256,** as above.

## Running them

```sh
cargo bench                              # every benchmark of the crate
cargo bench --bench decimals -- n256/    # those whose name contains this
(cd checks && cargo bench)               # the comparisons with other code
```

`NUMERIC_BENCH_MS` sets the length of a run in milliseconds, 250 unless set, and `NUMERIC_BENCH_RUNS` the number of runs, 3 unless set.

For the Go side, with a checkout of the Go module beside this repository:

```sh
benches/go/run.sh                        # the matched decimal and 256-bit benchmarks
NUMERIC_GO=/path/to/numeric benches/go/run.sh
```

The Go module's own benchmarks, which the integer tables and the pieces of work use, run from its root:

```sh
go test -p 1 -run '^$' -bench . -benchmem -benchtime 250ms -count 3 \
    . ./internal/dec36 ./n128 ./i128 ./u128 ./i256 ./u256
```
