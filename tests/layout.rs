use numeric::{I128, I256, N128, N192, N256, N384, N512, U128, U256};
use numeric::{i128, i256, n128, n192, n256, n384, n512, u128, u256};

#[test]
fn layout_sizes_match_go_module() {
    // Sizes from the Go packages.
    assert_eq!(n512::BYTES, 64);
    assert_eq!(n384::BYTES, 48);
    assert_eq!(n256::BYTES, 32);
    assert_eq!(n192::BYTES, 24);
    assert_eq!(n128::BYTES, 16);
    assert_eq!(i128::BYTES, 16);
    assert_eq!(u128::BYTES, 16);
    assert_eq!(i256::BYTES, 32);
    assert_eq!(u256::BYTES, 32);
}

#[test]
fn the_128_bit_integers_are_16_bytes() {
    assert_eq!(size_of::<I128>(), i128::BYTES);
    assert_eq!(size_of::<U128>(), u128::BYTES);
    assert_eq!(I128::BITS, 128);
    assert_eq!(U128::BITS, 128);
    assert_eq!(i128::BITS, 128);
    assert_eq!(u128::BITS, 128);
    // The types add nothing to the native integers they hold. How those
    // are aligned is the processor's choice: sixteen bytes on most, eight on
    // s390x, so an `Option` of one is 32 bytes on the first and 24 on the
    // second.
    assert_eq!(align_of::<I128>(), align_of::<core::primitive::i128>());
    assert_eq!(align_of::<U128>(), align_of::<core::primitive::u128>());
    assert_eq!(
        size_of::<Option<I128>>(),
        size_of::<Option<core::primitive::i128>>()
    );
    assert_eq!(
        size_of::<Option<U128>>(),
        size_of::<Option<core::primitive::u128>>()
    );
}

#[test]
fn the_256_bit_integers_are_32_bytes() {
    assert_eq!(size_of::<I256>(), i256::BYTES);
    assert_eq!(size_of::<U256>(), u256::BYTES);
    assert_eq!(I256::BYTES, 32);
    assert_eq!(U256::BYTES, 32);
    assert_eq!(I256::BITS, 256);
    assert_eq!(U256::BITS, 256);
    assert_eq!(i256::BITS, 256);
    assert_eq!(u256::BITS, 256);
    // Four 64-bit words, aligned as a word is: to eight bytes on a 64-bit
    // processor and to four on 32-bit x86.
    assert_eq!(align_of::<I256>(), align_of::<u64>());
    assert_eq!(align_of::<U256>(), align_of::<u64>());

    // Two's complement, most significant byte first.
    let minus_two = I256::from(-2).to_be_bytes();
    assert!(minus_two[..31].iter().all(|&b| b == 0xff) && minus_two[31] == 0xfe);
    let mut top = [0u8; 32];
    top[0] = 0x80;
    assert_eq!(I256::MIN.to_be_bytes(), top);
    assert_eq!(U256::MAX.to_be_bytes(), [0xff; 32]);

    // The words read most significant first, as the Go module's do.
    let x: U256 = "18446744073709551617".parse().unwrap(); // 2^64 + 1
    assert_eq!(x.words(), [0, 0, 1, 1]);
    assert_eq!(U256::from_words([0, 0, 1, 1]), x);
    assert_eq!(U256::from_words([u64::MAX; 4]), U256::MAX);
    assert_eq!(I256::from(-1).cast_unsigned().words(), [u64::MAX; 4]);
}

#[test]
fn the_decimals_are_the_size_of_their_binary_form() {
    assert_eq!(size_of::<N128>(), n128::BYTES);
    assert_eq!(N128::BYTES, n128::BYTES);
    // Words of 64 bits, aligned as a word is.
    assert_eq!(align_of::<N128>(), align_of::<u64>());
    assert_eq!(align_of::<N256>(), align_of::<u64>());
    assert_eq!(align_of::<N512>(), align_of::<u64>());
    assert_eq!((N128::WHOLE_DIGITS, N128::DECIMAL_PLACES), (18, 18));

    assert_eq!(size_of::<N192>(), n192::BYTES);
    assert_eq!(N192::BYTES, n192::BYTES);
    assert_eq!((N192::WHOLE_DIGITS, N192::DECIMAL_PLACES), (18, 36));

    assert_eq!(size_of::<N256>(), n256::BYTES);
    assert_eq!(N256::BYTES, n256::BYTES);
    assert_eq!((N256::WHOLE_DIGITS, N256::DECIMAL_PLACES), (36, 36));
    assert_eq!(size_of::<numeric::Numeric>(), 32);

    assert_eq!(size_of::<N384>(), n384::BYTES);
    assert_eq!(N384::BYTES, n384::BYTES);
    assert_eq!((N384::WHOLE_DIGITS, N384::DECIMAL_PLACES), (36, 72));

    assert_eq!(size_of::<N512>(), n512::BYTES);
    assert_eq!(N512::BYTES, n512::BYTES);
    assert_eq!((N512::WHOLE_DIGITS, N512::DECIMAL_PLACES), (72, 72));
}

#[test]
fn the_wider_decimals_are_limbs_of_nine_digits() {
    // Big-endian 32-bit limbs, each below 10^9, the whole part first. The
    // flags are the top bits of the first five: negative, NaN, overflow,
    // inexact, approximate.
    let limbs = |bytes: &[u8]| -> Vec<u32> {
        bytes
            .chunks(4)
            .map(|c| u32::from_be_bytes(c.try_into().unwrap()))
            .collect()
    };
    let x: N256 = "-1234567890.5".parse().unwrap();
    assert_eq!(
        limbs(&x.to_be_bytes()),
        [1 << 31, 0, 1, 234_567_890, 500_000_000, 0, 0, 0]
    );
    let x: N192 = "-1234567890.5".parse().unwrap();
    assert_eq!(
        limbs(&x.to_be_bytes()),
        [1 << 31 | 1, 234_567_890, 500_000_000, 0, 0, 0]
    );
    let third = N256::ONE / N256::from(3);
    assert_eq!(
        limbs(&third.to_be_bytes())[..5],
        [0, 0, 0, 1 << 31, 333_333_333]
    );
    assert_eq!(limbs(&N256::NAN.to_be_bytes())[..2], [0, 1 << 31]);
    assert_eq!(N256::default().to_be_bytes(), [0; 32]);
    assert_eq!(N192::default().to_be_bytes(), [0; 24]);
    // The widest types have the same flags in the same five limbs.
    let x: N512 = "-1234567890.5".parse().unwrap();
    let l = limbs(&x.to_be_bytes());
    assert_eq!(l.len(), 16);
    assert_eq!(l[0], 1 << 31);
    assert_eq!(l[6..9], [1, 234_567_890, 500_000_000]);
    let x: N384 = "-1234567890.5".parse().unwrap();
    let l = limbs(&x.to_be_bytes());
    assert_eq!(l.len(), 12);
    assert_eq!(l[..5], [1 << 31, 0, 1, 234_567_890, 500_000_000]);
    assert_eq!(
        limbs(&(N384::ONE / N384::from(3)).to_be_bytes())[3],
        1 << 31
    );
}

#[test]
fn n128_is_two_words_of_eighteen_digits() {
    // The whole part and the decimals, each a big-endian 64-bit number, with
    // the sign in the top bit of the first.
    let x: N128 = "-12.5".parse().unwrap();
    let bytes = x.to_be_bytes();
    let words = [
        u64::from_be_bytes(bytes[..8].try_into().unwrap()),
        u64::from_be_bytes(bytes[8..].try_into().unwrap()),
    ];
    assert_eq!(words, [1 << 63 | 12, 500_000_000_000_000_000]);
    assert_eq!(N128::default().to_be_bytes(), [0; 16]);
}

#[test]
fn integers_are_written_most_significant_byte_first() {
    // Two's complement, as the binary form and the protocol buffer messages
    // carry it.
    for (text, want) in [
        ("0", [0u64, 0]),
        ("1", [0, 1]),
        ("18446744073709551616", [1, 0]), // 2^64
        ("-1", [u64::MAX, u64::MAX]),
    ] {
        let x: I128 = text.parse().unwrap();
        let bytes = x.to_be_bytes();
        let words = [
            u64::from_be_bytes(bytes[..8].try_into().unwrap()),
            u64::from_be_bytes(bytes[8..].try_into().unwrap()),
        ];
        assert_eq!(words, want, "{text}");
        assert_eq!(x.cast_unsigned().words(), (want[0], want[1]), "{text}");
    }
}

#[cfg(feature = "proto")]
mod messages {
    use numeric::proto;
    use prost::Message;

    #[test]
    fn empty_message_is_zero() {
        // proto3 writes nothing for an empty bytes field, and the spec reads
        // an empty value as zero.
        assert!(proto::N256::default().encode_to_vec().is_empty());
        assert!(proto::N128::default().encode_to_vec().is_empty());
        assert!(proto::I256::default().encode_to_vec().is_empty());
        assert_eq!(
            numeric::I128::try_from(proto::I128::default()),
            Ok(numeric::I128::ZERO)
        );
        assert_eq!(
            numeric::U128::try_from(proto::U128::default()),
            Ok(numeric::U128::ZERO)
        );
        assert_eq!(
            numeric::I256::try_from(proto::I256::default()),
            Ok(numeric::I256::ZERO)
        );
        assert_eq!(
            numeric::U256::try_from(proto::U256::default()),
            Ok(numeric::U256::ZERO)
        );
    }

    #[test]
    fn a_field_can_change_size() {
        // A 256-bit message reads the sixteen bytes of the 128-bit one, and
        // the 128-bit one reads thirty-two bytes that fit it.
        let narrow = proto::I128::from(numeric::I128::from(-42));
        let wide = proto::I256 {
            value: narrow.value.clone(),
        };
        assert_eq!(numeric::I256::try_from(&wide), Ok(numeric::I256::from(-42)));
        let wide = proto::I256::from(numeric::I256::from(-42));
        let narrow = proto::I128 { value: wide.value };
        assert_eq!(
            numeric::I128::try_from(&narrow),
            Ok(numeric::I128::from(-42))
        );

        let wide = proto::U256::from(numeric::U256::MAX);
        let narrow = proto::U128 { value: wide.value };
        assert_eq!(
            numeric::U128::try_from(&narrow),
            Err(numeric::Error::IntegerOutOfRange)
        );
        let narrow = proto::U128::from(numeric::U128::MAX);
        let wide = proto::U256 {
            value: narrow.value,
        };
        assert_eq!(
            numeric::U256::try_from(&wide),
            Ok(numeric::U256::from(u128::MAX))
        );
    }

    #[test]
    fn the_wide_decimals_read_only_their_own_bytes() {
        // N384 and N512 are not widenings of the narrower decimals: their
        // decimals begin at a different limb. A message of either refuses
        // the bytes of every other decimal, where the three narrower ones
        // read each other's.
        use numeric::{Error, N128, N192, N256, N384, N512};

        assert!(proto::N384::default().encode_to_vec().is_empty());
        assert_eq!(N384::try_from(proto::N384::default()), Ok(N384::ZERO));
        assert_eq!(N512::try_from(proto::N512::default()), Ok(N512::ZERO));

        let x: N384 = "-1234.5".parse().unwrap();
        let msg = proto::N384::from(x);
        assert_eq!(msg.value.len(), 48);
        let back = proto::N384::decode(msg.encode_to_vec().as_slice()).unwrap();
        assert_eq!(N384::try_from(&back), Ok(x));

        let y: N512 = "-1234.5".parse().unwrap();
        let msg = proto::N512::from(y);
        assert_eq!(msg.value.len(), 64);
        let back = proto::N512::decode(msg.encode_to_vec().as_slice()).unwrap();
        assert_eq!(N512::try_from(&back), Ok(y));

        let others: [Vec<u8>; 5] = [
            N128::ONE.to_be_bytes().to_vec(),
            N192::ONE.to_be_bytes().to_vec(),
            N256::ONE.to_be_bytes().to_vec(),
            N384::ONE.to_be_bytes().to_vec(),
            N512::ONE.to_be_bytes().to_vec(),
        ];
        for bytes in others {
            let n = bytes.len();
            let as_384 = N384::try_from(proto::N384 {
                value: bytes.clone(),
            });
            let as_512 = N512::try_from(proto::N512 { value: bytes });
            assert_eq!(as_384.is_ok(), n == 48, "{n} bytes as N384");
            assert_eq!(as_512.is_ok(), n == 64, "{n} bytes as N512");
            if n != 48 {
                assert_eq!(as_384, Err(Error::InvalidBinary));
            }
            if n != 64 {
                assert_eq!(as_512, Err(Error::InvalidBinary));
            }
        }

        // A message that has held a value takes another in the same bytes.
        let mut msg = proto::N512::from(N512::MAX);
        let held = msg.value.as_ptr();
        msg.set(y);
        assert_eq!(msg.value.as_ptr(), held);
        assert_eq!(N512::try_from(msg), Ok(y));
    }

    #[test]
    fn one_in_n256_layout_round_trips() {
        // In the n256 layout, eight big-endian u32 limbs with limb 3 holding
        // the units digit of the whole part. The value 1 is therefore a
        // single 1 in the last byte of limb 3, which is byte 15.
        let mut bytes = [0u8; 32];
        bytes[15] = 1;

        let msg = proto::N256 {
            value: bytes.to_vec(),
        };
        let wire = msg.encode_to_vec();
        let back = proto::N256::decode(wire.as_slice()).expect("decode N256");

        assert_eq!(back.value, bytes);
    }

    #[test]
    fn one_in_n128_layout_round_trips() {
        // In the n128 layout, word 0 is the whole part as a big-endian u64,
        // so the value 1 is a 1 in byte 7.
        let mut bytes = [0u8; 16];
        bytes[7] = 1;

        let msg = proto::N128 {
            value: bytes.to_vec(),
        };
        let wire = msg.encode_to_vec();
        let back = proto::N128::decode(wire.as_slice()).expect("decode N128");

        assert_eq!(back.value, bytes);
    }
}
