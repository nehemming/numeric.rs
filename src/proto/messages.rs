//! The message types, written out by hand so that the crate needs neither
//! a code generator nor the derive macros of `prost`.
//!
//! Each message of the two schemas has one field, numbered 1: the bytes of
//! a value, or for [`Decimal`] its text. The `checks` crate of the
//! repository generates the same messages from the schemas and tests that
//! these read and write the same bytes.

use prost::bytes::{Buf, BufMut};
use prost::encoding::{self, DecodeContext, WireType};
use prost::{DecodeError, Message, Name};

/// Implements `prost::Message` for a message whose only field is `value`,
/// numbered 1, of the protocol buffer type `$kind`.
macro_rules! message {
    ($(#[$doc:meta])* $name:ident, $package:literal, $kind:ident, $field:ty) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
        pub struct $name {
            /// Field 1 of the message.
            pub value: $field,
        }

        impl Message for $name {
            fn encode_raw(&self, buf: &mut impl BufMut) {
                // A field that holds its default is left off the wire.
                if !self.value.is_empty() {
                    encoding::$kind::encode(1, &self.value, buf);
                }
            }

            fn merge_field(
                &mut self,
                tag: u32,
                wire_type: WireType,
                buf: &mut impl Buf,
                ctx: DecodeContext,
            ) -> Result<(), DecodeError> {
                match tag {
                    1 => encoding::$kind::merge(wire_type, &mut self.value, buf, ctx),
                    // A field this version does not know is passed over.
                    _ => encoding::skip_field(wire_type, tag, buf, ctx),
                }
            }

            fn encoded_len(&self) -> usize {
                if self.value.is_empty() {
                    0
                } else {
                    encoding::$kind::encoded_len(1, &self.value)
                }
            }

            fn clear(&mut self) {
                self.value.clear();
            }
        }

        impl Name for $name {
            const NAME: &'static str = stringify!($name);
            const PACKAGE: &'static str = $package;
        }
    };
}

message! {
    /// `numeric.v1.N128`: a decimal of 18 whole digits and 18 decimal
    /// places.
    ///
    /// `value` is the 16 bytes of [`N128::to_be_bytes`](crate::N128::to_be_bytes).
    /// A reader also takes the bytes of an [`N192`] or an [`N256`] and
    /// narrows the value, so a field may change between the three types.
    N128, "numeric.v1", bytes, Vec<u8>
}

message! {
    /// `numeric.v1.N192`: a decimal of 18 whole digits and 36 decimal
    /// places.
    ///
    /// `value` is the 24 bytes of [`N192::to_be_bytes`](crate::N192::to_be_bytes).
    /// A reader also takes the bytes of an [`N128`] or an [`N256`] and
    /// converts the value.
    N192, "numeric.v1", bytes, Vec<u8>
}

message! {
    /// `numeric.v1.N256`: a decimal of 36 whole digits and 36 decimal
    /// places.
    ///
    /// `value` is the 32 bytes of [`N256::to_be_bytes`](crate::N256::to_be_bytes).
    /// A reader also takes the bytes of an [`N128`] or an [`N192`] and
    /// widens the value.
    N256, "numeric.v1", bytes, Vec<u8>
}

message! {
    /// `numeric.v1.N384`: a decimal of 36 whole digits and 72 decimal
    /// places.
    ///
    /// `value` is the 48 bytes of [`N384::to_be_bytes`](crate::N384::to_be_bytes),
    /// and a reader takes no other length.
    N384, "numeric.v1", bytes, Vec<u8>
}

message! {
    /// `numeric.v1.N512`: a decimal of 72 whole digits and 72 decimal
    /// places.
    ///
    /// `value` is the 64 bytes of [`N512::to_be_bytes`](crate::N512::to_be_bytes),
    /// and a reader takes no other length.
    N512, "numeric.v1", bytes, Vec<u8>
}

message! {
    /// `numeric.v1.I128`: a signed integer of 128 bits.
    ///
    /// `value` is its 16 bytes in two's complement, most significant first,
    /// as [`I128::to_be_bytes`](crate::I128::to_be_bytes) writes them.
    I128, "numeric.v1", bytes, Vec<u8>
}

message! {
    /// `numeric.v1.U128`: an unsigned integer of 128 bits.
    ///
    /// `value` is its 16 bytes, most significant first, as
    /// [`U128::to_be_bytes`](crate::U128::to_be_bytes) writes them.
    U128, "numeric.v1", bytes, Vec<u8>
}

message! {
    /// `numeric.v1.I256`: a signed integer of 256 bits.
    ///
    /// `value` is its 32 bytes in two's complement, most significant first,
    /// as [`I256::to_be_bytes`](crate::I256::to_be_bytes) writes them.
    I256, "numeric.v1", bytes, Vec<u8>
}

message! {
    /// `numeric.v1.U256`: an unsigned integer of 256 bits.
    ///
    /// `value` is its 32 bytes, most significant first, as
    /// [`U256::to_be_bytes`](crate::U256::to_be_bytes) writes them.
    U256, "numeric.v1", bytes, Vec<u8>
}

message! {
    /// `google.type.Decimal`: Google's message for a decimal number, which
    /// anything that knows Google's common types can read.
    ///
    /// `value` is the number as text: an optional sign, digits with an
    /// optional decimal point, and an optional exponent, such as `-2.5e8`.
    /// An empty `value` is zero. This crate writes the plain form, without
    /// an exponent.
    Decimal, "google.type", string, String
}
