//! The manifest's `title:`, the cartridge header's title (06 ▸ Banking ▸ The
//! header's title; D-TITLE): one string literal of at most
//! [`TITLE_MAX`] characters of printable ASCII, written as written, never
//! cut. The post-pass (decl_items.rs) reports what [`read`] refuses and the
//! elaborator (elab/game_decl.rs) keeps what it gives.

use ldh_diag::{Code, Diagnostic, Span};
use ldh_ir::ast::TITLE_MAX;
use ldh_syntax::ast::Node;
use ldh_syntax::{NodeKind, TokenKind};

use crate::glyphs::{Escape, escape};

/// Why a `title:` value is no title.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// Anything but one string with no hole in it.
    NotAString,
    /// The first character or escape, as written, that is no printable
    /// ASCII character.
    NotPrintable(String),
    /// The characters it holds, more than [`TITLE_MAX`].
    TooLong(usize),
}

/// The title `value` writes.
pub(crate) fn read(value: Node<'_>) -> Result<String, Refused> {
    let string = (value.kind() == NodeKind::Literal)
        .then(|| value.tokens().find(|t| t.kind == TokenKind::String))
        .flatten()
        .ok_or(Refused::NotAString)?;
    let token = string.text(value.source);
    let inner = token.strip_prefix('"').unwrap_or(token);
    let mut rest = inner.strip_suffix('"').unwrap_or(inner);
    let mut title = String::new();
    while let Some(first) = rest.chars().next() {
        let (c, len) = if first == '\\' {
            match escape(rest) {
                (Escape::Char(c), len) => (Some(c), len),
                (Escape::Named(_) | Escape::Bad, len) => (None, len),
            }
        } else {
            (Some(first), first.len_utf8())
        };
        match c.filter(|c| matches!(c, ' '..='~')) {
            Some(c) => title.push(c),
            None if first.is_control() => {
                return Err(Refused::NotPrintable(first.escape_default().to_string()));
            }
            None => return Err(Refused::NotPrintable(rest[..len].to_owned())),
        }
        rest = &rest[len..];
    }
    if title.len() > TITLE_MAX {
        return Err(Refused::TooLong(title.len()));
    }
    Ok(title)
}

/// D-TITLE at `span`, whose text is `written`.
pub(crate) fn diagnostic(span: Span, written: &str, why: &Refused) -> Diagnostic {
    let value = ("value", written);
    match why {
        Refused::TooLong(count) => {
            Diagnostic::from_catalog(Code::Title, span, &[value, ("count", &count.to_string())])
        }
        Refused::NotPrintable(held) => {
            Diagnostic::from_catalog_alternative(Code::Title, 0, span, &[value, ("held", held)])
        }
        Refused::NotAString => Diagnostic::from_catalog_alternative(Code::Title, 1, span, &[value]),
    }
    .expect("08's template, filled with its holes")
}
