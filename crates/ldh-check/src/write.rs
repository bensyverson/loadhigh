//! Places and writes: what may be assigned (D-LET-REASSIGNED,
//! D-PARAM-READONLY, D-ROM-WRITE, D-PROTOCOL-FIELD-READONLY) and whether a
//! value fits where it goes (D-NARROWING, D-LITERAL-RANGE,
//! W-INEXACT-LITERAL).

use crate::ty::Ty;

/// D-LITERAL-RANGE's ranges, which an `emit`'s literal is held to as well
/// (events.rs). Whether integer literal `x` is a value of `t`; None where
/// `t` is not a number type.
pub(crate) fn holds_int(t: &Ty, x: i64) -> Option<bool> {
    match t {
        Ty::Int(it) => Some(it.holds(x)),
        // An integer too large to count in 256ths fits no fixed-point type.
        _ => holds_fixed(t, x.checked_mul(256).unwrap_or(i64::MAX)),
    }
}

/// Whether a fixed-point value of `num` 256ths is a value of `t`, which is
/// `fx` (8.8 bits) or `px` (16.8 bits); None for any other type.
pub(crate) fn holds_fixed(t: &Ty, num: i64) -> Option<bool> {
    let bits = match t {
        Ty::Fx => 16,
        Ty::Px => 24,
        _ => return None,
    };
    Some(-(1i64 << (bits - 1)) <= num && num < (1i64 << (bits - 1)))
}

/// Number type `t`'s name and greatest value, as D-LITERAL-RANGE writes
/// them.
pub(crate) fn range_words(t: &Ty) -> (String, String) {
    match t {
        Ty::Int(it) => (it.to_string(), it.max().to_string()),
        Ty::Fx => ("fx".into(), "127.996".into()),
        _ => ("px".into(), "32,767.996".into()),
    }
}

/// Fixed-point literal `lit` in 256ths, rounded; `i64::MAX`, which no type
/// holds, for one too large to count in 256ths; None for text that is not
/// a plain decimal, whose value is not judged.
pub(crate) fn fixed_num(lit: &str) -> Option<i64> {
    match fixed_value(lit)? {
        FixedValue::Rounded(v) => Some(v.num),
        FixedValue::Huge => Some(i64::MAX),
    }
}

/// A fixed-point literal in 256ths: the rounded value, the other 256th
/// next to the literal's exact value, and whether the literal is exact.
struct Fixed {
    num: i64,
}

/// What a fixed-point literal's text denotes.
enum FixedValue {
    Rounded(Fixed),
    /// Outside `px`, the widest fixed-point type, so out of range for any.
    Huge,
}

/// A decimal literal, negated by any leading `-` (02 ▸ Literals: negative
/// by unary minus), rounded by ldh-tables, which owns the rule (04 ▸ 6,
/// literals). None for text that is not a plain decimal, such as `-(0.5)`.
fn fixed_value(lit: &str) -> Option<FixedValue> {
    let mut digits = lit.trim();
    let mut negative = false;
    while let Some(rest) = digits.strip_prefix('-') {
        negative = !negative;
        digits = rest.trim_start();
    }
    let text = if negative {
        format!("-{digits}")
    } else {
        digits.to_owned()
    };
    match ldh_tables::fixed_literal(&text, ldh_tables::Scalar::Px) {
        Ok(v) => Some(FixedValue::Rounded(Fixed { num: v.raw })),
        Err(ldh_tables::LiteralError::OutOfRange) => Some(FixedValue::Huge),
        Err(_) => None,
    }
}

/// The integer fixed-point literal `lit` rounds to, half away from zero as
/// `round` rounds (04 §6); None where `lit` is no single literal `px` holds.
pub(crate) fn rounded_integer(lit: &str) -> Option<i64> {
    match fixed_value(lit)? {
        FixedValue::Rounded(v) => {
            let n = (v.num.abs() + 128) / 256;
            Some(if v.num < 0 { -n } else { n })
        }
        FixedValue::Huge => None,
    }
}

/// `n`/256 as an exact decimal.
pub(crate) fn decimal(n: i64) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let n = n.unsigned_abs();
    let (whole, rem) = (n / 256, n % 256);
    if rem == 0 {
        return format!("{sign}{whole}.0");
    }
    let digits = format!("{:08}", rem * 100_000_000 / 256);
    format!("{sign}{whole}.{}", digits.trim_end_matches('0'))
}
