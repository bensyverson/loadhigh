//! Operations on constants that are refused at compile time (rulings ▸
//! Fiftieth round 8 and 9, question 343): a division or a remainder by a
//! constant zero (D-DIVIDE-BY-ZERO: the interpreter would stop there and
//! the ROM's routine give all ones, and it is never meant); a constant
//! shift count at or past the left operand's width, `fx` 16 and `px` 24
//! raw bits among them, or negative (D-LITERAL-RANGE: a shift is strict,
//! so such a count leaves no bits, or only the sign); and a left shift of
//! two literals whose exact value is past 64 bits (D-LITERAL-RANGE, as
//! other literal arithmetic is). Each in an operator and in its compound
//! assignment (`x /= 0`, `x <<= 9`). A constant is a literal, literals the
//! checker folds, or a top-level `let` it folds (const_values.rs). A count
//! that is no constant is any unsigned integer (04 §6 ▸ Shifts): one of a
//! signed type is D-TYPE-MISMATCH, as a wait's is (wait_counts.rs).

/// `text` as one line for a remedy, rebuilt from its tokens: comments
/// dropped, and each run of whitespace, line breaks and comments between
/// two tokens one space.
pub(crate) fn one_line(text: &str) -> String {
    let (tokens, _) = ldh_syntax::lex(text);
    let mut out = String::new();
    let mut gap = false;
    for t in tokens {
        if t.kind.is_trivia() {
            gap = true;
            continue;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        out.push_str(&text[t.start..t.end()]);
    }
    out
}
