# numeric

[![Build](https://github.com/nehemming/numeric.rs/actions/workflows/ci.yml/badge.svg)](https://github.com/nehemming/numeric.rs/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/numeric-rs)](https://crates.io/crates/numeric-rs)
[![Docs](https://docs.rs/numeric-rs/badge.svg)](https://docs.rs/numeric-rs)
[![codecov](https://codecov.io/gh/nehemming/numeric.rs/branch/main/graph/badge.svg)](https://codecov.io/gh/nehemming/numeric.rs)
[![License](https://img.shields.io/github/license/nehemming/numeric.rs)](https://github.com/nehemming/numeric.rs/blob/main/LICENSE)

Numeric brings **fixed-point decimals and checked integers** to Rust. Use it to calculate fees, total a ledger or price an order book when you know the range and precision your calculations need.

It is the Rust counterpart of the Go module [`github.com/nehemming/numeric`](https://github.com/nehemming/numeric). Both have the same nine types, the same text and the same bytes, so a value written by one language reads back unchanged in the other.

## Features

- **No dependencies.** The crate uses only the Rust standard library. [Two optional features](#formatting-and-storage) add `serde` and protocol buffers, each with one crate and what it is built on.
- **No unsafe code.** The crate is built with `#![forbid(unsafe_code)]`.
- **Zero heap allocations** for arithmetic, comparisons, rounding, parsing and formatting into a buffer. [Allocation tests](tests/alloc.rs) check this across the public API.
- **Fast decimal arithmetic.** In [our benchmarks](#performance) on an Apple M4 Pro, N256 addition took 2.05 ns and multiplication took 5.08 ns per operation.
- **Predictable memory use.** [Five decimals and four integers](#choosing-a-type) occupy 16 to 64 bytes per value. Every type is `Copy` and holds no pointers.
- **Visible precision loss.** Decimals flag discarded digits and overflow. Checked integers return `None`.
- **Precise rounding.** Choose from [seven rounding modes](#rounding), round to significant digits or use `quantize` for tick sizes.
- **Exact intermediate products.** [Widen two exact N256 inputs to N512](#using-a-wider-intermediate) to keep every digit of their product.
- **The same values as Go.** [Test records written by the Go module](#how-it-is-tested) pin the text, bytes, JSON, protocol buffer messages and arithmetic of the two together.

[Quick start](#quick-start) · [Choosing a type](#choosing-a-type) · [Performance](#performance) · [Rounding](#rounding) · [Result flags](#inexact-results-overflow-and-nan) · [Proof and limits](#proof-and-limits) · [Coming from Go](#coming-from-the-go-module)

## Quick start

Add the crate with Rust 1.87 or later. The package is `numeric-rs` and the library it provides is `numeric`, so code imports from `numeric`.

```toml
[dependencies]
numeric-rs = "0.1"
```

For three items at 19.99 each, calculate 7.25% tax on the subtotal. Round the tax once to the nearest cent using half-even rounding.

```rust
use numeric::{Error, Numeric, RoundMode};

fn main() -> Result<(), Error> {
    let price: Numeric = "19.99".parse()?;
    let qty = Numeric::from(3);
    let rate: Numeric = "0.0725".parse()?;

    let net = price * qty; // 59.97
    let tax = (net * rate).round(2, RoundMode::HalfEven); // 4.35
    let total = net + tax;
    if !total.is_exact() {
        println!("Cannot invoice {total}");
        return Ok(());
    }
    assert_eq!(format!("{total:.2}"), "64.32");
    Ok(())
}
```

`str::parse` suits known constants and Numeric's own text. For user input, [use `from_str_exact`](#reading-decimals) and handle the error. A precision such as `{total:.2}` formats a value for display and can hide an inexact result.

## Choosing a type

Each type has its own module. Use that module directly for one type, or use the names at the top of the crate for all nine together.

**The default is N256.** `numeric::Numeric`, `numeric::N256` and `numeric::n256::Numeric` are the same Rust type.

### Decimal and integer representations

The letter identifies the representation. The number gives the size in bits. All three families can represent the same amount exactly when you choose the right unit.

| Family | Representation | Example for a credit of $12.34 |
|---|---|---|
| **N** | Signed decimal with a fixed number of fractional places | `12.34` dollars |
| **I** | Signed binary integer in two's complement | `1234` cents, or `-1234` for a debit |
| **U** | Unsigned binary integer | `1234` cents as a non-negative count |

**N uses a fixed decimal scale.** Each 64-bit word holds 18 decimal digits (base 10<sup>18</sup>). For example, N128 stores `12.34` as a whole part of `12` and a fractional part of `340000000000000000` × 10<sup>−18</sup>. The decimal point stays fixed, so prices and rates share a predictable step.

**I and U use base 2<sup>64</sup>**, with each word holding 64 binary digits. The application chooses the unit. With cents as the unit, one integer step is exactly `0.01` dollars. Use I when the sign carries meaning and U for non-negative quantities.

### Decimals

All five decimals are signed. Minimum and maximum are inclusive. The step is the spacing between consecutive values.

| Module and type | Top-level name | Bytes | Whole digits | Decimal places | Minimum | Maximum | Step |
|---|---|---:|---:|---:|---|---|---|
| [`n128::Numeric`](docs/n128.md) | `N128` | 16 | 18 | 18 | −10<sup>18</sup> + 10<sup>−18</sup> | 10<sup>18</sup> − 10<sup>−18</sup> | 10<sup>−18</sup> |
| [`n192::Numeric`](docs/n192.md) | `N192` | 24 | 18 | 36 | −10<sup>18</sup> + 10<sup>−36</sup> | 10<sup>18</sup> − 10<sup>−36</sup> | 10<sup>−36</sup> |
| [`n256::Numeric`](docs/n256.md) | `Numeric` or `N256` | 32 | 36 | 36 | −10<sup>36</sup> + 10<sup>−36</sup> | 10<sup>36</sup> − 10<sup>−36</sup> | 10<sup>−36</sup> |
| [`n384::Numeric`](docs/n384.md) | `N384` | 48 | 36 | 72 | −10<sup>36</sup> + 10<sup>−72</sup> | 10<sup>36</sup> − 10<sup>−72</sup> | 10<sup>−72</sup> |
| [`n512::Numeric`](docs/n512.md) | `N512` | 64 | 72 | 72 | −10<sup>72</sup> + 10<sup>−72</sup> | 10<sup>72</sup> − 10<sup>−72</sup> | 10<sup>−72</sup> |

- **N128** suits balances and invoices. It holds every cent amount from `-999999999999999999.99` to `999999999999999999.99`.
- **N192** keeps N128's whole-number range and doubles the fractional places for prices and rates.
- **N256** holds larger products and totals. [Any two exact N128 values multiply exactly in N256](#when-is-arithmetic-exact).
- **N384** keeps all the digits of an N192 product. It has the same whole range as N256 and twice the fractional precision.
- **N512** holds the full product of any two exact N256 inputs, with 72 digits on each side of the decimal point.

### Using a wider intermediate

Keep balances at the width you need for storage. Widen the inputs to the calculation that needs more digits, round once at the required scale and check the result after narrowing.

For example, the product below is 10<sup>40</sup>. It overflows N256 even though the final answer fits.

```rust
use numeric::{Error, N256, N512, RoundMode};

fn main() -> Result<(), Error> {
    let a: N256 = "1e25".parse()?;
    let b: N256 = "1e15".parse()?;
    let divisor: N256 = "1e30".parse()?;
    assert!((a * b).has_overflow());

    let product = N512::from(a) * N512::from(b);
    let quotient = (product / N512::from(divisor)).round(2, RoundMode::HalfEven);
    let result = N256::from(quotient);
    assert_eq!(result.to_string(), "10000000000");
    assert!(result.is_exact());
    Ok(())
}
```

For N192 inputs, use `N384::from` and narrow with `N192::from`. If you keep a million intermediate values in a vector, N384 saves 16 MB compared with N512. [The product guarantee](#when-is-arithmetic-exact) covers one multiplication of exact inputs. Sums of products, further multiplications and division still need range and precision checks.

### Integers

Use an integer for a count, identifier or balance in indivisible units. Both endpoints are included.

| Module and type | Top-level name | Bytes | Minimum | Maximum | Example |
|---|---|---:|---:|---:|---|
| [`i128::Int`](docs/i128.md) | `I128` | 16 | −2<sup>127</sup> | 2<sup>127</sup> − 1 | Signed ledger entries |
| [`u128::UInt`](docs/u128.md) | `U128` | 16 | 0 | 2<sup>128</sup> − 1 | Non-negative counters |
| [`i256::Int`](docs/i256.md) | `I256` | 32 | −2<sup>255</sup> | 2<sup>255</sup> − 1 | Products of two signed 128-bit integers |
| [`u256::UInt`](docs/u256.md) | `U256` | 32 | 0 | 2<sup>256</sup> − 1 | Raw `uint256` balances |

### Imports and names

With a module import, use the module's short names. Every decimal module calls its type `Numeric`, so code written for one width moves to another by changing the import.

```rust
use numeric::n128::Numeric;

fn subtotal(price: Numeric, qty: i64) -> Numeric {
    price * Numeric::from(qty)
}

assert_eq!(subtotal(Numeric::from(20), 3), Numeric::from(60));
```

With the top-level names, the type says which width it is. Either version of `subtotal` accepts the same arguments and returns the same type.

```rust
use numeric::N128;

fn subtotal(price: N128, qty: i64) -> N128 {
    price * N128::from(qty)
}

assert_eq!(subtotal(N128::from(20), 3), N128::from(60));
```

### Can fixed precision replace arbitrary precision?

Yes, when the inputs and intermediate results fit and the rounding rules match your application. Check the unit of account, the largest product or running total, and the number of fractional digits needed before rounding.

An arbitrary-precision decimal is a good fit when precision needs to grow with the calculation or the scale varies by value. We use the arbitrary-precision integers of [`num-bigint`](https://crates.io/crates/num-bigint) as an [independent reference](#how-it-is-tested) for testing Numeric. When the range and scale are known in advance, Numeric offers fixed-size storage and allocation-free arithmetic.

**Fiat amounts.** N128 stores amounts in [JPY (0 decimal places), USD (2) and KWD (3)](https://docs.adyen.com/development-resources/currency-codes) exactly when expressed in major units with magnitude below 10<sup>18</sup>. For example, calculate a fee in dollars with N128, round it to cents under your settlement policy and record the signed cent count with I128.

**Tokens and DeFi.** [ERC-20](https://eips.ethereum.org/EIPS/eip-20) uses `uint256` for balances. The token's `decimals()` metadata is optional. For a token with 18 decimal places, one token is 10<sup>18</sup> raw units.

The same transfer of **1.25 tokens** can appear as a token amount in a price calculation, a signed entry in a ledger and an unsigned count on the network.

| Type | Representation | Value for a credit of 1.25 tokens | Range in that unit |
|---|---|---:|---|
| N128 and N192 | Token balance | `1.25` | 0 to under 10<sup>18</sup> tokens |
| N256 and N384 | Token balance | `1.25` | 0 to under 10<sup>36</sup> tokens |
| N512 | Token balance | `1.25` | 0 to (2<sup>256</sup> − 1) / 10<sup>18</sup> tokens, the full ERC-20 range |
| I256 | Signed change in raw units | `1250000000000000000` | −2<sup>255</sup> to 2<sup>255</sup> − 1 raw units |
| U256 | Balance in raw units | `1250000000000000000` | 0 to 2<sup>256</sup> − 1 raw units |

**U256 and N512 both cover every balance at this scale.** U256 stores the raw count directly. Dividing that count by 10<sup>18</sup> gives an amount below 10<sup>60</sup> tokens with at most 18 fractional places. N512 represents every such amount exactly.

Apply the token's scale while parsing to convert even the largest raw balance in one step.

```rust
use numeric::{Error, N512, U256};

fn main() -> Result<(), Error> {
    let raw: U256 = "1250000000000000000".parse()?;
    let tokens = N512::from_str_exact(&format!("{raw}e-18"))?;
    assert_eq!(tokens.to_string(), "1.25");
    Ok(())
}
```

Choose the arithmetic that matches the calculation. N256 gives the exact product of an 18-place price and an 18-place quantity when the magnitude is below 10<sup>36</sup>. To reproduce a protocol calculation, follow its integer widths and rounding rules. For example, [Uniswap v3's `FullMath.mulDiv`](https://github.com/Uniswap/v3-core/blob/main/contracts/libraries/FullMath.sol) uses a 512-bit unsigned integer product before division.

## Performance

No operation below allocates. Times are median nanoseconds per operation across three 250 ms runs with Rust 1.100.1 on an Apple M4 Pro (`darwin/arm64`).

| Operation | N128 | N192 | N256 | I128 | U128 | I256 | U256 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Add | 1.99 | 1.81 | 2.05 | 0.60 | 0.65 | 1.27 | 1.27 |
| Subtract | 2.23 | 2.29 | 2.09 | 0.59 | 0.60 | 1.29 | 1.36 |
| Multiply | 3.46 | 4.66 | 5.08 | 0.65 | 0.61 | 3.46 | 2.35 |
| Divide | 14.73 | 18.74 | 22.07 | 4.95 | 4.03 | 8.81 | 7.03 |
| Compare | 0.72 | 0.85 | 0.93 | 0.53 | 0.54 | 1.23 | 1.24 |
| `str::parse` | 17.82 | 17.37 | 17.46 | 17.96 | 18.32 | 19.08 | 18.35 |
| `write!` into a reusable buffer | 27.27 | 25.94 | 26.90 | 13.94 | 13.81 | 16.33 | 16.24 |

The decimal inputs are `19456.123456` and `3.75`. The [integer benchmarks](benches/integers.rs) multiply two single-word operands, divide a 97-bit value by a single-word divisor and use 30 digits for text. They are the inputs of the Go module's benchmarks.

### Beside the Go module

The same operations on the same inputs, timed with Go 1.27.2 on the same machine in the same session.

| Operation | N128 | N192 | N256 | I128 | U128 | I256 | U256 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Add | 2.47 | 1.92 | 2.23 | 1.73 | 1.72 | 1.73 | 1.70 |
| Subtract | 2.90 | 2.34 | 2.84 | 1.71 | 1.69 | 1.73 | 1.70 |
| Multiply | 3.64 | 4.81 | 4.27 | 2.72 | 1.73 | 3.66 | 1.73 |
| Divide | 24.22 | 22.90 | 22.86 | 6.30 | 4.23 | 19.86 | 16.36 |
| Compare | 2.04 | 1.74 | 1.76 | 1.71 | 1.67 | 1.74 | 1.72 |
| `FromString` | 30.46 | 31.72 | 29.90 | 26.11 | 24.05 | 28.91 | 27.53 |
| `AppendText` with a reusable buffer | 18.13 | 18.06 | 18.03 | 32.74 | 31.77 | 37.12 | 35.81 |

The fastest rows are at the floor of each harness, which is about 1.7 ns for Go's and 0.5 ns for this crate's. Read those as a few machine instructions in both languages. The [full comparison](benches/RESULTS.md) covers every type and operation.

- **Rust is ahead by most where the work is longest.** Parsing takes about 40% less time. Dividing N256 by a divisor of many digits took **82.28 ns** against 168 ns, and the integers divide and format in under half the time.
- **N384 and N512 gain most.** Both languages hold the narrower decimals in 64-bit words. This crate holds the two widest the same way, where the Go module uses 32-bit limbs. Widening both inputs and multiplying took **7.17 ns** for N192 → N384 and **13.41 ns** for N256 → N512, against 65.89 ns and 79.65 ns.
- **Go is ahead at formatting decimals,** by a third to a half. `Display` goes through the standard formatter and Go appends bytes to a slice.
- **Go is ahead at multiplying N256,** by about a fifth, and at a running balance of mixed credits and debits, which took **10.10 ns per entry** against 8.09 ns.

Other N256 workloads illustrate how the cost changes.

- [Banding](#banding) 1,000 price levels into ticks of 0.25 took **7.7 µs sorted** and **59.7 µs shuffled** with a reusable output vector. The Go module took 11.2 µs and 76.5 µs.
- `to_string` took **39.40 ns** and allocated once. Use `write!` into a buffer you keep, or `to_be_bytes`, to reuse storage.

Run the benchmarks from the repository root. They use a [small harness](benches/harness/mod.rs) on the standard library, which times as Go's `testing.B` does.

```sh
cargo bench
```

### Benchmarks with other libraries

The [`checks` crate](checks/README.md) times the crate's 256-bit integers beside the `ruint` and `ethnum` crates, and its multiplication and division beside the other ways they could have been built. It is a crate of its own, so none of that reaches the crate's dependencies.

## Reading decimals

```rust
use numeric::{Error, Numeric};

fn main() -> Result<(), Error> {
    let amount = Numeric::from_str_exact("1234.50")?;
    assert_eq!(amount.to_string(), "1234.5");
    assert_eq!((amount.scale(), amount.precision()), (1, 5));

    // Text that is not an exact number in range is refused.
    assert_eq!(Numeric::from_str_exact("~1.5"), Err(Error::NotExact));
    assert_eq!(Numeric::from_str_exact("1e40"), Err(Error::NotExact));
    assert_eq!(Numeric::from_str_exact("12,50"), Err(Error::InvalidCharacter));
    Ok(())
}
```

| Function | Use it for | Behaviour |
|---|---|---|
| `from_str_exact`, `from_ascii_exact` | Request fields, imported amounts | Require an exact value in range. Malformed input is an error that names the fault. Empty text, NaN, marks, overflow and lost digits are `Error::NotExact`. |
| `str::parse`, `from_ascii` | Reading Numeric's own text | Accept special values and marks. Empty text gives NaN. Out-of-range or inexact numbers carry a mark. Malformed input is an error. |
| `From` | Any native integer, and `I128`, `U128`, `I256` and `U256` | Converts directly and marks overflow if necessary. |
| `from_f64` | Existing floating-point data | Starts from the shortest decimal that round-trips to the float. Earlier floating-point rounding cannot be undone. |

Both parsers accept a sign, surrounding ASCII whitespace and decimal exponents such as `1.5e3`. Trailing fractional zeros do not affect the value. `scale` counts the fractional places in use and `precision` counts digits from the first significant digit through the last place in use. The default value of every type is zero.

## Arithmetic

The operators `+`, `-`, `*`, `/` and `%` return new values and never panic. With exact decimal inputs, addition and subtraction give exact results whenever they fit. Multiplication and division truncate toward zero at the type's last decimal place and mark any loss.

```rust
use numeric::Numeric;

let (a, b) = (Numeric::from(17), Numeric::from(5));
let (q, r) = a.div_rem(b);
assert_eq!((q.to_string(), r.to_string()), ("3".into(), "2".into()));
assert_eq!((a / b).to_string(), "3.4");
assert_eq!(Numeric::from(2).pow(-2).to_string(), "0.25");
assert_eq!(Numeric::sum(&[a, b]).to_string(), "22");
assert_eq!(Numeric::avg(&[a, b]).to_string(), "11");
```

- `div_rem` gives the whole quotient and remainder. `%` returns just the remainder. For exact inputs and a nonzero divisor, the remainder stays exact even if the quotient overflows.
- `sum` and `avg` accumulate exact inputs in a wider accumulator. `avg` divides once, so the average can fit even if the total exceeds the type's range. An empty sum is zero and an empty average is NaN. `Iterator::sum` works too.
- `pow` takes an integer exponent. For exact inputs it uses wider internal bounds to determine the power truncated once. If it cannot resolve the last digit at its working precision limit, it returns NaN. See [the implementation](src/dec/pow.rs).

## Rounding

Use `round` for decimal places, `quantize` for a multiple of a step and `round_significant` for significant digits.

```rust
use numeric::{Error, Numeric, RoundMode};

fn main() -> Result<(), Error> {
    let x: Numeric = "2.345".parse()?;
    assert_eq!(x.round(2, RoundMode::HalfUp).to_string(), "2.35");
    assert_eq!(x.round(2, RoundMode::HalfEven).to_string(), "2.34");
    assert_eq!(Numeric::from(1250).round(-2, RoundMode::HalfEven).to_string(), "1200");

    let price: Numeric = "101.37".parse()?;
    let tick: Numeric = "0.25".parse()?;
    assert_eq!(price.quantize(tick, RoundMode::Floor).to_string(), "101.25");
    assert_eq!(price.round_significant(3, RoundMode::HalfEven).to_string(), "101");
    Ok(())
}
```

| Mode | Rule | 2.5 | −2.5 | 2.4 |
|---|---|---:|---:|---:|
| `RoundMode::Towards` | Toward zero | 2 | −2 | 2 |
| `RoundMode::Away` | Away from zero | 3 | −3 | 3 |
| `RoundMode::HalfDown` | Nearest, ties toward zero | 2 | −2 | 2 |
| `RoundMode::HalfUp` | Nearest, ties away from zero | 3 | −3 | 2 |
| `RoundMode::HalfEven` | Nearest, ties to even | 2 | −2 | 2 |
| `RoundMode::Ceiling` | Toward positive infinity | 3 | −2 | 3 |
| `RoundMode::Floor` | Toward negative infinity | 2 | −3 | 2 |

`trunc` rounds toward zero. `floor` and `ceil` round to integers. Round at the point your application requires. With half-up rounding, `1.249` rounds directly to `1.2` at one place. Rounding first to `1.25` and then to one place gives `1.3`.

## Inexact results, overflow and NaN

The text of a value includes a prefix when a calculation loses information. Check `is_exact()` before accepting a result that must be exact. For a rounded result, exactness refers to the **rounded amount**.

| Example text | Test | Meaning |
|---|---|---|
| `1.23` | `is_exact()` | The value has no marks. |
| `~1.23` | `is_truncated()` | Nonzero digits were discarded toward zero. The [error bound](#proof-and-limits) depends on the scale at which the loss occurred. |
| `~~1.23` | `is_approximate()` | The stored digits carry no guaranteed error bound or direction. |
| `<999…` or `-<999…` | `has_overflow()` | The magnitude reached the type's limit. The printed digits are a placeholder. A leading `~` means the overflow itself is uncertain. |
| `NaN` | `is_nan()` | The result is undefined or unknown, for example after division by zero. |

```rust
use numeric::{Numeric, RoundMode};

let (one, three) = (Numeric::ONE, Numeric::from(3));
let third = one / three;
assert!(third.is_truncated());
assert_eq!(third.round(4, RoundMode::HalfUp).to_string(), "0.3333");
assert_eq!((one - third).round(2, RoundMode::HalfUp).to_string(), "0.67");

let whole = third * three;
assert_eq!(whole.round(2, RoundMode::HalfUp).to_string(), "~~1");
```

A single truncation can leave enough information to round with certainty. Further arithmetic can lose that certainty. Rounding an approximate value keeps it approximate. `as_exact()` explicitly accepts the stored digits and clears a finite value's inexact mark. It cannot restore lost digits or repair an overflow or NaN.

`has_underflow()` reports either inexact mark, including an uncertain overflow. A positive overflow plus one is still an overflow. Subtracting one could bring it back into range, so the result is NaN.

### Comparison

`==`, `<` and the other comparison operators follow a total order of the stored values, with NaN first and signed overflows outside the finite range. They ignore inexact marks, so `1`, `~1` and `~~1` compare equal and hash alike. That lets a decimal be sorted and used as a key in a map.

`checked_cmp` returns `None` if either operand is NaN, for code that must not treat NaN as a number. To tell two values apart with their marks, compare their `to_be_bytes()`.

### Conversions

```rust
use numeric::{Error, N128, N192, N256, Numeric, U256};

fn main() -> Result<(), Error> {
    let price: N192 = "101.37".parse()?;
    let wide = N256::from(price);
    assert_eq!(N128::from(wide).to_string(), "101.37");

    let fine: Numeric = "0.1234567890123456789".parse()?;
    assert_eq!(N128::from(fine).to_string(), "~0.123456789012345678");

    let amount: Numeric = "1234.99".parse()?;
    assert_eq!(U256::try_from(amount)?.to_string(), "1234");
    Ok(())
}
```

- The decimal types convert to each other with `From`. Widening preserves exact inputs. Narrowing truncates excess fractional digits toward zero and marks any loss. An out-of-range result is an overflow.
- **Widen before losing digits.** If a conversion adds decimal places, a truncated value (`~`) becomes approximate (`~~`). For example, N128 stores one third as `~0.333333333333333333`. Converting it to N256 gives `~~0.333333333333333333`. Rounding that value cannot restore the missing digits. If the scale stays the same, as in N192 → N256, the truncation bound still applies.
- An overflow becomes NaN if the destination has more whole digits, because its actual magnitude is unknown. With the same or fewer whole digits it stays an overflow.
- Text and JSON carry the digits and marks without a source width. Read marked text at its original width, then use a typed conversion.
- `i64`, `i128`, `u128`, `I128`, `U128`, `I256` and `U256` take the whole part toward zero with `TryFrom`, which fails for NaN, an overflow and a whole part out of range. Check `is_exact()` and `is_integer()` first if you require a lossless conversion. In the other direction, `Numeric::from` takes any integer and can overflow the decimal type.

## Checked integers

```rust
use numeric::{Error, U256};

fn main() -> Result<(), Error> {
    let unit: U256 = "1000000000000000000".parse()?;
    let balance = unit.checked_mul(U256::from(250u32));
    assert_eq!(balance.map(|b| b.to_string()).as_deref(), Some("250000000000000000000"));

    assert_eq!(U256::MAX.checked_add(U256::ONE), None);
    assert_eq!(U256::MAX.overflowing_add(U256::ONE), (U256::ZERO, true));
    assert_eq!(U256::MAX.wrapping_add(U256::ONE), U256::ZERO);
    Ok(())
}
```

The integers have the methods of Rust's native ones.

- The `checked_` methods return `None` for a result that does not fit, and for division by zero.
- The `overflowing_` methods return the low bits and `true` if the result did not fit.
- The `wrapping_` methods return the low bits alone, for deliberate modular arithmetic.
- The operators `+`, `-`, `*`, `/` and `%` panic where the `checked_` methods return `None`, in every build profile. The shifts `<<` and `>>` never panic.

Division truncates toward zero and a remainder has the sign of the dividend. For signed integers, dividing the minimum value by −1 also overflows the quotient.

## Banding

`band` groups records by price and calls your merge function for each additional record in a group. For an order book, round asks up and bids down to avoid narrowing the displayed spread.

```rust
use numeric::{Error, Numeric, RoundMode};

struct Level {
    price: Numeric,
    qty: Numeric,
}

fn main() -> Result<(), Error> {
    let mut levels = vec![
        Level { price: "100.01".parse()?, qty: Numeric::from(5) },
        Level { price: "100.04".parse()?, qty: Numeric::from(7) },
        Level { price: "100.10".parse()?, qty: Numeric::from(2) },
    ];
    let tick: Numeric = "0.10".parse()?;
    Numeric::band_in_place(
        &mut levels,
        tick,
        RoundMode::Ceiling,
        |l| &mut l.price,
        |band, l| band.qty += l.qty,
    );
    assert_eq!(levels.len(), 1);
    assert_eq!(format!("{:.2}", levels[0].price), "100.10");
    assert_eq!(levels[0].qty.to_string(), "14");
    Ok(())
}
```

`band_in_place` reuses and overwrites the input and allocates nothing. Use `band` with a separate destination to keep the input. Sorted input takes one pass. Unsorted input requires searches and may move records. NaN prices share a NaN band, as do all prices for a zero step. Use `band_by` and `band_in_place_by` for custom thresholds.

## Formatting and storage

| Need | API and behaviour |
|---|---|
| Round-trip text | `Display`, through `to_string`, `write!` and `{}`, preserves decimal marks. `str::parse` reads it back. |
| Decimal display | A precision such as `format!("{x:.2}")` rounds ties away from zero and omits inexact marks. Widths, fill and `+` work as for a native number. `{:e}` writes an exponent. |
| JSON | With the `serde` feature, all nine types write strings such as `{"price":"42.42","qty":"3"}` and accept bare numbers. Decimal decoding accepts marks. |
| Binary storage | `to_be_bytes` writes a portable, fixed-size encoding. `from_be_bytes` and `TryFrom<&[u8]>` validate the input. The [type guides](#decimals) describe each layout. |
| Protocol buffers | With the `proto` feature, the [`proto` module](docs/proto.md) has a message for every type. The binary messages preserve marks at the same width. The `google.type.Decimal` conversions require exact values. |

Neither feature is on by default.

| Feature | Brings | Adds |
|---|---|---|
| `serde` | `serde` | `Serialize` and `Deserialize` for every type. Readable formats such as JSON carry a decimal string. Other formats carry the fixed-size bytes. |
| `proto` | `prost` and the `bytes` crate it is built on | The messages of [`numeric.proto`](proto/numeric/v1/numeric.proto), which the Go module shares, and `google.type.Decimal`. The messages are written out by hand, so no code generator and no `protoc` is needed. |

`serde_json` reads a bare number through a 64-bit integer or a float. An integer type refuses what does not fit the 64 bits. A decimal reads a float only if its shortest decimal has at most 15 significant digits, which is what a float carries exactly, and refuses any other. Nothing is rounded. Write longer numbers as strings, or turn on `serde_json`'s `arbitrary_precision` feature to read bare numbers of any length exactly.

## Proof and limits

### Which values fit?

Let `w` be the number of whole digits and `p` the number of fractional places. Set `S = 10^p` and `h = 1/S`. The `w + p` digits form an integer coefficient. With the sign included, call it `k`. The representable values are precisely

```text
x = k / S,    k an integer,    |k| ≤ 10^(w+p) − 1.
```

Dividing the largest coefficient by `S` gives `10^w − h`. The sign is stored separately, so the negative endpoint is its opposite. One step beyond either endpoint has magnitude `10^w` and overflows.

Suppose a currency or token has `d` decimal places, with `0 ≤ d ≤ p`. A count of `m` minor units represents `m / 10^d` major units. Its coefficient `m × 10^(p−d)` is an integer. Applying the coefficient limit above gives `|m| × 10^(p−d) < 10^(w+p)`. Dividing both sides by `10^(p−d)` proves the amount fits exactly **if and only if** `|m| < 10^(w+d)`.

### When is arithmetic exact?

For exact inputs `a/S` and `b/S` of the same type, multiply the mathematical result by `S` to obtain its coefficient. An in-range result is exact if and only if the coefficient is an integer.

| Operation | Coefficient before truncation | When the coefficient is integral |
|---|---|---|
| Addition or subtraction | `a + b` or `a − b` | Always |
| Multiplication | `ab / S` | `S` divides `ab` |
| Division, `b ≠ 0` | `aS / b` | `b` divides `aS` |

**Exact products in a wider type.** If the input coefficients are `a` and `b`, the product is `ab / 10^(2p)`. Since both magnitudes are below `10^w`, their product has magnitude below `10^(2w)`. A type with at least `2w` whole digits and `2p` fractional places therefore represents every such product exactly.

| Two exact inputs | Whole digits sufficient | Fractional places sufficient | Smallest guaranteed product type |
|---|---:|---:|---|
| N128 | 36 | 36 | N256 |
| N192 | 36 | 72 | N384 |
| N256 | 72 | 72 | N512 |

Widen both inputs before multiplying. The same argument works for negative values and zero.

```rust
use numeric::{Error, N128, N256};

fn main() -> Result<(), Error> {
    let x: N128 = "1e-18".parse()?;
    let y = N256::from(x);
    assert_eq!((x * x).to_string(), "~0");
    assert_eq!((y * y).to_string(), "0.000000000000000000000000000000000001");
    Ok(())
}
```

Division has a different constraint. No power of ten is divisible by three, so every decimal type here must truncate `1/3`.

### How much can truncation lose?

Let `z` be the product or quotient of two exact operands, with a nonzero divisor for division. Assume `|z| < 10^w`. Truncation toward zero stores `t = sign(z) × floor(|z|S) / S`. The first line follows from the definition of the floor function. Dividing by `S` gives the second because truncation preserves the sign or gives zero.

```text
0 ≤ |z|S − floor(|z|S) < 1
0 ≤ |z − t| < h.
```

The lower bound is strict when digits were lost. Then `z` lies strictly between `t` and the next step away from zero. The sign survives even for `~0` and `~-0`.

Rounding to `r < p` decimal places uses a step of `10^(p−r) × h`, an even multiple of `h`. Both the step boundaries and their midpoints are multiples of `h`, so no rounding boundary falls inside that open interval. All possible values round the same way. The rounded result can still overflow.

At the last place, the midpoint can lie inside the interval. A nearest rounding mode then returns an approximate result. The same ambiguity can arise with `quantize` when the step is an odd multiple of `h`. The bound applies to the step at which the loss occurred. A missing tail smaller than 10<sup>−18</sup> can span nearly 10<sup>18</sup> steps of size 10<sup>−36</sup>. This is why [widening a truncated value to more decimal places](#conversions) gives `~~`, which carries no one-step guarantee.

## How it is tested

The argument above establishes properties of the fixed-point model. The tests check the Rust implementation on generated inputs, on specific boundary cases and against the Go module.

- [Decimal arithmetic](tests/decimals.rs) for all five decimals and [integer arithmetic](tests/integers.rs) for all four integers are checked against the arbitrary-precision integers of `num-bigint`. Each test draws 500 inputs from a seeded generator, so a failure can be run again.
- The same files check the laws the arithmetic must keep, such as a total order, sums that commute and text that reads back to the same value, and that no input makes a reader panic.
- [44,849 records written by the Go module](tests/golden/README.md) pin the two languages together. They hold each value's text, bytes, JSON and protocol buffer message, and the result of every operation down to its marks. The tests check them in both directions.
- The [allocation tests](tests/alloc.rs) count allocations across the public API. The [layout tests](tests/layout.rs) check the binary form byte by byte.
- Every example in this README and in the type guides is compiled and run as a test.
- The [`checks` crate](checks/README.md) tests the hand-written protocol buffer messages against ones generated from the schemas.
- CI runs the tests on Linux, on amd64 and arm64, and on Windows, on a 32-bit and a big-endian processor, and on the oldest Rust the crate supports.

```sh
cargo test
cargo test --all-features
(cd checks && cargo test)
```

For longer runs, use `NUMERIC_SOAK=25 NUMERIC_SEED=7 cargo test --release`.

## Coming from the Go module

The types, their ranges, their text and their bytes are the same. The names follow Rust's conventions and the standard library's traits, so that the types work wherever a native number would. The crate documentation has a table from every Go name to its Rust form.

| Go | Rust |
|---|---|
| `x.Add(y)`, `x.Mul(y)` on a decimal | `x + y`, `x * y` |
| `x.Add(y)` returning `(sum, ok)` on an integer | `x.checked_add(y)` returning `Option` |
| `FromString`, `MustFromString` | `str::parse`, `s.parse().unwrap()` |
| `Parse` | `from_str_exact` |
| `FromInt`, `FromN128`, `x.N128()`, `FromU256` | `From` and `TryFrom` |
| `Cmp`, `IsLessThan` | `Ord` and the comparison operators, `checked_cmp` |
| `String`, `StringFixed(2)` | `to_string`, `format!("{x:.2}")` |
| `AppendBinary`, `UnmarshalBinary` | `to_be_bytes`, `from_be_bytes` |
| `Round(2, numeric.RoundHalfEven)` | `round(2, RoundMode::HalfEven)` |

Some points differ in more than name.

- **The overflow flag is the other way up.** Go returns `ok`, true when an integer result fits. The `overflowing_` methods follow the Rust standard library and return true when it does not.
- **Integer operators panic and decimal operators never do.** `x + y` on an integer panics when the result is out of range, as a native integer does in a debug build. On a decimal it gives an overflow, as in Go.
- **A decimal's `==` is Go's `Cmp`, not its `IsEqual`.** NaN equals itself, which is what lets a decimal be a key. `checked_cmp` gives Go's `IsEqual` and `IsLessThan`.
- **Readers return `Result`.** Go returns NaN together with an error. Here malformed text is an `Err`.
- **A precision pads with zeros.** `format!("{x:.20}")` writes twenty decimal places for an N128, where Go's `StringFixed` stops at the eighteen the type holds.
- **JSON `null`** is an error for a plain value and `None` for an `Option`. Go leaves the value unchanged.
- **Not ported:** the `database/sql` adapters of `encoding/nsql`, and `FromBig` and `Big`. The 128-bit types take a native `i128` or `u128` in their place.

## Contributing

Keep arithmetic allocation-free, preserve decimal marks and integer range checks, and include tests for new behaviour. Add no dependency to the crate itself. Run the checks before sending a change.

```sh
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

When the Go module's schema or behaviour changes, copy [`numeric.proto`](proto/numeric/v1/numeric.proto) across and [regenerate the test records](tests/golden/README.md#regenerating) in the same change.

## License

[MIT](LICENSE), as the Go module.

## Third-party material

Everything in the package published on crates.io is the project's own work under the MIT licence. The project also draws on the following, each credited here.

### A file from Google

[`proto/google/type/decimal.proto`](proto/google/type/decimal.proto) is Copyright Google LLC. It is copied unchanged from [googleapis](https://github.com/googleapis/googleapis/blob/master/google/type/decimal.proto) under the Apache License, Version 2.0, and its licence is beside it in [`proto/google/LICENSE`](proto/google/LICENSE). The file is in the repository so that the [`checks` crate](checks/README.md) can test the crate's own `Decimal` message against it. It is not part of the package on crates.io.

### Dependencies

No dependency's code is copied into this repository. Cargo fetches each one under the licence its authors chose, shown here as each crate declares it at the version in the lock files.

| Needed for | Crate | Licence |
|---|---|---|
| The default build | none | |
| The `serde` feature | `serde`, `serde_core` | MIT OR Apache-2.0 |
| The `proto` feature | `prost` | Apache-2.0 |
| The `proto` feature | `bytes` | MIT |
| Running the tests | `num-bigint`, `num-traits`, `serde_json`, `serde_test` | MIT OR Apache-2.0 |
| The `checks` crate | `ruint` | MIT |
| The `checks` crate | `ethnum` | MIT OR Apache-2.0 |
| The `checks` crate | `prost-build` | Apache-2.0 |

The crates used for tests and by the `checks` crate bring further crates of their own. [`Cargo.lock`](Cargo.lock) and [`checks/Cargo.lock`](checks/Cargo.lock) name every one, and `cargo metadata` shows the licence of each.

A program built with the `serde` or `proto` feature includes those crates, and their licences then apply to that program alongside this one.

### Published algorithms

The division code is written from three published descriptions.

- D. E. Knuth, *The Art of Computer Programming, Volume 2: Seminumerical Algorithms*, 3rd edition, Addison-Wesley, section 4.3.1, Algorithm D.
- N. Möller and T. Granlund, "Improved Division by Invariant Integers", *IEEE Transactions on Computers*, vol. 60, no. 2, pp. 165-175, 2011, [doi:10.1109/TC.2010.143](https://doi.org/10.1109/TC.2010.143).
- P. Barrett, "Implementing the Rivest Shamir and Adleman Public Key Encryption Algorithm on a Standard Digital Signal Processor", *Advances in Cryptology: CRYPTO '86*, Lecture Notes in Computer Science, Springer, pp. 311-323, [doi:10.1007/3-540-47721-7_24](https://doi.org/10.1007/3-540-47721-7_24). Division by 10<sup>18</sup> uses its reduction.

### Names

Google, Apple, Go, Rust and the other product and company names in this documentation belong to their owners and are used only to identify them. This project is independent and is not endorsed by any of them.
