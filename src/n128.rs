#![doc = include_str!("../docs/n128.md")]

use crate::dec::api::decimal_type;

/// Size of the value in bytes.
pub const BYTES: usize = 16;

mod core_ops {
    use crate::dec::n128::{self as narrow_ops, WF, narrow, wide};
    use crate::dec::{self, flags, sum, text};
    use crate::{Error, RoundMode};

    pub(super) type Words = narrow_ops::Words;
    pub(super) const BYTES: usize = 16;
    pub(super) const DIGITS: i64 = 36;
    pub(super) const ZERO: Words = [0, 0];
    pub(super) const ONE: Words = [1, 0];
    pub(super) const NAN: Words = [1 << 62, 0];
    pub(super) const MAX: Words = [dec::R - 1, dec::R - 1];

    /// Whether both operands are exact, when the arithmetic of this shape
    /// gives what that of the wider one would.
    #[inline(always)]
    fn exact(x: &Words, y: &Words) -> bool {
        (dec::marked(x) | dec::marked(y)) == 0
    }

    #[inline]
    pub(super) fn add(x: &Words, y: &Words) -> Words {
        if exact(x, y) {
            return dec::add(x, y, false);
        }
        narrow(&dec::add(&wide(x), &wide(y), false))
    }
    #[inline]
    pub(super) fn sub(x: &Words, y: &Words) -> Words {
        if exact(x, y) {
            return dec::add(x, y, true);
        }
        narrow(&dec::add(&wide(x), &wide(y), true))
    }
    #[inline]
    pub(super) fn mul(x: &Words, y: &Words) -> Words {
        if exact(x, y) {
            return dec::mul::<2, 1>(x, y);
        }
        narrow(&dec::mul::<3, WF>(&wide(x), &wide(y)))
    }
    #[inline]
    pub(super) fn div(x: &Words, y: &Words) -> Words {
        if exact(x, y) {
            return dec::div::<2, 1>(x, y);
        }
        narrow(&dec::div::<3, WF>(&wide(x), &wide(y)))
    }
    pub(super) fn div_rem(x: &Words, y: &Words) -> (Words, Words) {
        let (q, r) = dec::div_rem::<3, WF>(&wide(x), &wide(y));
        (narrow(&q), narrow(&r))
    }
    pub(super) fn pow(x: &Words, exp: i64) -> Words {
        narrow(&dec::pow::pow::<3, WF>(&wide(x), exp))
    }
    pub(super) fn round(x: &Words, places: i64, mode: RoundMode) -> Words {
        narrow_ops::round(x, places, mode)
    }
    pub(super) fn quantize(x: &Words, y: &Words, mode: RoundMode) -> Words {
        narrow_ops::quantize(x, y, mode)
    }
    pub(super) fn digit_span(x: &Words) -> Option<(i64, i64)> {
        dec::digit_span::<2, 1>(&dec::mag(x))
    }
    pub(super) fn is_integer(x: &Words) -> bool {
        dec::is_integer::<2, 1>(x)
    }
    pub(super) fn from_whole(neg: bool, digits: &[u64], fits: bool) -> Words {
        dec::from_whole::<2, 1>(neg, digits, fits)
    }
    pub(super) fn whole(x: &Words) -> Option<(bool, [u64; 4])> {
        dec::whole::<2, 1>(x)
    }
    pub(super) fn to_i64(x: &Words) -> (i64, bool) {
        dec::to_i64::<2, 1>(x)
    }
    pub(super) fn to_f64(x: &Words) -> f64 {
        text::to_f64::<2, 1>(x)
    }
    pub(super) fn from_f64(v: f64) -> Words {
        narrow(&text::from_f64::<3, WF>(v))
    }
    pub(super) fn parse(s: &[u8]) -> Result<Words, Error> {
        Ok(narrow(&text::parse::<3, WF>(s)?))
    }
    pub(super) fn parse_exact(s: &[u8]) -> Result<Words, Error> {
        narrow_ops::exact(parse(s)?)
    }
    pub(super) fn text(t: &mut text::Text, x: &Words, plus: bool) -> usize {
        text::text::<2, 1>(t, x, plus)
    }
    pub(super) fn fixed(t: &mut text::Text, x: &Words, places: usize, plus: bool) -> text::Fixed {
        if flags(x) & (dec::NAN | dec::OVER) != 0 {
            // Written as this type writes it, with its own eighteen places.
            return text::fixed::<2, 1>(t, x, 0, plus);
        }
        text::fixed::<3, WF>(t, &wide(x), places, plus)
    }
    pub(super) fn to_be_bytes(x: &Words) -> [u8; BYTES] {
        let mut out = [0; BYTES];
        out[..8].copy_from_slice(&x[0].to_be_bytes());
        out[8..].copy_from_slice(&x[1].to_be_bytes());
        out
    }
    pub(super) fn from_be_bytes(data: &[u8]) -> Result<Words, Error> {
        let (Some(a), Some(b)) = (data.first_chunk::<8>(), data.last_chunk::<8>()) else {
            return Err(Error::InvalidBinary);
        };
        if data.len() != BYTES {
            return Err(Error::InvalidBinary);
        }
        narrow_ops::from_words([u64::from_be_bytes(*a), u64::from_be_bytes(*b)])
    }

    /// A total is kept exactly whatever the scale, so the values are summed
    /// as they are and not through the wider shape.
    pub(super) struct Summer(sum::Summer<2>);

    impl Summer {
        pub(super) const fn new() -> Self {
            Summer(sum::Summer::new())
        }
        pub(super) fn add(&mut self, v: &Words) {
            self.0.add(v)
        }
        pub(super) fn sum(&self) -> Words {
            self.0.sum()
        }
        pub(super) fn avg(&self) -> Words {
            self.0.avg()
        }
    }
}

decimal_type! {
    /// A signed decimal with 18 digits before the decimal point and 18 after
    /// it, held in 16 bytes.
    ///
    /// The default value is zero. A value is plain data: `Copy`, comparable,
    /// hashable and sortable. Comparison is by the stored value, so an exact
    /// 1 and a truncated `~1` are equal under `==`; their bytes, from
    /// [`to_be_bytes`](Numeric::to_be_bytes), differ.
    ///
    /// No operation allocates.
    Numeric, module = "n128", whole = 18, places = 18
}
