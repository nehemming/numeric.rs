//! The crate writes its protocol buffer messages out by hand. These tests
//! generate the same messages from the schemas with `prost-build`, and
//! check that the two read and write the same bytes.

use prost::{Message, Name};

/// What `prost-build` makes of `proto/numeric/v1/numeric.proto`.
#[allow(clippy::tabs_in_doc_comments)] // the schema's layout diagrams
mod generated {
    include!(concat!(env!("OUT_DIR"), "/numeric.v1.rs"));
}

/// What it makes of `proto/google/type/decimal.proto`.
#[allow(rustdoc::invalid_rust_codeblocks)] // the schema's grammar
mod google {
    include!(concat!(env!("OUT_DIR"), "/google.r#type.rs"));
}

/// A field the schema does not have: number 7, a varint of 300. A reader
/// passes over it.
const UNKNOWN: [u8; 3] = [0x38, 0xac, 0x02];

/// Checks one message type against its generated twin for `value`.
macro_rules! same_wire {
    ($written:ty, $generated:ty, $value:expr) => {{
        let value = $value;
        let ours = <$written>::default();
        assert_eq!(
            ours.encode_to_vec(),
            <$generated>::default().encode_to_vec()
        );

        let ours = {
            let mut m = ours;
            m.value = value.clone();
            m
        };
        let theirs = {
            let mut m = <$generated>::default();
            m.value = value.clone();
            m
        };
        let wire = ours.encode_to_vec();
        assert_eq!(wire, theirs.encode_to_vec(), "{:?}", value);
        assert_eq!(ours.encoded_len(), wire.len());
        assert_eq!(ours.encoded_len(), theirs.encoded_len());

        // Each reads what the other wrote.
        assert_eq!(<$written>::decode(wire.as_slice()).unwrap().value, value);
        assert_eq!(<$generated>::decode(wire.as_slice()).unwrap().value, value);

        // A field from a later version of the schema is passed over, before
        // the value or after it.
        for extended in [
            [&UNKNOWN[..], wire.as_slice()].concat(),
            [wire.as_slice(), &UNKNOWN[..]].concat(),
        ] {
            assert_eq!(
                <$written>::decode(extended.as_slice()).unwrap().value,
                value
            );
        }

        // A field written twice keeps the later value, as the generated
        // code does.
        let twice = [theirs.encode_to_vec(), wire.clone()].concat();
        assert_eq!(
            <$written>::decode(twice.as_slice()).unwrap().value,
            <$generated>::decode(twice.as_slice()).unwrap().value
        );

        // The wrong kind of field is refused by both.
        let wrong = [0x08, 0x01];
        assert!(<$written>::decode(&wrong[..]).is_err());
        assert!(<$generated>::decode(&wrong[..]).is_err());
        // So is a value cut short.
        if wire.len() > 2 {
            let cut = &wire[..wire.len() - 1];
            assert!(<$written>::decode(cut).is_err());
            assert!(<$generated>::decode(cut).is_err());
        }

        // Clearing gives the empty message back.
        let mut cleared = ours.clone();
        cleared.clear();
        assert_eq!(cleared, <$written>::default());
    }};
}

/// Byte strings of every length a message holds, and some it does not.
fn byte_values() -> Vec<Vec<u8>> {
    let mut out = vec![vec![], vec![0], vec![0xff]];
    for len in [15usize, 16, 17, 24, 32, 48, 64, 127, 128, 300] {
        out.push((0..len).map(|i| (i * 37 + len) as u8).collect());
        out.push(vec![0; len]);
        out.push(vec![0xff; len]);
    }
    out
}

macro_rules! bytes_message {
    ($test:ident, $name:ident) => {
        #[test]
        fn $test() {
            for value in byte_values() {
                same_wire!(numeric::proto::$name, generated::$name, value);
            }
            assert_eq!(
                <numeric::proto::$name>::full_name(),
                concat!("numeric.v1.", stringify!($name))
            );
        }
    };
}

bytes_message!(n128_matches_the_schema, N128);
bytes_message!(n192_matches_the_schema, N192);
bytes_message!(n256_matches_the_schema, N256);
bytes_message!(n384_matches_the_schema, N384);
bytes_message!(n512_matches_the_schema, N512);
bytes_message!(i128_matches_the_schema, I128);
bytes_message!(u128_matches_the_schema, U128);
bytes_message!(i256_matches_the_schema, I256);
bytes_message!(u256_matches_the_schema, U256);

#[test]
fn decimal_matches_the_schema() {
    for value in [
        "",
        "0",
        "-2.5e8",
        "1234.5",
        "0.000000000000000001",
        &"9".repeat(200),
    ] {
        same_wire!(numeric::proto::Decimal, google::Decimal, value.to_string());
    }
    assert_eq!(numeric::proto::Decimal::full_name(), "google.type.Decimal");

    // Text that is not UTF-8 is refused by both.
    let bad = [0x0a, 0x02, 0xff, 0xfe];
    assert!(numeric::proto::Decimal::decode(&bad[..]).is_err());
    assert!(google::Decimal::decode(&bad[..]).is_err());
}

#[test]
fn the_schema_has_no_message_the_crate_lacks() {
    // Every message of the schema, by name. A message added to the schema
    // and not to the crate fails here.
    let schema = include_str!("../../proto/numeric/v1/numeric.proto");
    let mut names: Vec<&str> = schema
        .lines()
        .filter_map(|l| l.strip_prefix("message "))
        .map(|l| l.trim_end_matches(['{', ' ']))
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "I128", "I256", "N128", "N192", "N256", "N384", "N512", "U128", "U256"
        ]
    );
}
