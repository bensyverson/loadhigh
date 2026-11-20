//! A run of tokens as one line of text, spaced by [`crate::space`].

use crate::flat::Tok;
use crate::space::space_between;

/// The tokens' text, one space or none between each two.
pub(crate) fn render(toks: &[Tok]) -> String {
    let mut out = String::new();
    for (i, t) in toks.iter().enumerate() {
        if i > 0 {
            let prev = &toks[i - 1];
            if space_between(prev, t) || !lex_apart(prev, t) {
                out.push(' ');
            }
        }
        out.push_str(t.text);
    }
    out
}

/// Whether `a` written right before `b` still lexes as itself (`- -x`
/// must not become `--x`, nor `a + |b` an operator `+|`). What `b` lexes
/// as depends only on its own text and what follows it, which stays.
fn lex_apart(a: &Tok, b: &Tok) -> bool {
    if a.atomic || b.atomic {
        return true;
    }
    let joined = format!("{}{}", a.text, b.text);
    let (tokens, errors) = ldh_syntax::lex(&joined);
    errors.is_empty()
        && tokens
            .first()
            .is_some_and(|t| t.kind == a.kind && t.len == a.text.len())
}
