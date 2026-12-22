# Checks

This crate compares `numeric` with other code. It is a crate of its own, with its own lock file, so nothing it depends on reaches the crate. It holds no code the crate uses.

| Check | What it compares | Needs |
|---|---|---|
| [`tests/schema.rs`](tests/schema.rs) | The crate's hand-written protocol buffer messages with ones generated from the schemas | `prost-build` and `protoc` |
| [`benches/kernels.rs`](benches/kernels.rs) | The crate's multiplication and division with the other ways they could have been built, and its 256-bit integers with two published crates | `ruint` and `ethnum` |

```sh
cargo test     # the schema test
cargo bench    # the comparisons
```

## What the schema test verifies

The crate writes its ten messages out by hand so that the `proto` feature needs neither a code generator nor `protoc`. The test generates the same messages from [`numeric.proto`](../proto/numeric/v1/numeric.proto) and Google's [`decimal.proto`](../proto/google/type/decimal.proto) with `prost-build`. For each message and a range of values it checks that

- both write the same bytes, and report the same length before writing
- each reads what the other wrote
- a field from a later version of the schema is passed over
- a field written twice keeps the later value in both
- the wrong kind of field, a value cut short and text that is not UTF-8 are refused by both
- every message of the schema has a type in the crate.

The [test records](../tests/golden/README.md) of the crate check the same messages against the Go module's.

## Choosing the kernels

Multiplication and division of the decimals are built from two kernels: the product of two values word by word, and the division of a value by one word or by several. The benchmark holds the candidates for each, written out on their own so that they can be timed against each other. Each works on the magnitude of N256, four words of eighteen digits, and they are checked against each other before anything is timed.

Times are median nanoseconds on an Apple M4 Pro with Rust 1.100.1, `ruint` 1.21.1 and `ethnum` 1.5.3.

### The product of two full values

| Candidate | ns |
|---|---:|
| Limbs of nine digits in 32 bits, column sums in 64 | 36.48 |
| Words of eighteen digits, column sums in 128 bits, carries in turn | 10.54 |
| The same, each column reduced on its own | 9.30 |
| Through a 512-bit binary integer (`ruint`): convert, multiply, convert back | 103 |

The crate uses the third. A limb of nine digits is what the Go module's portable build uses, and what its arithmetic is specified in. A word of eighteen digits is two limbs, so the product needs a quarter of the multiplications, and a 128-bit column sum is two instructions on a 64-bit machine. Reducing each column on its own, to a quotient and a remainder below 2 × 10<sup>18</sup>, means no reduction waits for another. The carries are joined afterwards with additions. This is the method of the Go module's 64-bit build.

Going through a binary integer costs more in the conversions than the multiplication saves: a decimal value has to be cut at a decimal place afterwards, which is a division by a power of ten.

### Division by one word

A divisor of up to eighteen digits, which is nearly every divisor in practice, is divided into the dividend a word at a time. Each step divides a number of up to 36 digits by the divisor. The figures are for a dividend of five words.

| Candidate | 3-digit divisor | 18-digit divisor |
|---|---:|---:|
| A 128-bit division, as the language writes it | 24.05 | 45.72 |
| Two divisions of 64 bits by 32, as Go's `bits.Div64` | 21.61 | 23.56 |
| A reciprocal worked out once, then two multiplications a step | 18.27 | 19.34 |

The crate uses the third, the division of Möller and Granlund. A 128-bit division is a call to a general routine, since the machine has no instruction for it. The reciprocal costs about one division to work out, and pays for itself from the fourth step.

The reciprocal itself can be worked out two ways: by one division of 128 bits by 64, done as two of 64 by 32, or with no division, from a table of 256 first estimates and three steps of refinement, as the same paper gives. Four in a row took 8.89 ns by division and 6.50 ns from the table.

The crate uses the division. The table is faster when reciprocals are all there is to do, since its multiplications for one divisor overlap with the next. Inside a division there is one reciprocal and the first step waits for it, and there the chain of seven multiplications is no shorter than two divisions on this machine. With the table, a full N256 division took 68.5 ns in place of 64.8 ns when the two were compared, N128 and N512 came out 2% to 4% faster and N256, the default type, 4% to 8% slower.

### Division by a long divisor

A value of 54 digits divided by one of 53 in N256.

| Candidate | ns |
|---|---:|
| Knuth's algorithm D on limbs of nine digits, as the Go module | 131 |
| Through a 512-bit binary integer (`ruint`): convert, divide, convert back | 81.54 |
| Knuth's algorithm D on words of eighteen digits | 67.95 |

The first and last are the public `/` operator and include reading the operands and setting the marks. The first was measured before the change of kernel and is not in the benchmark. The second is the kernel alone. The crate uses the last. With words in place of limbs the quotient has half as many digits to find and each takes half as many multiplications. The estimate of each quotient word is a division by the same word of the divisor every time, so it uses the same reciprocal as division by one word.

## The 256-bit integers

The candidates are the crate's own four words, and two published crates: `ethnum`, which holds two native 128-bit halves, and `ruint`, which holds four words. All three are checked against each other before anything is timed. The value fills the type, `0x8f3a11c2…4b5a6978`, with divisors of one to four words.

| Operation | Own words | `ethnum` | `ruint` |
|---|---:|---:|---:|
| Multiply two 128-bit values, with the range flag | 2.01 | 2.56 | 2.59 |
| Multiply two full values, with the range flag | 2.49 | 2.56 | 2.53 |
| Quotient and remainder by one word | 12.27 | 85.11 | 9.17 |
| Quotient and remainder by two words | 20.51 | 60.19 | 16.66 |
| Quotient and remainder by three words | 19.86 | 68.97 | 16.76 |
| Quotient and remainder by four words | 15.39 | 40.11 | 12.45 |
| Format 77 digits | 67.19 | 451 | 77.32 |
| Parse 77 digits | 51.30 | 158 | 48.07 |

The crate uses its own words, and no other crate.

- **Multiplication** works out only the ten products of words that reach the low 256 bits. The other six lie wholly beyond them, so they matter only for being zero or not, which is a comparison. Two values of 128 bits take four products and cannot be out of range.
- **Division** is Knuth's algorithm D on the words, with the reciprocal of the divisor's first word in place of a division at each step. A divisor of two words uses Möller and Granlund's division of three words by two, which needs no correction against the rest of the divisor. Two values of 128 bits use the machine's own division.
- **Text** is read and written nineteen digits at a time, the most a word holds. A value that fits the native 128 bits is written by the standard library.

`ruint` divides a full value faster, taking 16% to 25% less time, and reads 77 digits a little faster. The crate's own words are faster at multiplying two 128-bit values and at writing text, and level at multiplying two full values. `ethnum` divides through a general 128-bit routine and writes text a digit at a time.
