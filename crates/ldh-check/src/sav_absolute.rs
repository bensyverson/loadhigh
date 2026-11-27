//! D-SAV-ABSOLUTE at a test's `sav "path"` whose path is absolute (rulings ▸
//! Hundred-twenty-eighth round 4, amending 07 Revision 1536): a test that
//! passes on one machine only is no checked-in test. `..` stays allowed, so
//! games can share a fixtures folder. The post-pass (decl_checks.rs) and the
//! elaborator (elab/stmt_forms.rs) report it with the diagnostic made here.

use ldh_diag::{Code, Diagnostic, Span};

/// Whether `path`, a `sav` string's value, names a place by where the
/// machine's root is rather than by this file's folder: a leading `/` or
/// `\` (which holds a Windows `\\server` too) or a drive, a letter and `:`
/// then `/` or `\`. A name with a colon in it, `a:b.sav`, is relative.
pub(crate) fn is_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    matches!(b.first(), Some(b'/' | b'\\'))
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'/' | b'\\'))
}

/// A string token's value: its quotes taken off and its escapes read
/// (review rv62 F4: `"dir\\one.sav"` is the path `dir\one.sav`).
pub(crate) fn value(token: &str) -> String {
    let inner = token.strip_prefix('"').unwrap_or(token);
    crate::glyphs::decoded(inner.strip_suffix('"').unwrap_or(inner))
}

/// The diagnostic for the `sav` string at `span` holding `path`, None
/// where the path is relative.
pub(crate) fn diagnostic(span: Span, path: &str) -> Option<Diagnostic> {
    is_absolute(path).then(|| {
        Diagnostic::from_catalog(Code::SavAbsolute, span, &[("path", path)])
            .expect("08's template, filled with its holes")
    })
}
