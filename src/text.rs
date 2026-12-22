//! Reading decimal integers from text, shared by the integer types.

use crate::Error;

/// The digits one pass takes: the most a `u64` always holds.
const CHUNK_DIGITS: usize = 19;

/// Splits an optional leading `+` or `-` from `s`, reporting a `-`.
pub(crate) const fn split_sign(s: &[u8]) -> (bool, &[u8]) {
    match s {
        [b'+', rest @ ..] => (false, rest),
        [b'-', rest @ ..] => (true, rest),
        _ => (false, s),
    }
}

/// Reads `digits`, which must be decimal digits and nothing else, as a
/// `u128`.
///
/// The text is taken nineteen digits at a time, and each group is checked
/// before it is added. So where text is wrong in two ways, too large and
/// holding a stray character, the error is for whichever comes first, as it
/// is in the Go module.
pub(crate) const fn parse_u128(digits: &[u8]) -> Result<u128, Error> {
    if digits.is_empty() {
        return Err(Error::NoDigitsInInput);
    }
    let mut value: u128 = 0;
    let mut at = 0;
    while at < digits.len() {
        let mut part: u64 = 0;
        let mut scale: u64 = 1;
        let mut taken = 0;
        while at < digits.len() && taken < CHUNK_DIGITS {
            let d = digits[at].wrapping_sub(b'0');
            if d > 9 {
                return Err(Error::InvalidCharacter);
            }
            part = part * 10 + d as u64;
            scale *= 10;
            at += 1;
            taken += 1;
        }
        value = match value.checked_mul(scale as u128) {
            Some(v) => match v.checked_add(part as u128) {
                Some(v) => v,
                None => return Err(Error::IntegerOutOfRange),
            },
            None => return Err(Error::IntegerOutOfRange),
        };
    }
    Ok(value)
}
