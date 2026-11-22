//! D-OPTIONAL-UNCHECKED's suggestion (diagnostics audit ▸ Part 1): a
//! statement that writes through the optional named at its head, `b.vx =
//! 2`, chains it, `b?.vx = 2`, which skips the write when `b` is none.
//! Added after the two checkers' reports are merged, so it reads the one
//! diagnostic each site keeps, whichever checker made it.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;

/// The assignment operators a chained place may take.
const ASSIGNS: [&str; 10] = ["=", "+=", "-=", "*=", "/=", "%=", "|=", "&=", "+|=", "-|="];

/// Whether `rest`, the text after the optional's name to its line's end,
/// is a field path and then an assignment: `.vx = 2`, `.pos.x += 1`.
fn writes_a_field(rest: &str) -> bool {
    let mut r = rest;
    let mut fields = 0;
    while let Some(after) = r.strip_prefix('.') {
        let n = after
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        if n == 0 || after.as_bytes()[0].is_ascii_digit() {
            return false;
        }
        fields += 1;
        r = &after[n..];
    }
    let r = r.trim_start();
    fields > 0
        && ASSIGNS
            .iter()
            .any(|op| r.strip_prefix(op).is_some_and(|v| !v.starts_with('=')))
}

/// Adds the chaining suggestion to each D-OPTIONAL-UNCHECKED in `diags`
/// whose name heads a one-line statement writing a field through it.
pub(crate) fn suggest(files: &[Parse], diags: &mut [Diagnostic]) {
    for d in diags.iter_mut() {
        if d.code != Code::OptionalUnchecked || !d.suggestions.is_empty() {
            continue;
        }
        let Some(parse) = files.iter().find(|p| p.file_name() == d.primary.file) else {
            continue;
        };
        let src = parse.source();
        let (start, end) = (d.primary.start, d.primary.end);
        let Some(head) = src.get(..start) else {
            continue;
        };
        let from = head.rfind('\n').map_or(0, |i| i + 1);
        let to = src[end..].find('\n').map_or(src.len(), |i| end + i);
        let rest = &src[end..to];
        if !src[from..start].trim().is_empty()
            || rest.contains(['{', '}', ';'])
            || !writes_a_field(rest)
        {
            continue;
        }
        if let Ok(with) = d.clone().with_suggestion(parse.span(end, end), "", "?") {
            *d = with;
        }
    }
}
