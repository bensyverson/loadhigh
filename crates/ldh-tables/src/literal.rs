//! Fixed-point literals: nearest 1/256, ties away from zero, and whether
//! the literal is exact (04 ▸ 6, literals; W-INEXACT-LITERAL).

use crate::scalar::Scalar;

/// A fixed-point literal's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Literal {
    /// In 256ths.
    pub raw: i64,
    /// False when rounding changed the value: W-INEXACT-LITERAL.
    pub exact: bool,
    /// In 256ths, the other value beside the literal's exact one, which
    /// rounding did not choose (W-INEXACT-LITERAL names it); `raw` when the
    /// literal is exact.
    pub neighbor: i64,
}

/// Why a literal's text has no value in the type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiteralError {
    /// Not an optional `-` followed by decimal digits with at most one `.`.
    Malformed,
    /// The rounded value does not fit the type.
    OutOfRange,
    /// The type is not fixed point.
    NotFixed,
}

/// The value of the decimal `text` in the fixed-point type `ty`. `text` is
/// an optional leading `-`, then digits with at most one `.` (`1.5`, `.25`,
/// `-4`); `_` between digits is ignored.
pub fn fixed_literal(text: &str, ty: Scalar) -> Result<Literal, LiteralError> {
    if !ty.fixed() {
        return Err(LiteralError::NotFixed);
    }
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (int, frac) = match body.split_once('.') {
        Some((i, f)) if !f.is_empty() => (digits(i, true)?, digits(f, false)?),
        Some(_) => return Err(LiteralError::Malformed),
        None => (digits(body, false)?, String::new()),
    };
    let int = int.trim_start_matches('0');
    // Past 30 digits no whole part fits any type, and 10^30 · 256 still
    // fits an i128.
    if int.len() > MAX_DIGITS {
        return Err(LiteralError::OutOfRange);
    }
    let whole = parse(int);
    // Rounding reads the first 30 fraction digits: a tie has at most 9, so
    // a truncated value that is below a tie stays below it, and one at a
    // tie rounds away as the full value does.
    let head = &frac[..frac.len().min(MAX_DIGITS)];
    let scale = 10i128.pow(head.len() as u32);
    let scaled = parse(head) * 256;
    let away = (scaled % scale) * 2 >= scale && !head.is_empty();
    let toward = whole * 256 + scaled / scale;
    let magnitude = toward + i128::from(away);
    let signed = |m: i128| if negative { -m } else { m };
    let raw = signed(magnitude);
    if raw < i128::from(ty.lo()) || raw > i128::from(ty.hi()) {
        return Err(LiteralError::OutOfRange);
    }
    let exact = exact(&frac);
    let other = match (exact, away) {
        (true, _) => magnitude,
        (false, true) => toward,
        (false, false) => toward + 1,
    };
    Ok(Literal {
        raw: raw as i64,
        exact,
        // Within 1/256 of an in-range value, so well inside an i64.
        neighbor: signed(other) as i64,
    })
}

const MAX_DIGITS: usize = 30;

/// The digits of one part of a literal with its `_` separators removed;
/// `_` stands only between two digits. An empty part is allowed only where
/// `may_be_empty` (the whole part of `.25`).
fn digits(part: &str, may_be_empty: bool) -> Result<String, LiteralError> {
    let bytes = part.as_bytes();
    let separated = |i: usize| {
        i > 0
            && i + 1 < bytes.len()
            && bytes[i - 1].is_ascii_digit()
            && bytes[i + 1].is_ascii_digit()
    };
    let well_formed = bytes
        .iter()
        .enumerate()
        .all(|(i, b)| b.is_ascii_digit() || (*b == b'_' && separated(i)));
    if !well_formed || (part.is_empty() && !may_be_empty) {
        return Err(LiteralError::Malformed);
    }
    Ok(part.replace('_', ""))
}

/// The value of at most 30 decimal digits.
fn parse(digits: &str) -> i128 {
    digits.bytes().fold(0, |n, d| n * 10 + i128::from(d - b'0'))
}

/// Whether the fraction digits are a whole number of 256ths: with trailing
/// zeros gone, k digits d are exact iff d · 256 is a multiple of 10^k, which
/// needs 5^k to divide d, and d then ends in an odd digit, so k ≤ 8.
fn exact(frac: &str) -> bool {
    let d = frac.trim_end_matches('0');
    d.len() <= 8 && (parse(d) * 256) % 10i128.pow(d.len() as u32) == 0
}
