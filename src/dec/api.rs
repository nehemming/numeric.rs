//! The public face every decimal type shares.
//!
//! `decimal_core!` makes a private module `core_ops` that binds the shared
//! arithmetic to one shape, and `decimal_type!` builds the public type on
//! whatever `core_ops` its module has. The 16-byte type writes its own
//! `core_ops`, since its arithmetic goes through a wider shape.

/// Makes `core_ops` for a type of `$n` words of which `$f` are the fraction.
macro_rules! decimal_core {
    ($n:literal, $f:literal) => {
        mod core_ops {
            use $crate::dec::{self, sum, text};
            use $crate::{Error, RoundMode};

            pub(super) type Words = [u64; $n];
            pub(super) const BYTES: usize = 8 * $n;
            pub(super) const DIGITS: i64 = 18 * $n;
            pub(super) const ZERO: Words = [0; $n];
            pub(super) const ONE: Words = {
                let mut z = [0; $n];
                z[$n - $f - 1] = 1;
                z
            };
            pub(super) const NAN: Words = {
                let mut z = [0; $n];
                z[0] = 1 << 62;
                z
            };
            pub(super) const MAX: Words = [dec::R - 1; $n];

            #[inline]
            pub(super) fn add(x: &Words, y: &Words) -> Words {
                dec::add(x, y, false)
            }
            #[inline]
            pub(super) fn sub(x: &Words, y: &Words) -> Words {
                dec::add(x, y, true)
            }
            #[inline]
            pub(super) fn mul(x: &Words, y: &Words) -> Words {
                dec::mul::<$n, $f>(x, y)
            }
            #[inline]
            pub(super) fn div(x: &Words, y: &Words) -> Words {
                dec::div::<$n, $f>(x, y)
            }
            pub(super) fn div_rem(x: &Words, y: &Words) -> (Words, Words) {
                dec::div_rem::<$n, $f>(x, y)
            }
            pub(super) fn pow(x: &Words, exp: i64) -> Words {
                dec::pow::pow::<$n, $f>(x, exp)
            }
            pub(super) fn round(x: &Words, places: i64, mode: RoundMode) -> Words {
                dec::round::<$n, $f>(x, places, mode)
            }
            pub(super) fn quantize(x: &Words, y: &Words, mode: RoundMode) -> Words {
                dec::quantize::<$n, $f>(x, y, mode)
            }
            pub(super) fn digit_span(x: &Words) -> Option<(i64, i64)> {
                dec::digit_span::<$n, $f>(&dec::mag(x))
            }
            pub(super) fn is_integer(x: &Words) -> bool {
                dec::is_integer::<$n, $f>(x)
            }
            pub(super) fn from_whole(neg: bool, digits: &[u64], fits: bool) -> Words {
                dec::from_whole::<$n, $f>(neg, digits, fits)
            }
            pub(super) fn whole(x: &Words) -> Option<(bool, [u64; 4])> {
                dec::whole::<$n, $f>(x)
            }
            pub(super) fn to_i64(x: &Words) -> (i64, bool) {
                dec::to_i64::<$n, $f>(x)
            }
            pub(super) fn to_f64(x: &Words) -> f64 {
                text::to_f64::<$n, $f>(x)
            }
            pub(super) fn from_f64(v: f64) -> Words {
                text::from_f64::<$n, $f>(v)
            }
            pub(super) fn parse(s: &[u8]) -> Result<Words, Error> {
                text::parse::<$n, $f>(s)
            }
            pub(super) fn parse_exact(s: &[u8]) -> Result<Words, Error> {
                text::exact(text::parse::<$n, $f>(s)?)
            }
            pub(super) fn text(t: &mut text::Text, x: &Words, plus: bool) -> usize {
                text::text::<$n, $f>(t, x, plus)
            }
            pub(super) fn fixed(
                t: &mut text::Text,
                x: &Words,
                places: usize,
                plus: bool,
            ) -> text::Fixed {
                text::fixed::<$n, $f>(t, x, places, plus)
            }
            pub(super) fn to_be_bytes(x: &Words) -> [u8; BYTES] {
                let mut out = [0; BYTES];
                dec::to_be_bytes(x, &mut out);
                out
            }
            pub(super) fn from_be_bytes(data: &[u8]) -> Result<Words, Error> {
                dec::from_be_bytes(data)
            }

            pub(super) struct Summer(sum::Summer<$n>);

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
    };
}

/// Builds the public decimal type `$name` on the `core_ops` of its module.
macro_rules! decimal_type {
    (
        $(#[$doc:meta])*
        $name:ident, module = $module:literal, whole = $whole:literal, places = $places:literal
    ) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Default)]
        #[repr(transparent)]
        pub struct $name(core_ops::Words);

        impl $name {
            /// Zero, which is also the default value.
            pub const ZERO: $name = $name(core_ops::ZERO);

            /// One.
            pub const ONE: $name = $name(core_ops::ONE);

            /// The value that is not a number.
            pub const NAN: $name = $name(core_ops::NAN);

            /// The largest value the type holds: every digit a nine.
            pub const MAX: $name = $name(core_ops::MAX);

            /// The smallest value the type holds, which is `-MAX`.
            pub const MIN: $name = {
                let mut w = core_ops::MAX;
                w[0] |= 1 << 63;
                $name(w)
            };

            /// Size of the value, and of its binary form, in bytes.
            pub const BYTES: usize = core_ops::BYTES;

            /// Digits before the decimal point.
            pub const WHOLE_DIGITS: u32 = $whole;

            /// Digits after the decimal point.
            pub const DECIMAL_PLACES: u32 = $places;

            #[inline]
            fn flags(self) -> u32 {
                $crate::dec::flags(&self.0)
            }

            /// The shortest decimal that reads back as `f`, which is the
            /// number a person would write for that float: `from_f64(0.1)`
            /// is 0.1. A NaN float gives NaN, and the infinities and any
            /// float beyond the range give an overflow. A float with digits
            /// past the last decimal place is cut short there and marked so.
            ///
            /// A float carries at most 17 significant digits, so prefer text
            /// or an integer wherever the exact decimal value is known.
            pub fn from_f64(f: f64) -> $name {
                $name(core_ops::from_f64(f))
            }

            /// The float nearest to the value. NaN gives NaN and an overflow
            /// an infinity. A float cannot hold most decimal fractions
            /// exactly, so the result is for display or for code that needs
            /// a float: do not carry on calculating with it.
            pub fn to_f64(self) -> f64 {
                core_ops::to_f64(&self.0)
            }

            /// The whole part, cut toward zero. NaN gives 0, and a value
            /// outside the range of `i64` gives the nearest `i64`. Use
            /// `i64::try_from` to detect those cases.
            pub fn to_i64_saturating(self) -> i64 {
                core_ops::to_i64(&self.0).0
            }

            /// Reads text: anything `Display` writes, which is what
            /// [`str::parse`] reads too.
            ///
            /// The form is an optional sign, digits with an optional decimal
            /// point, and an optional exponent, with white space allowed
            /// around it. A value may also carry the marks `Display` writes:
            /// `~` for a truncated value, `~~` for an approximate one and
            /// `<` for an overflow. Text that is not of that form is an
            /// error.
            ///
            /// `Ok` does not mean an ordinary number. Empty or blank text
            /// and `NaN` give NaN, the marks are accepted, and digits beyond
            /// the range or the decimal places of the type give an overflow
            /// or a truncated value. Check [`is_exact`](Self::is_exact), or
            /// use [`from_ascii_exact`](Self::from_ascii_exact), for text
            /// from outside the program.
            pub fn from_ascii(text: &[u8]) -> Result<$name, $crate::Error> {
                core_ops::parse(text).map($name)
            }

            /// Reads a plain number, and is the function to use on text that
            /// is not trusted. It accepts the same form as
            /// [`from_ascii`](Self::from_ascii) but only a value the type
            /// holds exactly, so `Ok` means an ordinary, exact number.
            ///
            /// Everything `from_ascii` would report through a mark is
            /// [`Error::NotExact`](crate::Error::NotExact) here: empty text
            /// and `NaN`, text marked with `~` or `<`, a value out of range,
            /// and one with more decimal places than the type has.
            pub fn from_ascii_exact(text: &[u8]) -> Result<$name, $crate::Error> {
                core_ops::parse_exact(text).map($name)
            }

            /// [`from_ascii_exact`](Self::from_ascii_exact) for a string.
            pub fn from_str_exact(text: &str) -> Result<$name, $crate::Error> {
                $name::from_ascii_exact(text.as_bytes())
            }

            /// The binary form: the bytes the Go module's `MarshalBinary`
            /// writes and the protocol buffer message carries.
            pub fn to_be_bytes(self) -> [u8; core_ops::BYTES] {
                core_ops::to_be_bytes(&self.0)
            }

            /// Reads the binary form. Data with a field out of range is
            /// refused. Data that is in range but not what
            /// [`to_be_bytes`](Self::to_be_bytes) writes, such as a negative
            /// exact zero, is read as the value it stands for.
            pub fn from_be_bytes(bytes: [u8; core_ops::BYTES]) -> Result<$name, $crate::Error> {
                core_ops::from_be_bytes(&bytes).map($name)
            }

            /// The sum of `vals`, or zero if there are none.
            ///
            /// The total is accumulated exactly before it is brought back
            /// into range, so the result does not depend on the order of
            /// `vals`: the sum of `MAX`, 1 and -1 is `MAX`, where
            /// `MAX + 1 - 1` is NaN, the overflow in the middle having lost
            /// track of the value. `Iterator::sum` does the same.
            pub fn sum(vals: &[$name]) -> $name {
                // Adding exact values in turn is itself exact, and so
                // already the right answer, until a running total leaves
                // the range or a marked value turns up. Then the whole sum
                // is taken again the long way.
                let mut total = core_ops::ZERO;
                for v in vals {
                    if !$crate::dec::add_plain(&mut total, &v.0) {
                        total = core_ops::add(&total, &v.0);
                        if $crate::dec::marked(&total) != 0 {
                            return vals.iter().sum();
                        }
                    }
                }
                $name(total)
            }

            /// The mean of `vals`, cut toward zero at the last decimal place
            /// and marked inexact if digits were dropped. With no values it
            /// is NaN.
            ///
            /// The total is accumulated exactly, so the mean of values near
            /// the top of the range is right even though their sum is out of
            /// range.
            pub fn avg(vals: &[$name]) -> $name {
                let mut s = core_ops::Summer::new();
                for v in vals {
                    s.add(&v.0);
                }
                $name(s.avg())
            }

            /// The whole quotient of `self / rhs`, cut toward zero, and the
            /// remainder, so that `self = q * rhs + r`. The remainder has
            /// the sign of `self` and a smaller magnitude than `rhs`, as
            /// with `/` and `%` on integers.
            ///
            /// The remainder of exact operands is always exact. If the
            /// quotient is too large for the type it is an overflow and the
            /// remainder is still right. An operand that is not exact makes
            /// both results approximate, except where a result is certain
            /// whatever was lost.
            pub fn div_rem(self, rhs: $name) -> ($name, $name) {
                let (q, r) = core_ops::div_rem(&self.0, &rhs.0);
                ($name(q), $name(r))
            }

            /// The value raised to the integer power `exp`.
            ///
            /// The result is the true power cut toward zero at the last
            /// decimal place and marked truncated if digits were dropped,
            /// exactly as for a single multiplication: the error of repeated
            /// multiplication does not add up. A negative `exp` gives the
            /// reciprocal with the same guarantee. That is for an exact
            /// value: a power of one that is not exact is approximate, apart
            /// from the first power.
            ///
            /// A truncated zero is the exception: it is less than a unit and
            /// not nothing, and so is any positive power of it.
            ///
            /// The power zero is exactly 1 for every value that stands for a
            /// number: not for NaN, and not for an approximate value or an
            /// overflow written `~<`, which claim nothing and give an
            /// approximate 1. A zero raised to a negative power is NaN, as
            /// division by zero is. An overflow raised to a positive power
            /// is an overflow, and to a negative power NaN.
            pub fn pow(self, exp: i32) -> $name {
                $name(core_ops::pow(&self.0, exp as i64))
            }

            /// The magnitude of the value.
            pub fn abs(self) -> $name {
                $name($crate::dec::abs(&self.0))
            }

            /// The value rounded to `places` decimal places using `mode`. A
            /// negative `places` rounds to the left of the decimal point:
            /// `round(-2, mode)` rounds to a hundred.
            ///
            /// The result is exact wherever the answer is certain. It is for
            /// an exact value, and for a truncated one, which is rounded as
            /// its stored digits and a little more, away from zero: so `~2.5`
            /// rounds to 3 in every half mode. The one case that cannot be
            /// settled is a half mode at the last decimal place, where the
            /// lost digits are all there is to round: the digits are
            /// returned as they are, marked approximate. `round` never
            /// returns a truncated value.
            ///
            /// An approximate value may truly lie on either side of its
            /// digits, so its digits are rounded as they stand and the
            /// result is still approximate.
            ///
            /// Rounding that carries past the top of the range gives an
            /// overflow.
            pub fn round(self, places: i32, mode: $crate::RoundMode) -> $name {
                $name(core_ops::round(&self.0, places as i64, mode))
            }

            /// The value with every digit after `places` decimal places
            /// discarded: `round(places, RoundMode::Towards)`.
            pub fn trunc(self, places: i32) -> $name {
                self.round(places, $crate::RoundMode::Towards)
            }

            /// The largest whole number not greater than the value.
            pub fn floor(self) -> $name {
                self.round(0, $crate::RoundMode::Floor)
            }

            /// The smallest whole number not less than the value.
            pub fn ceil(self) -> $name {
                self.round(0, $crate::RoundMode::Ceiling)
            }

            /// The value rounded to `digits` significant digits using
            /// `mode`: 123.456 to two digits is 120, and 0.05049 to two is
            /// 0.05. It treats marked values, NaN and an overflow exactly as
            /// [`round`](Self::round) does. Zero has no leading digit and is
            /// returned as it is. No digits at all gives NaN.
            ///
            /// Rounding up can carry into a new leading digit, as 9.96 to
            /// two digits gives 10.
            pub fn round_significant(self, digits: u32, mode: $crate::RoundMode) -> $name {
                if digits < 1 {
                    return $name::NAN;
                }
                if self.is_nan() || self.has_overflow() {
                    return self.round(0, mode);
                }
                let Some((top, _)) = core_ops::digit_span(&self.0) else {
                    return self;
                };
                // No value has more digits than the type holds.
                let digits = (digits as i64).min(core_ops::DIGITS);
                $name(core_ops::round(&self.0, digits - 1 - top, mode))
            }

            /// The number of significant digits: those from the leading
            /// digit down to the last decimal place in use. 12.5 has three,
            /// 1200 has four, 0.05 has one, and zero has one. The inexact
            /// marks are not counted. NaN and an overflow give 0.
            pub fn precision(self) -> u32 {
                if self.is_nan() || self.has_overflow() {
                    return 0;
                }
                match core_ops::digit_span(&self.0) {
                    Some((top, scale)) => (top + scale + 1) as u32,
                    None => 1,
                }
            }

            /// The number of decimal places in use: one for 12.5, none for
            /// 1200, two for 0.05. NaN and an overflow give 0.
            pub fn scale(self) -> u32 {
                if self.is_nan() || self.has_overflow() {
                    return 0;
                }
                core_ops::digit_span(&self.0).map_or(0, |(_, scale)| scale as u32)
            }

            /// The multiple of `quantum` nearest to the value under `mode`,
            /// for example a price rounded to a tick size or an amount to a
            /// lot size. The sign of `quantum` is ignored, and a zero
            /// `quantum` gives NaN.
            ///
            /// The result is exact for an exact or truncated value and an
            /// exact quantum, and approximate if the value is approximate or
            /// the quantum is not exact. One case cannot be settled: under a
            /// half mode, when the digits a truncated value lost decide
            /// whether it reaches the half-way point between two multiples.
            /// Its stored digits are then rounded, and the result is
            /// approximate.
            pub fn quantize(self, quantum: $name, mode: $crate::RoundMode) -> $name {
                $name(core_ops::quantize(&self.0, &quantum.0, mode))
            }

            /// The comparison a calculation wants: `None` if either value is
            /// NaN, and otherwise what [`Ord::cmp`] gives.
            pub fn checked_cmp(self, other: $name) -> Option<core::cmp::Ordering> {
                if self.is_nan() || other.is_nan() {
                    return None;
                }
                Some(self.cmp(&other))
            }

            /// The smaller of the two values, or NaN if either is NaN. Of
            /// two values that differ only in their marks, a truncated one
            /// counts as further from zero than an exact one, so the result
            /// does not depend on the order of the operands.
            ///
            /// Which is the smaller is decided on the digits. If either
            /// value is approximate, or an overflow reached through an
            /// inexact value, the other may truly lie on either side of it,
            /// so the result is the one the digits give, marked approximate.
            pub fn min(self, other: $name) -> $name {
                $name($crate::dec::min_max(&self.0, &other.0, false))
            }

            /// The larger of the two values, or NaN if either is NaN, under
            /// the same rules as [`min`](Self::min).
            pub fn max(self, other: $name) -> $name {
                $name($crate::dec::min_max(&self.0, &other.0, true))
            }

            /// -1 if the value is negative, 1 if it is positive, and 0 if it
            /// is zero or NaN.
            pub fn signum(self) -> i32 {
                $crate::dec::signum(&self.0)
            }

            /// Whether the value is zero. It is false for NaN.
            pub fn is_zero(self) -> bool {
                !self.is_nan() && $crate::dec::is_zero_mag(&$crate::dec::mag(&self.0))
            }

            /// Whether the value is less than zero.
            pub fn is_negative(self) -> bool {
                self.signum() < 0
            }

            /// Whether the value is greater than zero.
            pub fn is_positive(self) -> bool {
                self.signum() > 0
            }

            /// Whether the value is certainly a whole number: finite, exact,
            /// and with no fraction. An inexact value has lost digits below
            /// the last decimal place, so it is not one whatever its stored
            /// digits are.
            pub fn is_integer(self) -> bool {
                core_ops::is_integer(&self.0)
            }

            /// Whether the value is not a number.
            pub fn is_nan(self) -> bool {
                self.flags() & $crate::dec::NAN != 0
            }

            /// Whether the value, or one it was computed from, went beyond
            /// the range of the type. The magnitude of an overflow is
            /// unknown; it is stored and written as the largest value the
            /// type holds, after a `<`.
            pub fn has_overflow(self) -> bool {
                self.flags() & ($crate::dec::NAN | $crate::dec::OVER) == $crate::dec::OVER
            }

            /// Whether the value is inexact: at some point in computing it,
            /// digits beyond the last decimal place that were not zero were
            /// dropped. It is written with a leading `~`, or `~~` if it is
            /// approximate. It is also true of an overflow reached through
            /// an inexact value, written `~<`, and false for NaN.
            pub fn has_underflow(self) -> bool {
                self.flags() & ($crate::dec::NAN | $crate::dec::INEXACT) == $crate::dec::INEXACT
            }

            /// Whether the value is its true value cut short at the last
            /// decimal place, and nothing worse: the true value lies
            /// strictly between the stored one and the next one further from
            /// zero. That is what one operation on exact values leaves when
            /// its result does not fit, such as 1 divided by 3. It is
            /// written with one leading `~`.
            pub fn is_truncated(self) -> bool {
                use $crate::dec::{APPROX, INEXACT, NAN, OVER};
                self.flags() & (NAN | OVER | INEXACT | APPROX) == INEXACT
            }

            /// Whether the value was computed from one that was itself
            /// inexact, so that errors may have added up: its digits are
            /// close to the true value, but nothing says how close or on
            /// which side. It is written with a leading `~~`.
            pub fn is_approximate(self) -> bool {
                self.flags() & $crate::dec::APPROX != 0
            }

            /// Whether the value is an ordinary number that is exactly the
            /// result of the calculation that produced it: not NaN, not an
            /// overflow and not inexact.
            pub fn is_exact(self) -> bool {
                use $crate::dec::{INEXACT, NAN, OVER};
                self.flags() & (NAN | OVER | INEXACT) == 0
            }

            /// The value with its inexact mark removed: the stored digits,
            /// taken to be the value. It is how a caller accepts a truncated
            /// or approximate result, having decided that its digits are
            /// good enough. NaN and an overflow are returned as they are.
            pub fn as_exact(self) -> $name {
                $name($crate::dec::as_exact(&self.0))
            }

            /// Gathers items into bands of a fixed width and merges the
            /// items that share a band. It is the aggregation a level-2
            /// price feed needs: many price levels in, one level per band
            /// out, with the quantities added together.
            ///
            /// The band of an item is its price rounded to a multiple of
            /// `step` in the direction `mode` gives, exactly as
            /// [`quantize`](Self::quantize) does: `RoundMode::Floor` puts
            /// 101.27 in the band 101.2 for a step of 0.1, and
            /// `RoundMode::Ceiling` in 101.3. `price` says which field of an
            /// item is its price, by returning a reference to it.
            ///
            /// The first item met in a band is moved to the result with its
            /// price replaced by the band; `merge` is then called once for
            /// every later item in that band, with the band's entry and the
            /// item, to add the item in.
            ///
            /// ```
            #[doc = concat!("use numeric::", $module, "::Numeric;")]
            /// use numeric::RoundMode;
            ///
            /// #[derive(Clone, Copy)]
            /// struct Level {
            ///     price: Numeric,
            ///     qty: Numeric,
            /// }
            ///
            /// let level = |price: &str, qty: i32| Level {
            ///     price: price.parse().unwrap(),
            ///     qty: Numeric::from(qty),
            /// };
            /// let levels = [level("101.27", 5), level("101.21", 2), level("101.19", 1)];
            /// let tick: Numeric = "0.1".parse()?;
            ///
            /// let mut bands = Vec::with_capacity(levels.len());
            /// Numeric::band(
            ///     &mut bands,
            ///     levels,
            ///     tick,
            ///     RoundMode::Floor,
            ///     |level| &mut level.price,
            ///     |band, level| band.qty += level.qty,
            /// );
            ///
            /// assert_eq!(bands.len(), 2);
            /// assert_eq!(bands[0].price.to_string(), "101.2");
            /// assert_eq!(bands[0].qty.to_string(), "7");
            /// assert_eq!(bands[1].price.to_string(), "101.1");
            /// # Ok::<(), numeric::Error>(())
            /// ```
            ///
            /// The bands are appended to `dst`; nothing is allocated when
            /// `dst` has room. Bands already in `dst` are left alone and are
            /// not merged into. [`band_in_place`](Self::band_in_place) bands
            /// a vector without a second one.
            ///
            /// The result is in band order and each band appears once,
            /// whatever order the items are in. The order is ascending if
            /// the second band met is above the first and descending
            /// otherwise, so one side of an order book, sorted either way,
            /// comes out sorted the same way and is banded in a single pass.
            /// Items in no particular order cost a search for each item and
            /// a move for each new band.
            ///
            /// A price that is NaN has the band NaN, and so has every price
            /// when `step` is zero or NaN: such items are gathered in one
            /// band, which sorts below every number, and are not dropped. A
            /// price that has overflowed has the band `quantize` gives it.
            /// That is an overflow of the same sign where rounding cannot
            /// bring the price back into range, as with a step of 0.1 or 1
            /// or any step under `RoundMode::Away`, and such prices gather
            /// in one band for each sign. Otherwise the band is not known,
            /// and the price joins the NaN band.
            ///
            /// A price that is not exact is banded as `quantize` rounds it:
            /// a truncated one as its digits and a little more, an
            /// approximate one on its digits alone. Bands are compared as
            /// numbers, so the inexact marks never separate two prices. A
            /// band carries the most doubtful mark of the prices that were
            /// rounded into it, whatever order they came in: a band with no
            /// mark holds only items that certainly belong to it.
            pub fn band<T>(
                dst: &mut Vec<T>,
                items: impl IntoIterator<Item = T>,
                step: $name,
                mode: $crate::RoundMode,
                price: impl FnMut(&mut T) -> &mut $name,
                merge: impl FnMut(&mut T, &T),
            ) {
                use $crate::dec::band::{Bander, append};
                append(dst, items, Bander::fixed(step, mode), |p| p, price, merge)
            }

            /// [`band`](Self::band) with the bands chosen by a function in
            /// place of a fixed step: `band` returns the band a price
            /// belongs to. It suits bands that are not all the same width,
            /// such as a percentage of a reference price, or a table of
            /// thresholds.
            ///
            /// `band` must return the same band every time it is given the
            /// same price. Two prices are in one band when the values it
            /// returns for them compare equal. It need not keep prices in
            /// order: every price is passed to it. A band carries the most
            /// doubtful mark the function returned for it.
            pub fn band_by<T>(
                dst: &mut Vec<T>,
                items: impl IntoIterator<Item = T>,
                band: impl FnMut($name) -> $name,
                price: impl FnMut(&mut T) -> &mut $name,
                merge: impl FnMut(&mut T, &T),
            ) {
                use $crate::dec::band::{Bander, append};
                append(dst, items, Bander::by($name::ZERO), band, price, merge)
            }

            /// [`band`](Self::band) on a vector in place: `items` is left
            /// holding its bands. Nothing is allocated.
            pub fn band_in_place<T>(
                items: &mut Vec<T>,
                step: $name,
                mode: $crate::RoundMode,
                price: impl FnMut(&mut T) -> &mut $name,
                merge: impl FnMut(&mut T, &T),
            ) {
                use $crate::dec::band::{Bander, in_place};
                in_place(items, Bander::fixed(step, mode), |p| p, price, merge)
            }

            /// [`band_by`](Self::band_by) on a vector in place: `items` is
            /// left holding its bands. Nothing is allocated.
            pub fn band_in_place_by<T>(
                items: &mut Vec<T>,
                band: impl FnMut($name) -> $name,
                price: impl FnMut(&mut T) -> &mut $name,
                merge: impl FnMut(&mut T, &T),
            ) {
                use $crate::dec::band::{Bander, in_place};
                in_place(items, Bander::by($name::ZERO), band, price, merge)
            }

            /// The value with these words, which must be a valid value.
            #[allow(dead_code)]
            #[inline]
            pub(crate) const fn from_words(w: core_ops::Words) -> $name {
                $name(w)
            }

            /// The words of the value.
            #[allow(dead_code)]
            #[inline]
            pub(crate) const fn words(self) -> core_ops::Words {
                self.0
            }

            /// The sign and the whole part as words of eighteen digits, or
            /// `None` for NaN and an overflow.
            #[allow(dead_code)]
            pub(crate) fn whole_words(self) -> Option<(bool, [u64; 4])> {
                core_ops::whole(&self.0)
            }

            /// The value with the given sign and whole part.
            #[allow(dead_code)]
            pub(crate) fn from_whole_words(neg: bool, digits: &[u64], fits: bool) -> $name {
                $name(core_ops::from_whole(neg, digits, fits))
            }

            /// The whole part of the magnitude, if it fits 128 bits.
            fn whole_u128(self) -> Option<(bool, u128)> {
                let (neg, d) = core_ops::whole(&self.0)?;
                let mut m = 0u128;
                for w in d {
                    m = m.checked_mul($crate::dec::R as u128)?.checked_add(w as u128)?;
                }
                Some((neg, m))
            }
        }

        impl $crate::dec::band::Price for $name {
            fn is_exact(self) -> bool {
                $name::is_exact(self)
            }
            fn has_underflow(self) -> bool {
                $name::has_underflow(self)
            }
            fn larger(self, other: $name) -> $name {
                $name::max(self, other)
            }
            fn quantize(self, step: $name, mode: $crate::RoundMode) -> $name {
                $name::quantize(self, step, mode)
            }
            fn add(self, other: $name) -> $name {
                self + other
            }
            fn sub(self, other: $name) -> $name {
                self - other
            }
            fn abs(self) -> $name {
                $name::abs(self)
            }
        }

        impl PartialEq for $name {
            /// Whether the two values compare equal under [`Ord::cmp`]: the
            /// same stored value, whatever their marks.
            #[inline]
            fn eq(&self, other: &$name) -> bool {
                $crate::dec::cmp(&self.0, &other.0) == 0
            }
        }

        impl Eq for $name {}

        impl PartialOrd for $name {
            #[inline]
            fn partial_cmp(&self, other: &$name) -> Option<core::cmp::Ordering> {
                Some(self.cmp(other))
            }
        }

        impl Ord for $name {
            /// A total order, so that values can be sorted and used as keys:
            /// NaN is less than every other value and equal to itself, a
            /// negative overflow is below every other number and a positive
            /// overflow above. Values otherwise compare by their stored
            /// value, whether or not they are exact.
            #[inline]
            fn cmp(&self, other: &$name) -> core::cmp::Ordering {
                $crate::dec::cmp(&self.0, &other.0).cmp(&0)
            }
        }

        impl core::hash::Hash for $name {
            fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
                $crate::dec::hash(&self.0, state)
            }
        }

        impl core::ops::Add for $name {
            type Output = $name;
            /// The sum of exact values is exact. The sum of a truncated
            /// value and an exact one is the true sum, truncated, and any
            /// other sum of values that are not exact is approximate. A sum
            /// beyond the range is an overflow. It never panics.
            #[inline]
            fn add(self, rhs: $name) -> $name {
                $name(core_ops::add(&self.0, &rhs.0))
            }
        }

        impl core::ops::Sub for $name {
            type Output = $name;
            /// The difference, under the same rules as `+`.
            #[inline]
            fn sub(self, rhs: $name) -> $name {
                $name(core_ops::sub(&self.0, &rhs.0))
            }
        }

        impl core::ops::Mul for $name {
            type Output = $name;
            /// The product, cut toward zero at the last decimal place. If a
            /// digit that is not zero is dropped the result is truncated. A
            /// product with a factor that is not exact is approximate,
            /// unless the other factor is exactly one, minus one or zero.
            #[inline]
            fn mul(self, rhs: $name) -> $name {
                $name(core_ops::mul(&self.0, &rhs.0))
            }
        }

        impl core::ops::Div for $name {
            type Output = $name;
            /// The quotient, cut toward zero at the last decimal place. If
            /// the division does not come out exactly the result is
            /// truncated. Dividing by zero gives NaN: it does not panic.
            #[inline]
            fn div(self, rhs: $name) -> $name {
                $name(core_ops::div(&self.0, &rhs.0))
            }
        }

        impl core::ops::Rem for $name {
            type Output = $name;
            /// The remainder of the whole-number division, as
            /// [`div_rem`]($name::div_rem) gives it. Unlike the quotient it
            /// never overflows.
            #[inline]
            fn rem(self, rhs: $name) -> $name {
                $name(core_ops::div_rem(&self.0, &rhs.0).1)
            }
        }

        impl core::ops::Neg for $name {
            type Output = $name;
            /// The negation of zero is zero.
            #[inline]
            fn neg(self) -> $name {
                $name($crate::dec::neg(&self.0))
            }
        }

        $crate::dec::api::decimal_op_forms!($name, Add add AddAssign add_assign);
        $crate::dec::api::decimal_op_forms!($name, Sub sub SubAssign sub_assign);
        $crate::dec::api::decimal_op_forms!($name, Mul mul MulAssign mul_assign);
        $crate::dec::api::decimal_op_forms!($name, Div div DivAssign div_assign);
        $crate::dec::api::decimal_op_forms!($name, Rem rem RemAssign rem_assign);

        impl core::ops::Neg for &$name {
            type Output = $name;
            #[inline]
            fn neg(self) -> $name {
                -*self
            }
        }

        impl core::iter::Sum for $name {
            /// The sum [`sum`]($name::sum) gives: exact, and the same in any
            /// order.
            fn sum<I: Iterator<Item = $name>>(iter: I) -> $name {
                let mut s = core_ops::Summer::new();
                for v in iter {
                    s.add(&v.0);
                }
                $name(s.sum())
            }
        }

        impl<'a> core::iter::Sum<&'a $name> for $name {
            fn sum<I: Iterator<Item = &'a $name>>(iter: I) -> $name {
                iter.copied().sum()
            }
        }

        impl core::iter::Product for $name {
            fn product<I: Iterator<Item = $name>>(iter: I) -> $name {
                iter.fold($name::ONE, |a, b| a * b)
            }
        }

        impl<'a> core::iter::Product<&'a $name> for $name {
            fn product<I: Iterator<Item = &'a $name>>(iter: I) -> $name {
                iter.fold($name::ONE, |a, b| a * *b)
            }
        }

        impl core::str::FromStr for $name {
            type Err = $crate::Error;
            /// Reads what [`from_ascii`]($name::from_ascii) reads.
            fn from_str(s: &str) -> Result<$name, $crate::Error> {
                $name::from_ascii(s.as_bytes())
            }
        }

        impl core::fmt::Display for $name {
            /// The canonical text, which `parse` reads back to the identical
            /// value. Trailing zeros are not written. A truncated value has
            /// a leading `~` and an approximate one `~~`, an overflow is `<`
            /// followed by the largest value the type holds, and NaN is
            /// `NaN`.
            ///
            /// With a precision, as in `{:.2}`, the value is rounded half
            /// away from zero and written with exactly that many decimal
            /// places, without the marks of a finite value. The digits are
            /// exact: they never pass through a float.
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                use $crate::dec::text;
                let mut t = text::Text::new();
                match f.precision() {
                    Some(places) => {
                        let done = core_ops::fixed(&mut t, &self.0, places, f.sign_plus());
                        text::pad(f, &t, done.prefix, done.zeros, done.finite)
                    }
                    None => {
                        let prefix = core_ops::text(&mut t, &self.0, f.sign_plus());
                        let finite = self.flags() & ($crate::dec::NAN | $crate::dec::OVER) == 0;
                        text::pad(f, &t, prefix, 0, finite)
                    }
                }
            }
        }

        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::Display::fmt(self, f)
            }
        }

        impl core::fmt::LowerExp for $name {
            /// The nearest float, in scientific notation.
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::LowerExp::fmt(&self.to_f64(), f)
            }
        }

        impl core::fmt::UpperExp for $name {
            /// The nearest float, in scientific notation.
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::UpperExp::fmt(&self.to_f64(), f)
            }
        }

        $crate::dec::api::decimal_from_int!($name, signed: i8, i16, i32, i64, i128, isize);
        $crate::dec::api::decimal_from_int!($name, unsigned: u8, u16, u32, u64, u128, usize);

        impl From<$crate::I128> for $name {
            /// A value beyond the range gives an overflow.
            fn from(v: $crate::I128) -> $name {
                $name::from(v.get())
            }
        }

        impl From<$crate::U128> for $name {
            /// A value beyond the range gives an overflow.
            fn from(v: $crate::U128) -> $name {
                $name::from(v.get())
            }
        }

        impl From<$crate::I256> for $name {
            /// A value beyond the range gives an overflow.
            fn from(v: $crate::I256) -> $name {
                let m = v.unsigned_abs().0.decimal_words();
                $name(core_ops::from_whole(v.is_negative(), &m, true))
            }
        }

        impl From<$crate::U256> for $name {
            /// A value beyond the range gives an overflow.
            fn from(v: $crate::U256) -> $name {
                let m = v.0.decimal_words();
                $name(core_ops::from_whole(false, &m, true))
            }
        }

        impl TryFrom<$name> for i64 {
            type Error = $crate::Error;
            /// The whole part, cut toward zero. It fails for NaN, an
            /// overflow, and a value outside the range of `i64`.
            fn try_from(v: $name) -> Result<i64, $crate::Error> {
                match core_ops::to_i64(&v.0) {
                    (v, true) => Ok(v),
                    _ => Err($crate::Error::IntegerOutOfRange),
                }
            }
        }

        impl TryFrom<$name> for i128 {
            type Error = $crate::Error;
            /// The whole part, cut toward zero. It fails for NaN, an
            /// overflow, and a value outside the range of `i128`.
            fn try_from(v: $name) -> Result<i128, $crate::Error> {
                let (neg, m) = v.whole_u128().ok_or($crate::Error::IntegerOutOfRange)?;
                if neg {
                    0i128.checked_sub_unsigned(m).ok_or($crate::Error::IntegerOutOfRange)
                } else {
                    i128::try_from(m).map_err(|_| $crate::Error::IntegerOutOfRange)
                }
            }
        }

        impl TryFrom<$name> for u128 {
            type Error = $crate::Error;
            /// The whole part, cut toward zero. It fails for NaN, an
            /// overflow, and a value whose whole part is negative or beyond
            /// the range of `u128`.
            fn try_from(v: $name) -> Result<u128, $crate::Error> {
                match v.whole_u128() {
                    Some((neg, m)) if !neg || m == 0 => Ok(m),
                    _ => Err($crate::Error::IntegerOutOfRange),
                }
            }
        }

        impl TryFrom<$name> for $crate::I128 {
            type Error = $crate::Error;
            /// The whole part, cut toward zero. It fails for NaN, an
            /// overflow, and a value outside the range of the integer.
            fn try_from(v: $name) -> Result<$crate::I128, $crate::Error> {
                i128::try_from(v).map($crate::I128::new)
            }
        }

        impl TryFrom<$name> for $crate::U128 {
            type Error = $crate::Error;
            /// The whole part, cut toward zero. It fails for NaN, an
            /// overflow, and a value whose whole part is negative or beyond
            /// the range of the integer.
            fn try_from(v: $name) -> Result<$crate::U128, $crate::Error> {
                u128::try_from(v).map($crate::U128::new)
            }
        }

        impl TryFrom<$name> for $crate::I256 {
            type Error = $crate::Error;
            /// The whole part, cut toward zero. It fails for NaN, an
            /// overflow, and a value outside the range of the integer.
            fn try_from(v: $name) -> Result<$crate::I256, $crate::Error> {
                let whole = core_ops::whole(&v.0).and_then(|(neg, d)| {
                    let m = $crate::wide::Wide::from_decimal_words(&d)?;
                    $crate::I256::signed(m, neg)
                });
                whole.ok_or($crate::Error::IntegerOutOfRange)
            }
        }

        impl TryFrom<$name> for $crate::U256 {
            type Error = $crate::Error;
            /// The whole part, cut toward zero. It fails for NaN, an
            /// overflow, and a value whose whole part is negative or beyond
            /// the range of the integer.
            fn try_from(v: $name) -> Result<$crate::U256, $crate::Error> {
                match core_ops::whole(&v.0) {
                    Some((neg, d)) => match $crate::wide::Wide::from_decimal_words(&d) {
                        Some(m) if !neg || m.is_zero() => Ok($crate::u256::UInt(m)),
                        _ => Err($crate::Error::IntegerOutOfRange),
                    },
                    None => Err($crate::Error::IntegerOutOfRange),
                }
            }
        }

        impl TryFrom<&[u8]> for $name {
            type Error = $crate::Error;
            /// Reads the binary form, which must be exactly
            #[doc = concat!("[`", stringify!($name), "::BYTES`] long.")]
            fn try_from(bytes: &[u8]) -> Result<$name, $crate::Error> {
                core_ops::from_be_bytes(bytes).map($name)
            }
        }

        impl TryFrom<[u8; core_ops::BYTES]> for $name {
            type Error = $crate::Error;
            fn try_from(bytes: [u8; core_ops::BYTES]) -> Result<$name, $crate::Error> {
                $name::from_be_bytes(bytes)
            }
        }

        impl From<$name> for [u8; core_ops::BYTES] {
            fn from(v: $name) -> [u8; core_ops::BYTES] {
                v.to_be_bytes()
            }
        }
    };
}

/// The forms of a binary operator that follow from the plain one: on
/// references, and assigning.
macro_rules! decimal_op_forms {
    ($name:ident, $op:ident $method:ident $assign:ident $assign_method:ident) => {
        impl core::ops::$op<&$name> for $name {
            type Output = $name;
            #[inline]
            fn $method(self, rhs: &$name) -> $name {
                core::ops::$op::$method(self, *rhs)
            }
        }

        impl core::ops::$op<$name> for &$name {
            type Output = $name;
            #[inline]
            fn $method(self, rhs: $name) -> $name {
                core::ops::$op::$method(*self, rhs)
            }
        }

        impl core::ops::$op<&$name> for &$name {
            type Output = $name;
            #[inline]
            fn $method(self, rhs: &$name) -> $name {
                core::ops::$op::$method(*self, *rhs)
            }
        }

        impl core::ops::$assign for $name {
            #[inline]
            fn $assign_method(&mut self, rhs: $name) {
                *self = core::ops::$op::$method(*self, rhs);
            }
        }

        impl core::ops::$assign<&$name> for $name {
            #[inline]
            fn $assign_method(&mut self, rhs: &$name) {
                *self = core::ops::$op::$method(*self, *rhs);
            }
        }
    };
}

/// `From` a native integer. A value beyond the range gives an overflow.
macro_rules! decimal_from_int {
    ($name:ident, signed: $($from:ty),+) => {
        $(
            impl From<$from> for $name {
                /// A value beyond the range gives an overflow.
                fn from(v: $from) -> $name {
                    let m = $crate::dec::split_u128((v as i128).unsigned_abs());
                    $name(core_ops::from_whole(v < 0, &m, true))
                }
            }
        )+
    };
    ($name:ident, unsigned: $($from:ty),+) => {
        $(
            impl From<$from> for $name {
                /// A value beyond the range gives an overflow.
                fn from(v: $from) -> $name {
                    let m = $crate::dec::split_u128(v as u128);
                    $name(core_ops::from_whole(false, &m, true))
                }
            }
        )+
    };
}

pub(crate) use {decimal_core, decimal_from_int, decimal_op_forms, decimal_type};
