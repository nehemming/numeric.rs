//! Text and floats: reading a value, writing one, and the conversions that
//! go through its decimal digits.

use super::{
    APPROX, INEXACT, NAN, NEG, OVER, POW10, R, WORD_DIGITS, finish, flags, from_i64, is_zero_mag,
    mag, nan, overflow, round,
};
use crate::{Error, RoundMode};
use core::fmt;

/// Room for the longest text of any value: every digit of the widest type,
/// the decimal point and the prefix marks.
pub(crate) const MAX_TEXT: usize = 160;

/// Caps the exponent while it is read. Anything this large has long since
/// overflowed or underflowed; the cap only stops the count itself wrapping.
const MAX_EXPONENT: i64 = 100_000_000_000_000_000;

#[inline]
fn is_space(c: u8) -> bool {
    c == b' ' || c.wrapping_sub(b'\t') < 5
}

/// Classifies a character that cannot appear where it was found.
fn char_error(c: u8, in_exponent: bool) -> Error {
    match c {
        b'.' => Error::InvalidDecimalPoint,
        b'e' | b'E' if in_exponent => Error::MultipleExponents,
        b'+' | b'-' if in_exponent => Error::MultipleExponentSigns,
        _ => Error::InvalidCharacter,
    }
}

/// Reads decimal text.
///
/// The accepted form is
///
/// ```text
/// [space] { '~' | '<' | '+' | '-' } digits [ '.' digits ] [ ('e'|'E') ['+'|'-'] digits ] [space]
/// ```
///
/// where each prefix mark may appear once, and `~` twice to mark a value as
/// approximate. At least one digit is required, and the exact text `NaN` is
/// also accepted. Empty input is NaN. Digits beyond the range set the
/// overflow flag; non-zero digits beyond the last decimal place are dropped
/// and set the inexact flag.
///
/// The input is scanned once to check it and find its structure, then the
/// digits are placed directly into words.
pub(crate) fn parse<const N: usize, const F: usize>(s: &[u8]) -> Result<[u64; N], Error> {
    let (mut start, mut end) = (0, s.len());
    while start < end && is_space(s[start]) {
        start += 1;
    }
    while end > start && is_space(s[end - 1]) {
        end -= 1;
    }
    if start == end || &s[start..end] == b"NaN" {
        return Ok(nan());
    }

    // Prefix marks, in any order.
    let mut f = 0u32;
    let mut signed = false;
    let mut i = start;
    while i < end {
        match s[i] {
            // One marks a truncated value and two an approximate one.
            b'~' if f & APPROX != 0 => return Err(Error::MultipleUnderflowSymbols),
            b'~' if f & INEXACT != 0 => f |= APPROX,
            b'~' => f |= INEXACT,
            b'<' if f & OVER != 0 => return Err(Error::MultipleOverflowSymbols),
            b'<' => f |= OVER,
            b'-' if signed => return Err(Error::MultipleMinusSigns),
            b'-' => {
                signed = true;
                f |= NEG;
            }
            b'+' if signed => return Err(Error::MultiplePlusSigns),
            b'+' => signed = true,
            _ => break,
        }
        i += 1;
    }

    // Mantissa.
    let mant_start = i;
    while i < end && s[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i - mant_start;
    let mut digits = int_digits;
    let mut point = false;
    if i < end && s[i] == b'.' {
        point = true;
        i += 1;
        let frac_start = i;
        while i < end && s[i].is_ascii_digit() {
            i += 1;
        }
        digits += i - frac_start;
    }
    let mant_end = i;
    if digits == 0 {
        if point || i == end || s[i] == b'e' || s[i] == b'E' {
            return Err(Error::NoDigitsInInput);
        }
        return Err(char_error(s[i], false));
    }

    // Exponent.
    let mut exp = 0i64;
    let mut in_exp = false;
    if i < end && (s[i] == b'e' || s[i] == b'E') {
        in_exp = true;
        i += 1;
        let mut neg = false;
        if i < end && (s[i] == b'+' || s[i] == b'-') {
            neg = s[i] == b'-';
            i += 1;
        }
        let exp_start = i;
        while i < end && s[i].is_ascii_digit() {
            if exp < MAX_EXPONENT {
                exp = exp * 10 + (s[i] - b'0') as i64;
            }
            i += 1;
        }
        if i == exp_start {
            if i < end {
                return Err(char_error(s[i], true));
            }
            return Err(Error::NoExponentValue);
        }
        if neg {
            exp = -exp;
        }
    }
    if i < end {
        return Err(char_error(s[i], in_exp));
    }

    // Place the digits. pos is the decimal position of the current digit
    // counted from the last decimal place, so pos 0 is the final digit the
    // type holds and anything below it is lost.
    let mut z = [0u64; N];
    let top = (N * WORD_DIGITS) as i64;
    let mut pos = int_digits as i64 - 1 + exp + (F * WORD_DIGITS) as i64;
    let (mut over, mut inexact) = (false, false);
    for &c in &s[mant_start..mant_end] {
        if c == b'.' {
            continue;
        }
        let d = (c - b'0') as u64;
        if pos >= top {
            over |= d != 0;
        } else if pos < 0 {
            inexact |= d != 0;
        } else {
            let p = pos as usize;
            z[N - 1 - p / WORD_DIGITS] += d * POW10[p % WORD_DIGITS];
        }
        pos -= 1;
    }
    if f & OVER != 0 {
        // The digits written after '<' are the largest value of the type
        // that overflowed. If that is a narrower type than this one, the
        // value went beyond its range and may well be inside this one:
        // nothing is known of it here, as when such a value is converted.
        if !over && !inexact && narrower_limit::<N, F>(&z) {
            return Ok(nan());
        }
        return Ok(overflow(f));
    }
    if over {
        return Ok(overflow(f));
    }
    if inexact {
        f |= INEXACT;
    }
    Ok(finish(z, f))
}

/// Whether the magnitude `z` is the largest value of a type with a smaller
/// whole part, which is what the text of that type's overflow holds.
fn narrower_limit<const N: usize, const F: usize>(z: &[u64; N]) -> bool {
    let whole = N - F;
    // Whole and fraction words of the types this one may be read from.
    for (w, fr) in [(1, 1), (1, 2), (2, 2), (2, 4)] {
        if w >= whole || fr > F {
            continue;
        }
        let (start, end) = (whole - w, whole + fr);
        if z[..start].iter().all(|d| *d == 0)
            && z[end..].iter().all(|d| *d == 0)
            && z[start..end].iter().all(|d| *d == R - 1)
        {
            return true;
        }
    }
    false
}

/// The strict reading of text: a plain number the type holds exactly.
/// Everything `parse` reports through a mark is an error here.
pub(crate) fn exact<const N: usize>(z: [u64; N]) -> Result<[u64; N], Error> {
    if flags(&z) & (NAN | OVER | INEXACT) != 0 {
        return Err(Error::NotExact);
    }
    Ok(z)
}

/// Text being built, in a buffer that holds the longest text of any value.
///
/// The text is the bytes from `start` to `n`. Appending writes at `n`. A
/// number is laid out by [`place`], which puts every word at a fixed offset
/// and then sets the two ends: that way each word is one store of a known
/// size, where appending pieces of varying length would be a copy each.
pub(crate) struct Text {
    b: [u8; MAX_TEXT],
    start: usize,
    n: usize,
}

impl Text {
    pub(crate) const fn new() -> Self {
        Text {
            b: [0; MAX_TEXT],
            start: 0,
            n: 0,
        }
    }

    #[inline]
    fn push(&mut self, c: u8) {
        self.b[self.n] = c;
        self.n += 1;
    }

    fn zeros(&mut self, count: usize) {
        self.b[self.n..self.n + count].fill(b'0');
        self.n += count;
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.b[self.start..self.n]
    }

    pub(crate) fn as_str(&self) -> &str {
        // Only ASCII is ever written.
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }
}

impl fmt::Write for Text {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.n + s.len();
        if end > MAX_TEXT {
            return Err(fmt::Error);
        }
        self.b[self.n..end].copy_from_slice(s.as_bytes());
        self.n = end;
        Ok(())
    }
}

/// Every two-digit number from 00 to 99.
const PAIRS: [[u8; 2]; 100] = {
    let mut t = [[0u8; 2]; 100];
    let mut i = 0;
    while i < 100 {
        t[i] = [b'0' + (i / 10) as u8, b'0' + (i % 10) as u8];
        i += 1;
    }
    t
};

/// The eight digits of `v`, which must be below 10^8.
///
/// The number is split in two, four and then eight, all the parts side by
/// side in one word, so that each split is one multiplication however many
/// parts there are. A part is divided by multiplying by a rounded-up
/// reciprocal: `n * 5243 >> 19` is `n / 100` for every `n` below 10^4, and
/// `n * 103 >> 10` is `n / 10` for every `n` below 100. Neither product
/// leaves its part of the word.
#[inline(always)]
fn digits8(v: u32) -> [u8; 8] {
    let v = v as u64;
    // Two numbers of four digits, in the halves of the word.
    let hi = v / 10_000;
    let x = hi | (v - hi * 10_000) << 32;
    // Four of two digits, in its quarters.
    let q = ((x * 5243) >> 19) & 0x0000_007f_0000_007f;
    let x = q | (x - q * 100) << 16;
    // Eight of one digit, in its bytes, the first digit in the lowest.
    let q = ((x * 103) >> 10) & 0x000f_000f_000f_000f;
    let x = q | (x - q * 10) << 8;
    (x | 0x3030_3030_3030_3030).to_le_bytes()
}

/// The eighteen digits of `v`, which must be below 10^18.
#[inline(always)]
fn digits18(v: u64) -> [u8; WORD_DIGITS] {
    // Two digits, then two runs of eight.
    let top = v / 10_000_000_000_000_000;
    let rest = v - top * 10_000_000_000_000_000;
    let hi = rest / 100_000_000;
    let lo = rest - hi * 100_000_000;
    let mut d = [0u8; WORD_DIGITS];
    d[..2].copy_from_slice(&PAIRS[top as usize % 100]);
    d[2..10].copy_from_slice(&digits8(hi as u32));
    d[10..].copy_from_slice(&digits8(lo as u32));
    d
}

/// Room kept before the digits for the marks and the sign.
const LEAD: usize = 8;

/// The digits of a word as one number, for counting zeros at either end.
#[inline(always)]
fn zero_mask(d: &[u8; WORD_DIGITS], from: usize) -> u128 {
    let mut b = [0u8; 16];
    b.copy_from_slice(&d[from..from + 16]);
    u128::from_be_bytes(b) ^ 0x3030_3030_3030_3030_3030_3030_3030_3030
}

/// The number of zeros at the start of the digits, at most seventeen.
#[inline(always)]
fn leading_zeros(d: &[u8; WORD_DIGITS]) -> usize {
    let x = zero_mask(d, 0);
    if x != 0 {
        x.leading_zeros() as usize / 8
    } else {
        16 + (d[16] == b'0') as usize
    }
}

/// The number of zeros at the end of the digits, which must not all be zero.
#[inline(always)]
fn trailing_zeros(d: &[u8; WORD_DIGITS]) -> usize {
    let x = zero_mask(d, 2);
    if x != 0 {
        x.trailing_zeros() as usize / 8
    } else {
        16 + (d[1] == b'0') as usize
    }
}

/// Lays out `prefix` and the magnitude `m` in `t`, which must be empty.
/// With no `places` the fraction is written with its trailing zeros removed,
/// and left out when it is zero. Otherwise exactly that many decimal digits
/// are written, cut short: the caller rounds first, and asks for no more
/// than the type holds.
#[inline]
#[allow(clippy::needless_range_loop)] // the index is also where the word goes
fn place<const N: usize, const F: usize>(
    t: &mut Text,
    prefix: &[u8],
    m: &[u64; N],
    places: Option<usize>,
) {
    let whole = N - F;

    // Whole part: the first non-zero word without its leading zeros, then
    // every later word in full. A zero whole part is a single "0".
    let mut i = 0;
    while i < whole - 1 && m[i] == 0 {
        i += 1;
    }
    let first = digits18(m[i]);
    let at = LEAD + WORD_DIGITS * i;
    t.b[at..at + WORD_DIGITS].copy_from_slice(&first);
    for k in i + 1..whole {
        let at = LEAD + WORD_DIGITS * k;
        t.b[at..at + WORD_DIGITS].copy_from_slice(&digits18(m[k]));
    }
    let start = at + leading_zeros(&first) - prefix.len();
    for (j, &c) in prefix.iter().enumerate() {
        t.b[start + j] = c;
    }
    t.start = start;

    let point = LEAD + WORD_DIGITS * whole;
    t.n = point;
    let frac = point + 1;
    match places {
        None => {
            // Every word up to the last non-zero one, less its trailing
            // zeros.
            let mut last = N - 1;
            while last >= whole && m[last] == 0 {
                last -= 1;
            }
            if last < whole {
                return;
            }
            t.b[point] = b'.';
            let mut d = [0u8; WORD_DIGITS];
            for k in whole..=last {
                d = digits18(m[k]);
                let at = frac + WORD_DIGITS * (k - whole);
                t.b[at..at + WORD_DIGITS].copy_from_slice(&d);
            }
            t.n = frac + WORD_DIGITS * (last + 1 - whole) - trailing_zeros(&d);
        }
        Some(0) => {}
        Some(places) => {
            t.b[point] = b'.';
            for k in whole..whole + places.div_ceil(WORD_DIGITS) {
                let at = frac + WORD_DIGITS * (k - whole);
                t.b[at..at + WORD_DIGITS].copy_from_slice(&digits18(m[k]));
            }
            t.n = frac + places;
        }
    }
}

/// The prefix marks of a value with flags `f`, with a plus sign if `plus`
/// asks for one and the value is finite and not negative.
#[inline]
fn prefix(f: u32, plus: bool) -> ([u8; 5], usize) {
    let mut p = [0u8; 5];
    let mut n = 0;
    if f & INEXACT != 0 {
        p[n] = b'~';
        n += 1;
    }
    if f & APPROX != 0 {
        p[n] = b'~';
        n += 1;
    }
    if f & NEG != 0 {
        p[n] = b'-';
        n += 1;
    }
    if f & OVER != 0 {
        p[n] = b'<';
        n += 1;
    }
    if plus && f & (NEG | OVER) == 0 {
        p[n] = b'+';
        n += 1;
    }
    (p, n)
}

/// The canonical text of `x`: `~` for a truncated value and `~~` for an
/// approximate one, `-` for a negative one, `<` for an overflow, then the
/// digits; or `NaN`. It returns the length of the prefix, the marks and the
/// sign, which is where padding with zeros goes. `plus` asks for a plus sign
/// on a finite value that is not negative. `t` must be empty.
pub(crate) fn text<const N: usize, const F: usize>(
    t: &mut Text,
    x: &[u64; N],
    plus: bool,
) -> usize {
    let f = flags(x);
    if f & NAN != 0 {
        for &c in b"NaN" {
            t.push(c);
        }
        return 0;
    }
    let (p, n) = prefix(f, plus);
    place::<N, F>(t, &p[..n], &mag(x), None);
    n
}

/// What `fixed` wrote.
pub(crate) struct Fixed {
    /// The length of the sign, which is where padding with zeros goes.
    pub prefix: usize,
    /// Zeros still to be written after the text, for places beyond those the
    /// type holds.
    pub zeros: usize,
    /// The text is a number, and not NaN or an overflow.
    pub finite: bool,
}

/// The text of `x` rounded half away from zero to `places` decimal places
/// and written with exactly that many. The inexact marks of a finite value
/// are not written, and a result that is all zeros has no minus sign. A
/// value that rounds up past the range is written as the limit of the range,
/// a one followed by zeros. NaN and an overflow are written as `text` writes
/// them. `plus` asks for a plus sign on a value that is not negative.
pub(crate) fn fixed<const N: usize, const F: usize>(
    t: &mut Text,
    x: &[u64; N],
    places: usize,
    plus: bool,
) -> Fixed {
    let frac_digits = F * WORD_DIGITS;
    let held = places.min(frac_digits);
    let r = round::<N, F>(x, held as i64, RoundMode::HalfUp);
    let f = flags(&r);
    if f & NAN != 0 || (f & OVER != 0 && flags(x) & OVER != 0) {
        text::<N, F>(t, &r, false);
        return Fixed {
            prefix: 0,
            zeros: 0,
            finite: false,
        };
    }
    let m = mag(&r);
    // A zero is shown without a sign, whatever it keeps.
    let sign: &[u8] = if f & NEG != 0 && (f & OVER != 0 || !is_zero_mag(&m)) {
        b"-"
    } else if plus {
        b"+"
    } else {
        b""
    };
    if f & OVER != 0 {
        // A finite value just below the limit of the range rounds up to the
        // limit itself, which the type cannot hold but the text can.
        for &c in sign {
            t.push(c);
        }
        t.push(b'1');
        t.zeros((N - F) * WORD_DIGITS);
        if held > 0 {
            t.push(b'.');
            t.zeros(held);
        }
    } else {
        place::<N, F>(t, sign, &m, Some(held));
    }
    Fixed {
        prefix: sign.len(),
        zeros: places - held,
        finite: true,
    }
}

/// The float nearest to `x`. NaN gives NaN and an overflow an infinity of
/// the same sign.
pub(crate) fn to_f64<const N: usize, const F: usize>(x: &[u64; N]) -> f64 {
    let f = flags(x);
    if f & NAN != 0 {
        return f64::NAN;
    }
    if f & OVER != 0 {
        return if f & NEG != 0 {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let m = mag(x);
    let sign = if f & NEG != 0 { -1.0 } else { 1.0 };

    // A whole number below 2^53 is a float exactly.
    let whole = N - F;
    if m[..whole - 1].iter().all(|w| *w == 0)
        && m[whole..].iter().all(|w| *w == 0)
        && m[whole - 1] < 1 << 53
    {
        return sign * m[whole - 1] as f64;
    }

    // Otherwise every digit goes to the standard parser, which rounds
    // correctly.
    let mut t = Text::new();
    place::<N, F>(&mut t, b"", &m, None);
    sign * t.as_str().parse::<f64>().unwrap_or(f64::NAN)
}

/// The shortest decimal that reads back as `v`, which is the number a person
/// would write for that float: 0.1 gives 0.1, not its binary expansion. A
/// NaN float gives NaN and the infinities an overflow. A float with digits
/// past the last decimal place is cut short there and marked so.
pub(crate) fn from_f64<const N: usize, const F: usize>(v: f64) -> [u64; N] {
    if v.is_nan() {
        return nan();
    }
    if v.is_infinite() {
        return overflow(if v < 0.0 { NEG } else { 0 });
    }
    let a = v.abs();
    if a < 9_007_199_254_740_992.0 && a == a.trunc() {
        // A whole number below 2^53 is held exactly by a float and is its
        // own shortest decimal.
        return from_i64::<N, F>(v as i64);
    }
    let mut t = Text::new();
    if fmt::write(&mut t, format_args!("{v:e}")).is_err() {
        return nan();
    }
    ties_to_even(&mut t, a);
    parse::<N, F>(t.as_bytes()).unwrap_or(nan())
}

/// Settles a tie between two shortest decimals the way the Go module does.
///
/// `t` holds the shortest decimal that reads back as the float `a`, in
/// exponent form. Where two decimals of that length are equally near, the
/// standard formatter takes the upper and Go's takes the one whose last
/// digit is even. The two are a tie only if `a` lies exactly half way
/// between them, which is to say its exact decimal expansion is the lower
/// one followed by a single 5. If so, and the upper one is odd, this writes
/// the lower in its place.
fn ties_to_even(t: &mut Text, a: f64) {
    let (start, end) = (t.start, t.n);
    let Some(e) = t.b[start..end].iter().position(|&c| c == b'e') else {
        return;
    };
    let last = start + e - 1;
    if !t.b[last].is_ascii_digit() || (t.b[last] - b'0') & 1 == 0 {
        return;
    }
    let (mut upper, mut digits) = (0u64, 0i32);
    for &c in &t.b[start..start + e] {
        if c.is_ascii_digit() {
            upper = upper * 10 + (c - b'0') as u64;
            digits += 1;
        }
    }
    let Ok(Ok(exp)) = core::str::from_utf8(&t.b[start + e + 1..end]).map(str::parse::<i32>) else {
        return;
    };
    // The decimal places of the half-way point: one more than the text has.
    let places = digits - exp;
    // The float is an odd number over a power of two, which as a decimal
    // has as many places as that power.
    let bits = a.to_bits();
    let (frac, biased) = (bits & ((1 << 52) - 1), (bits >> 52 & 0x7ff) as i32);
    let (mut m, mut pow) = if biased == 0 {
        (frac, 1074)
    } else {
        (frac | 1 << 52, 1075 - biased)
    };
    let zeros = m.trailing_zeros() as i32;
    m >>= zeros;
    pow -= zeros;
    if pow != places || !(1..=25).contains(&pow) {
        return;
    }
    // odd / 2^pow = odd * 5^pow / 10^pow.
    if m as u128 * 5u128.pow(pow as u32) == upper as u128 * 10 - 5 {
        t.b[last] -= 1;
    }
}

/// The number of significant digits in the shortest decimal that reads back
/// as the finite float `v`. A float carries 15 digits exactly: a decimal of
/// that many or fewer survives being stored in one.
#[cfg(feature = "serde")]
pub(crate) fn float_digits(v: f64) -> usize {
    let mut t = Text::new();
    if fmt::write(&mut t, format_args!("{v:e}")).is_err() {
        return usize::MAX;
    }
    let mantissa = t.as_bytes().split(|&c| c == b'e').next().unwrap_or(&[]);
    mantissa.iter().filter(|c| c.is_ascii_digit()).count()
}

fn write_zeros(f: &mut fmt::Formatter<'_>, mut count: usize) -> fmt::Result {
    const ZEROS: &str = "00000000000000000000000000000000";
    while count > 0 {
        let n = count.min(ZEROS.len());
        f.write_str(&ZEROS[..n])?;
        count -= n;
    }
    Ok(())
}

/// Writes the text in `t`, then `zeros` zeros, padded to the width the
/// formatter asks for. The zero flag pads a number with zeros after its
/// `prefix`, the marks and the sign; anything else is padded with the fill
/// character, to the right unless the formatter says otherwise.
pub(crate) fn pad(
    f: &mut fmt::Formatter<'_>,
    t: &Text,
    prefix: usize,
    zeros: usize,
    numeric: bool,
) -> fmt::Result {
    use fmt::Write;
    let s = t.as_str();
    let len = s.len() + zeros;
    let width = f.width().unwrap_or(0);
    if width <= len {
        f.write_str(s)?;
        return write_zeros(f, zeros);
    }
    let padding = width - len;
    if numeric && f.sign_aware_zero_pad() {
        f.write_str(&s[..prefix])?;
        write_zeros(f, padding)?;
        f.write_str(&s[prefix..])?;
        return write_zeros(f, zeros);
    }
    let (before, after) = match f.align() {
        Some(fmt::Alignment::Left) => (0, padding),
        Some(fmt::Alignment::Center) => (padding / 2, padding - padding / 2),
        _ => (padding, 0),
    };
    let fill = f.fill();
    for _ in 0..before {
        f.write_char(fill)?;
    }
    f.write_str(s)?;
    write_zeros(f, zeros)?;
    for _ in 0..after {
        f.write_char(fill)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_digits_of_every_kind() {
        let mut v = 0u32;
        while v < 100_000_000 {
            assert_eq!(&digits8(v), format!("{v:08}").as_bytes());
            // Every number near a boundary, and a scattering between.
            v += if v % 10_000 < 120 || v % 10_000 > 9_880 {
                1
            } else {
                97
            };
        }
        for v in [0, 9, 10, 99, 100, 9_999, 10_000, 99_999_999] {
            assert_eq!(&digits8(v), format!("{v:08}").as_bytes());
        }
    }

    #[test]
    fn eighteen_digits() {
        let mut v = 1u64;
        for _ in 0..2000 {
            v = v
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let w = v % R;
            assert_eq!(&digits18(w), format!("{w:018}").as_bytes());
        }
        for w in [
            0,
            1,
            R - 1,
            10u64.pow(16),
            10u64.pow(16) - 1,
            10u64.pow(8),
            10u64.pow(8) - 1,
        ] {
            assert_eq!(&digits18(w), format!("{w:018}").as_bytes());
        }
    }
}
