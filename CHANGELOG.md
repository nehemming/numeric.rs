# Changelog

## v0.1.0

The first version of the crate: the Go module [`github.com/nehemming/numeric`](https://github.com/nehemming/numeric) in Rust, with the same types, text and bytes.

The package is `numeric-rs`. The library it provides is `numeric`, so code writes `use numeric::...`.

### Types

| Module | Type | Top-level name | What it is |
|---|---|---|---|
| `n128` | `n128::Numeric` | `N128` | 16 bytes, 18 digits either side of the point |
| `n192` | `n192::Numeric` | `N192` | 24 bytes, 18 digits before the point and 36 after |
| `n256` | `n256::Numeric` | `Numeric`, `N256` | 32 bytes, 36 digits either side of the point |
| `n384` | `n384::Numeric` | `N384` | 48 bytes, 36 whole digits and 72 fractional places |
| `n512` | `n512::Numeric` | `N512` | 64 bytes, 72 whole digits and 72 fractional places |
| `i128`, `u128` | `Int`, `UInt` | `I128`, `U128` | Signed and unsigned integers of 128 bits |
| `i256`, `u256` | `Int`, `UInt` | `I256`, `U256` | Signed and unsigned integers of 256 bits |

### Decimals

- Arithmetic through the operators, which never panic. A result that does not fit is kept with a mark: truncated `~`, approximate `~~`, overflow `<` or NaN.
- `round`, `trunc`, `floor`, `ceil`, `round_significant` and `quantize`, with seven rounding modes.
- `div_rem`, `pow`, `abs`, `min`, `max`, `sum` and `avg`.
- `band`, `band_by`, `band_in_place` and `band_in_place_by` for grouping price levels.
- `str::parse` and `from_ascii` for Numeric's own text. `from_str_exact` and `from_ascii_exact` for input that must be an exact number in range.
- `Display` with the usual format flags, where a precision writes that many decimal places. `LowerExp` and `UpperExp`.
- `From` between any two decimal types, from every integer, and `TryFrom` to the integers.
- A total order for `Eq`, `Ord` and `Hash`, and `checked_cmp` for a comparison that NaN takes no part in.

### Integers

- `checked_`, `overflowing_` and `wrapping_` arithmetic, as the native integers have. The operators panic on a result out of range.
- Bitwise operators and shifts, `bit`, `bit_len` and `trailing_zeros`.
- `Display`, `LowerHex`, `UpperHex`, `str::parse` and `from_ascii`.
- `From` and `TryFrom` between the four types and the native integers.

### Storage and exchange

- `to_be_bytes` and `from_be_bytes` on every type: the bytes the Go module writes.
- `serde` feature: `Serialize` and `Deserialize`. Readable formats carry a decimal string and other formats the fixed-size bytes.
- `proto` feature: the messages of `numeric.v1`, shared with the Go module's `encoding/nproto`, and `google.type.Decimal`.

### Dependencies

- None by default. `serde` brings `serde`. `proto` brings `prost` and `bytes`.
- The protocol buffer messages are written out by hand, so the `proto` feature needs no `protoc`, no code generator and no derive macros.
- No unsafe code.

### Testing

- CI runs the tests on Linux, on amd64 and arm64, and on Windows, on a 32-bit and a big-endian processor, and on the oldest Rust the crate supports.
- CI does not run on macOS. GitHub's hosted macOS machines were too often unavailable, which failed runs whose tests had not run. The Linux arm64 runner covers that processor.

### Differences from the Go module

- The integer `overflowing_` methods return true when a result does not fit. Go's `ok` is true when it fits.
- Integer operators panic on overflow. Decimal operators never panic.
- A decimal's `==` is Go's `Cmp`: NaN equals itself and marks are ignored.
- Readers return `Result`. Malformed text is an error and never NaN.
- A precision in a format string pads with zeros past the places the type holds. Go's `StringFixed` stops there.
- JSON `null` is an error for a plain value and `None` for an `Option`.
- `serde_json` reads a bare number beyond 64 bits, or a bare decimal of more than 15 significant digits, only with its `arbitrary_precision` feature. Otherwise it is refused, never rounded.
- The `database/sql` adapters of `encoding/nsql` are not ported, and nor are `FromBig` and `Big`.
