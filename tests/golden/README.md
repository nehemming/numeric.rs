# Golden vectors

The files here are written by the Go module `github.com/nehemming/numeric` and read by the Rust tests. They pin the two implementations together: every value must print, encode and decode to the same text and bytes in both languages, and every operation must give the same result and the same range flag.

| File | Type | Written from | Read by |
|---|---|---|---|
| `i128.tsv` | `i128::Int` | `i128.Int` and `nproto.I128` | `tests/golden_integers.rs` |
| `u128.tsv` | `u128::UInt` | `u128.UInt` and `nproto.U128` | `tests/golden_integers.rs` |
| `i256.tsv` | `i256::Int` | `i256.Int` and `nproto.I256` | `tests/golden_integers.rs` |
| `u256.tsv` | `u256::UInt` | `u256.UInt` and `nproto.U256` | `tests/golden_integers.rs` |
| `n128.tsv` | `n128::Numeric` | `n128.Numeric` and `nproto.N128` | `tests/golden_decimals.rs` |
| `n192.tsv` | `n192::Numeric` | `n192.Numeric` and `nproto.N192` | `tests/golden_decimals.rs` |
| `n256.tsv` | `n256::Numeric` | `n256.Numeric` and `nproto.N256` | `tests/golden_decimals.rs` |
| `n384.tsv` | `n384::Numeric` | `n384.Numeric` and `nproto.N384` | `tests/golden_decimals.rs` |
| `n512.tsv` | `n512::Numeric` | `n512.Numeric` and `nproto.N512` | `tests/golden_decimals.rs` |
| `google_decimal.tsv` | every type | the `NewDecimal` and `FromDecimal` functions of `nproto` | `tests/golden_google.rs` |

The second line of each file names the commit of the Go module it came from. The current files are from `da46e9e`.

## Format

Each line is tab-separated. The first field is the kind of record and the rest are `name=value` pairs. Lines starting with `#` are comments.

| Record | What it holds |
|---|---|
| `value` | One value in every form: decimal text, the binary form, JSON, the protocol buffer message as it goes on the wire, hexadecimal, and its conversions to `int64`, `uint64` and `float64`. |
| `op` | Two operands and the result of each operation on them. |
| `parse` | Text, as hexadecimal bytes, and either the value read from it or the kind of error. |
| `float` | The bits of a `float64` and the whole number it gives, or `none` if it is out of range. |
| `json` | A JSON document, as hexadecimal bytes, and what `UnmarshalJSON` made of it. `unchanged` marks `null`, which leaves a Go value as it was. |
| `message` | The bytes of a protocol buffer message's `value` field, at the type's own length, at the length of the other size of the same kind and at lengths that are wrong, and what the Go reader returned. A 128-bit reader narrows 32 bytes that fit it, and a 256-bit reader widens 16. |

A result with a range flag is written `value,true` or `value,false`. The flag is Go's `ok`, true where the result fits. The Rust `overflowing_` methods return the opposite flag, and the tests allow for that.

### Decimal files

In a decimal file the operands are text and every result is the binary form in hexadecimal, so that a result is compared down to its marks. The records are these.

| Record | What it holds |
|---|---|
| `value` | One value in every form: text, the binary form, JSON as `MarshalJSON` writes it and as `encoding/json` escapes it, the protocol buffer message, its predicates, sign, precision and scale, its conversions to integers and `float64`, `StringFixed` at three precisions, its negation, magnitude, floor and ceiling, and the value as each other decimal type. |
| `op` | Two operands and their sum, difference, product, quotient, whole quotient and remainder, comparison, and minimum and maximum. About one operand in five is marked, out of range or NaN. |
| `round` | A value, a mode, and the results of `Round`, `Truncate`, `RoundSignificant` and `Quantize`. |
| `pow` | A value, an exponent and the power. |
| `parse` | Text, as hexadecimal bytes, and what `FromString` and `Parse` each made of it. |
| `float` | The bits of a `float64` and the value `FromFloat64` gives. |
| `int`, `from_i128`, `from_u128`, `from_i256`, `from_u256` | An integer and the decimal it gives. |
| `json_in` | A JSON document, as hexadecimal bytes, and what `UnmarshalJSON` made of it. |
| `bin_in` | Bytes, valid and not, and what `UnmarshalBinary` made of them. |
| `message` | The bytes of a protocol buffer message's `value` field, including the binary forms of the other decimal types, and what the Go reader returned. The three narrower decimals read each other's bytes. N384 and N512 read their own and refuse every other length. |
| `sum` | A list of values, their sum and their mean. |
| `band` | Items as `price:quantity`, a step and a mode, and the bands `Band` gives. |

### google.type.Decimal

`google_decimal.tsv` holds every type in one file. Each record names its type in a `type` field.

| Record | What it holds |
|---|---|
| `write` | A value as text, and the message Go made for it as it goes on the wire, with what Go read back from that message. A decimal that is marked, out of range or NaN has no message, and the record holds the kind of error. |
| `read` | The text of a message's `value` field, as hexadecimal bytes, and the value Go read from it or the kind of error. The text is of every sort a `Decimal` allows, with exponents and signs, and of many it does not. |
| `absent` | What Go reads from a message that is not there: zero. |

## Both directions

The tests check each encoding both ways. Rust must read the bytes Go wrote and get the same value. Rust must also write that value back as exactly the bytes Go wrote, which Go is known to read.

## Regenerating

The generator is the Go program in `gen`. It needs Go 1.27 or later and a checkout of the Go module.

```bash
tests/golden/gen/run.sh
```

By default it reads the Go module from a checkout beside this repository, at `../numeric`. Set `NUMERIC_GO` to use one elsewhere.

```bash
NUMERIC_GO=/path/to/numeric tests/golden/gen/run.sh
```

The inputs come from a seeded generator, so running it again at the same commit writes the same files. A difference after regenerating means the Go module changed its behaviour.

## Where the two languages differ

The JSON tests of the integers allow for three differences, all in what is accepted when reading. Neither side writes any of these forms.

- **`null`.** Go leaves the value as it was. In Rust, `null` is an error for the plain type and `None` for an `Option`.
- **Bare numbers beyond 64 bits.** Go reads a bare JSON number of any length. `serde_json` reads a bare number through a 64-bit integer and anything larger as a float, which this crate refuses and does not round. It also reads `-0` as a float. With `serde_json`'s `arbitrary_precision` feature, bare numbers of any length are read exactly.
- **Escapes.** Go refuses a JSON string that holds an escape such as `"1\u0030"`. A JSON decoder resolves the escape first, so Rust reads it as `10`.

For the decimals the differences are these.

- **`null`.** As for the integers.
- **Bare numbers.** Go reads the text of a bare number, of any length, and also accepts forms that are not JSON, such as `+7`, `.5` and `NaN`. `serde_json` refuses what is not JSON and hands over the rest as a 64-bit integer or a float. A decimal reads a float only if its shortest decimal has at most 15 significant digits, and refuses any other. The tests require every bare number of at most 15 digits to read as Go reads it, with one allowance: without its `float_roundtrip` feature `serde_json` can give a float one step away from the nearest for a number with a long exponent, such as `9.1e-35`, and that float is then refused. The tests find those by reading the number with the standard library as well.
- **`StringFixed` on an overflow of the 16-byte type.** Go writes it with the 36 decimal places of the wider type it formats through. Rust writes the canonical text, with the type's own 18, as Go's documentation describes.
- **Places beyond those the type holds.** `StringFixed` holds its argument to the places of the type. A precision in a Rust format string is honoured in full, the extra places being zeros.
- **A float half way between two decimals.** `FromFloat64` takes the shortest decimal that reads back as the float. Where two of that length are equally near, Go takes the one whose last digit is even and Rust's formatter the upper. The crate follows Go: 1125899906842624.25 reads as 1125899906842624.2. The vectors hold such floats.
