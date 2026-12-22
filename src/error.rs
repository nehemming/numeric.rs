//! The error every type of this crate shares.

use core::fmt;

/// Why a value could not be read from text, from its binary form, or from
/// another type.
///
/// The variants and their messages are those of the Go module's error
/// constants, so a failure reads the same in both languages. The Go errors
/// also quote the rejected input; this type does not, which keeps it `Copy`
/// and keeps every failing path free of allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The text has no digits. Go: `ErrNoDigitsInInput`.
    NoDigitsInInput,
    /// The text holds a character that cannot appear at that position. Go:
    /// `ErrInvalidCharacter`.
    InvalidCharacter,
    /// The number does not fit the type. Go: `ErrIntegerOutOfRange`.
    IntegerOutOfRange,
    /// The binary data is not a valid encoding of the type. Go:
    /// `ErrInvalidBinary`.
    InvalidBinary,
    /// More than two `~` marks. Go: `ErrMultipleUnderflowSymbols`.
    MultipleUnderflowSymbols,
    /// More than one `<` mark. Go: `ErrMultipleOverflowSymbols`.
    MultipleOverflowSymbols,
    /// A second sign after a `-`. Go: `ErrMultipleMinusSigns`.
    MultipleMinusSigns,
    /// A second sign after a `+`. Go: `ErrMultiplePlusSigns`.
    MultiplePlusSigns,
    /// A decimal point where none can be. Go: `ErrInvalidDecimalPoint`.
    InvalidDecimalPoint,
    /// A second exponent. Go: `ErrMultipleExponents`.
    MultipleExponents,
    /// A second sign in the exponent. Go: `ErrMultipleExponentSigns`.
    MultipleExponentSigns,
    /// An exponent with no digits. Go: `ErrNoExponentValue`.
    NoExponentValue,
    /// The float is not a number, or is beyond the range of the type. Go:
    /// `ErrFloatOutOfRange`.
    FloatOutOfRange,
    /// The text is well formed but is not a number the type holds exactly:
    /// it is empty or `NaN`, carries a `~` or `<` mark, is out of range, or
    /// has more decimal places than the type. Go: `ErrNotExact`.
    NotExact,
}

impl Error {
    /// The message, which is the text of the matching Go error.
    pub const fn as_str(self) -> &'static str {
        match self {
            Error::NoDigitsInInput => "no digits in input",
            Error::InvalidCharacter => "invalid character",
            Error::IntegerOutOfRange => "integer value out of range for the numeric type",
            Error::InvalidBinary => "invalid numeric binary encoding",
            Error::MultipleUnderflowSymbols => "multiple underflow symbols (~) not allowed",
            Error::MultipleOverflowSymbols => "multiple overflow symbols (<) not allowed",
            Error::MultipleMinusSigns => "multiple sign symbols (-) not allowed",
            Error::MultiplePlusSigns => "multiple sign symbols (+) not allowed",
            Error::InvalidDecimalPoint => "invalid decimal points",
            Error::MultipleExponents => "multiple exponents",
            Error::MultipleExponentSigns => "multiple exponent signs",
            Error::NoExponentValue => "no exponent value",
            Error::FloatOutOfRange => "float value out of range for the numeric type",
            Error::NotExact => "not an exactly representable number",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl core::error::Error for Error {}
