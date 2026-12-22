//! Conversions between the decimal types.
//!
//! Every conversion is a `From`: none can fail, because a value that does
//! not fit the narrower type is still a value of it, an overflow or one
//! marked inexact.

use crate::dec;

/// `From` in both directions between two decimal types, each given as its
/// type and its numbers of words and fraction words.
macro_rules! decimal_between {
    (
        $narrow:ty, $nn:literal, $nf:literal, $narrow_name:literal;
        $wide:ty, $wn:literal, $wf:literal, $wide_name:literal
    ) => {
        impl From<$narrow> for $wide {
            #[doc = concat!("The ", $narrow_name, " value as ", $wide_name, ".")]
            ///
            /// A finite value keeps its digits. If the wider type has more
            /// decimal places, a truncated value becomes approximate: what
            /// it lost was less than a unit in its own last place, which is
            /// many units of the new one. An overflow becomes NaN, because
            /// its magnitude is unknown and may be in range here.
            fn from(x: $narrow) -> $wide {
                <$wide>::from_words(dec::convert::<$nn, $nf, $wn, $wf>(&x.words()))
            }
        }

        impl From<$wide> for $narrow {
            #[doc = concat!("The ", $wide_name, " value as ", $narrow_name, ".")]
            ///
            /// A whole part with more digits than the narrower type holds
            /// gives an overflow. Decimal places beyond those it holds are
            /// cut off, and the result is marked inexact if any of them was
            /// not zero.
            fn from(x: $wide) -> $narrow {
                <$narrow>::from_words(dec::convert::<$wn, $wf, $nn, $nf>(&x.words()))
            }
        }
    };
}

decimal_between!(crate::N128, 2, 1, "18.18"; crate::N192, 3, 2, "18.36");
decimal_between!(crate::N128, 2, 1, "18.18"; crate::N256, 4, 2, "36.36");
decimal_between!(crate::N192, 3, 2, "18.36"; crate::N256, 4, 2, "36.36");
decimal_between!(crate::N128, 2, 1, "18.18"; crate::N384, 6, 4, "36.72");
decimal_between!(crate::N192, 3, 2, "18.36"; crate::N384, 6, 4, "36.72");
decimal_between!(crate::N256, 4, 2, "36.36"; crate::N384, 6, 4, "36.72");
decimal_between!(crate::N128, 2, 1, "18.18"; crate::N512, 8, 4, "72.72");
decimal_between!(crate::N192, 3, 2, "18.36"; crate::N512, 8, 4, "72.72");
decimal_between!(crate::N256, 4, 2, "36.36"; crate::N512, 8, 4, "72.72");
decimal_between!(crate::N384, 6, 4, "36.72"; crate::N512, 8, 4, "72.72");
