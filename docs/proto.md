# Numeric for Protocol Buffers

Use the `proto` module to send [N128, N192, N256, N384, N512 and the four integer types](https://github.com/nehemming/numeric.rs/blob/main/README.md#choosing-a-type) in a protobuf message. It is behind the `proto` feature, so applications using only Numeric's core types need no protobuf dependency.

```toml
[dependencies]
numeric-rs = { git = "https://github.com/nehemming/numeric.rs", features = ["proto"] }
prost = "0.14"
```

The messages implement `prost::Message` and are written out by hand. The feature brings `prost` and the `bytes` crate it is built on, and needs no code generator, no `protoc` and no derive macros.

Choose the representation that matches your readers.

| Format | Use it when | Decimal status |
|---|---|---|
| [`numeric.v1` binary messages](https://github.com/nehemming/numeric.rs/blob/main/proto/numeric/v1/numeric.proto) | Both sides understand Numeric's fixed-width encoding | Preserves truncation, approximation, overflow and NaN at the same width |
| `google.type.Decimal` | Clients need standard decimal text | Requires an exact, finite value |

The schema is the one the Go module's `encoding/nproto` package uses, so a message written by either language reads back in the other.

## Binary messages

Convert a value to its message with `From` and back with `TryFrom`.

```rust
use numeric::{Error, N128, proto};
use prost::Message;

fn main() -> Result<(), Error> {
    let price: N128 = "101.25".parse()?;
    let msg = proto::N128::from(price);
    let wire = msg.encode_to_vec();

    let back = proto::N128::decode(wire.as_slice()).expect("a valid message");
    let read = N128::try_from(&back)?;
    assert_eq!(read.to_string(), "101.25");
    assert!(read.is_exact());
    Ok(())
}
```

Each message stores the output of `to_be_bytes` in a `bytes` field. The sizes below exclude protobuf field tags and length prefixes.

| Message | Rust type | Payload | Write | Read |
|---|---|---:|---|---|
| `proto::N128` | `n128::Numeric` | 16 bytes | `proto::N128::from` | `N128::try_from` |
| `proto::N192` | `n192::Numeric` | 24 bytes | `proto::N192::from` | `N192::try_from` |
| `proto::N256` | `n256::Numeric` | 32 bytes | `proto::N256::from` | `N256::try_from` |
| `proto::N384` | `n384::Numeric` | 48 bytes | `proto::N384::from` | `N384::try_from` |
| `proto::N512` | `n512::Numeric` | 64 bytes | `proto::N512::from` | `N512::try_from` |
| `proto::I128` | `i128::Int` | 16 bytes | `proto::I128::from` | `I128::try_from` |
| `proto::U128` | `u128::UInt` | 16 bytes | `proto::U128::from` | `U128::try_from` |
| `proto::I256` | `i256::Int` | 32 bytes | `proto::I256::from` | `I256::try_from` |
| `proto::U256` | `u256::UInt` | 32 bytes | `proto::U256::from` | `U256::try_from` |

- An empty payload reads as zero. A field that was never set is `None` in the message that holds it, so check for that first if the field's presence matters.
- A successful read can return a marked decimal. Check `is_exact()` if the application requires an ordinary number.
- A payload of the wrong length, or with a digit or flag out of range, is `Error::InvalidBinary`.
- `set` reuses the message's bytes. Once a message has held a value, setting it again does not allocate.

### In your own messages

Import the [schema](https://github.com/nehemming/numeric.rs/blob/main/proto/numeric/v1/numeric.proto) in your `.proto` file.

```proto
syntax = "proto3";

import "numeric/v1/numeric.proto";

message Level {
  numeric.v1.N128 price = 1;
  numeric.v1.U256 quantity = 2;
}
```

Tell `prost-build` that the package is already written, and the code it generates for `Level` uses the types of this module. Set the generated `price` field with `Some(price.into())` and read it with `N128::try_from`.

```rust,ignore
prost_build::Config::new()
    .extern_path(".numeric.v1", "::numeric::proto")
    .compile_protos(&["proto/level.proto"], &["proto"])?;
```

### Changing widths

The readers of N128, N192 and N256 accept payloads of all three widths. Narrowing can mark truncation or overflow without returning an error. An overflow from N128 or N192 becomes NaN when widened to N256. [Widening a truncated N128](https://github.com/nehemming/numeric.rs/blob/main/README.md#conversions) keeps the digits and changes the mark from `~` to `~~`.

N384 and N512 are not widenings of N256. Each reads its own length and rejects any other.

Integer readers accept either integer width with the same signedness. Narrowing a value that does not fit is `Error::IntegerOutOfRange`. The payload does not identify signedness, so both sides must agree on it.

## google.type.Decimal

`proto::Decimal` is Google's message for a decimal number: the number as text in one string field. Every type converts to and from it.

```rust
use numeric::{Error, N128, Numeric, U256, proto};

fn main() -> Result<(), Error> {
    let price: N128 = "101.25".parse()?;
    let msg = proto::Decimal::try_from(price)?;
    assert_eq!(msg.value, "101.25");
    assert_eq!(N128::try_from(&msg)?, price);

    // A Decimal holds ordinary numbers only.
    let third = Numeric::ONE / Numeric::from(3);
    assert_eq!(proto::Decimal::try_from(third), Err(Error::NotExact));

    // An integer always has one.
    let units = proto::Decimal::from(U256::from(250u32));
    assert_eq!(units.value, "250");
    Ok(())
}
```

- Writing a marked decimal, overflow or NaN is `Error::NotExact`. Reading a nonempty decimal uses the target type's strict `from_str_exact`, including support for exponents.
- Writing an integer returns a message directly. Integer readers require base-10 integer text in range. They reject a decimal point or exponent even if the mathematical value is integral.
- An empty `value` string reads as zero for every type.

The schema is [`proto/google/type/decimal.proto`](https://github.com/nehemming/numeric.rs/blob/main/proto/google/type/decimal.proto), copied unchanged from Google's `googleapis` repository under the Apache License 2.0, which is in [`proto/google/LICENSE`](https://github.com/nehemming/numeric.rs/blob/main/proto/google/LICENSE).

## Development

Run `cargo test --features proto`. The [test records](https://github.com/nehemming/numeric.rs/blob/main/tests/golden/README.md) written by the Go module check every message in both directions.

The messages are written by hand in [`src/proto/messages.rs`](https://github.com/nehemming/numeric.rs/blob/main/src/proto/messages.rs). After editing a schema, change them to match. The [`checks` crate](https://github.com/nehemming/numeric.rs/blob/main/checks/README.md) generates the same messages from the schemas with `prost-build` and tests that the two read and write the same bytes. It needs `protoc`.

```sh
(cd checks && cargo test)
```
