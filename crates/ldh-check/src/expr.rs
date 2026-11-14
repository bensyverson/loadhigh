//! The limits every recursion over an expression shares, and integer
//! literals read by their text. Typing an expression is the elaborator's
//! (core_lang/elab/; the walk over the CST that typed them here was
//! deleted, question 428 (c)).

/// How deep a recursion over expressions goes before giving up (Unknown):
/// half the parser's nesting limit of 512, which keeps a debug build's
/// frames within a 2 MiB thread stack.
pub(crate) const MAX_EXPR_DEPTH: usize = 256;

/// The value of an integer literal: decimal, `0x…` or `0b…`.
pub(crate) fn parse_int(text: &str) -> Option<i64> {
    let t = text.replace('_', "");
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()
    } else if let Some(b) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        i64::from_str_radix(b, 2).ok()
    } else {
        t.parse().ok()
    }
}
