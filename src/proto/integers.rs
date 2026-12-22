//! The integer messages. Each holds its number in the bytes the type's own
//! `to_be_bytes` writes: two's complement, most significant byte first.

use crate::Error;
use crate::i128::Int as I128;
use crate::i256::Int as I256;
use crate::u128::UInt as U128;
use crate::u256::UInt as U256;

/// The length of the wider integer messages, which a reader of a narrower
/// one accepts and narrows.
const WIDE: usize = 32;

impl super::I128 {
    /// Makes the message hold `v`, reusing the bytes it already has. Once
    /// the message has held a value this does not allocate.
    pub fn set(&mut self, v: I128) {
        self.value.clear();
        self.value.extend_from_slice(&v.to_be_bytes());
    }
}

impl From<I128> for super::I128 {
    fn from(v: I128) -> Self {
        Self {
            value: v.to_be_bytes().to_vec(),
        }
    }
}

impl TryFrom<&super::I128> for I128 {
    type Error = Error;

    /// Returns the value the message holds. An empty value is zero.
    ///
    /// A value of 32 bytes is read as the 256-bit signed integer and
    /// narrowed; if it does not fit the error is
    /// [`Error::IntegerOutOfRange`]. A value of any other length is
    /// [`Error::InvalidBinary`].
    fn try_from(msg: &super::I128) -> Result<I128, Error> {
        let b = msg.value.as_slice();
        match b.len() {
            0 => Ok(I128::ZERO),
            WIDE => {
                // It fits if the top half only repeats the sign of the low.
                let (top, low) = b.split_at(WIDE - I128::BYTES);
                let v = I128::try_from(low)?;
                let fill = if v.is_negative() { 0xff } else { 0 };
                if top.iter().all(|&byte| byte == fill) {
                    Ok(v)
                } else {
                    Err(Error::IntegerOutOfRange)
                }
            }
            _ => I128::try_from(b),
        }
    }
}

impl TryFrom<super::I128> for I128 {
    type Error = Error;
    fn try_from(msg: super::I128) -> Result<I128, Error> {
        I128::try_from(&msg)
    }
}

impl super::U128 {
    /// Makes the message hold `v`, reusing the bytes it already has. Once
    /// the message has held a value this does not allocate.
    pub fn set(&mut self, v: U128) {
        self.value.clear();
        self.value.extend_from_slice(&v.to_be_bytes());
    }
}

impl From<U128> for super::U128 {
    fn from(v: U128) -> Self {
        Self {
            value: v.to_be_bytes().to_vec(),
        }
    }
}

impl TryFrom<&super::U128> for U128 {
    type Error = Error;

    /// Returns the value the message holds. An empty value is zero.
    ///
    /// A value of 32 bytes is read as the 256-bit unsigned integer and
    /// narrowed; if it does not fit the error is
    /// [`Error::IntegerOutOfRange`]. A value of any other length is
    /// [`Error::InvalidBinary`].
    fn try_from(msg: &super::U128) -> Result<U128, Error> {
        let b = msg.value.as_slice();
        match b.len() {
            0 => Ok(U128::ZERO),
            WIDE => {
                let (top, low) = b.split_at(WIDE - U128::BYTES);
                if top.iter().all(|&byte| byte == 0) {
                    U128::try_from(low)
                } else {
                    Err(Error::IntegerOutOfRange)
                }
            }
            _ => U128::try_from(b),
        }
    }
}

impl TryFrom<super::U128> for U128 {
    type Error = Error;
    fn try_from(msg: super::U128) -> Result<U128, Error> {
        U128::try_from(&msg)
    }
}

impl super::I256 {
    /// Makes the message hold `v`, reusing the bytes it already has. Once
    /// the message has held a value this does not allocate.
    pub fn set(&mut self, v: I256) {
        self.value.clear();
        self.value.extend_from_slice(&v.to_be_bytes());
    }
}

impl From<I256> for super::I256 {
    fn from(v: I256) -> Self {
        Self {
            value: v.to_be_bytes().to_vec(),
        }
    }
}

impl TryFrom<&super::I256> for I256 {
    type Error = Error;

    /// Returns the value the message holds. An empty value is zero.
    ///
    /// A value of 16 bytes is read as the 128-bit signed integer and
    /// widened, so that a field can change from `I128` to `I256` while
    /// older writers are still in use. A value of any other length is
    /// [`Error::InvalidBinary`].
    fn try_from(msg: &super::I256) -> Result<I256, Error> {
        let b = msg.value.as_slice();
        match b.len() {
            0 => Ok(I256::ZERO),
            I128::BYTES => I128::try_from(b).map(I256::from),
            _ => I256::try_from(b),
        }
    }
}

impl TryFrom<super::I256> for I256 {
    type Error = Error;
    fn try_from(msg: super::I256) -> Result<I256, Error> {
        I256::try_from(&msg)
    }
}

impl super::U256 {
    /// Makes the message hold `v`, reusing the bytes it already has. Once
    /// the message has held a value this does not allocate.
    pub fn set(&mut self, v: U256) {
        self.value.clear();
        self.value.extend_from_slice(&v.to_be_bytes());
    }
}

impl From<U256> for super::U256 {
    fn from(v: U256) -> Self {
        Self {
            value: v.to_be_bytes().to_vec(),
        }
    }
}

impl TryFrom<&super::U256> for U256 {
    type Error = Error;

    /// Returns the value the message holds. An empty value is zero.
    ///
    /// A value of 16 bytes is read as the 128-bit unsigned integer and
    /// widened, so that a field can change from `U128` to `U256` while
    /// older writers are still in use. A value of any other length is
    /// [`Error::InvalidBinary`].
    fn try_from(msg: &super::U256) -> Result<U256, Error> {
        let b = msg.value.as_slice();
        match b.len() {
            0 => Ok(U256::ZERO),
            U128::BYTES => U128::try_from(b).map(U256::from),
            _ => U256::try_from(b),
        }
    }
}

impl TryFrom<super::U256> for U256 {
    type Error = Error;
    fn try_from(msg: super::U256) -> Result<U256, Error> {
        U256::try_from(&msg)
    }
}
