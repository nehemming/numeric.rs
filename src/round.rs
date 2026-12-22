//! The rounding modes the decimal types share.

use core::fmt;

/// How `round` and `quantize` treat the digits they discard.
///
/// The names are those of the Go module's `RoundMode` constants without
/// their prefix: `RoundHalfEven` is [`RoundMode::HalfEven`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoundMode {
    /// Toward zero: the digits are cut off.
    Towards,
    /// Away from zero whenever any discarded digit is not zero.
    Away,
    /// To the nearest; a value exactly half way goes toward zero.
    HalfDown,
    /// To the nearest; a value exactly half way goes away from zero.
    HalfUp,
    /// To the nearest; a value exactly half way goes to the even neighbour.
    HalfEven,
    /// Toward positive infinity.
    Ceiling,
    /// Toward negative infinity.
    Floor,
}

impl RoundMode {
    /// Every mode, in the order of the Go constants.
    pub const ALL: [RoundMode; 7] = [
        RoundMode::Towards,
        RoundMode::Away,
        RoundMode::HalfDown,
        RoundMode::HalfUp,
        RoundMode::HalfEven,
        RoundMode::Ceiling,
        RoundMode::Floor,
    ];

    /// The name the Go module's `String` method gives the mode.
    pub const fn as_str(self) -> &'static str {
        match self {
            RoundMode::Towards => "towards",
            RoundMode::Away => "away",
            RoundMode::HalfDown => "1/2 down",
            RoundMode::HalfUp => "1/2 up",
            RoundMode::HalfEven => "1/2 even",
            RoundMode::Ceiling => "ceiling",
            RoundMode::Floor => "floor",
        }
    }
}

impl fmt::Display for RoundMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}
