//! The one reading of a string's body as written (02 ▸ Literals and NFC):
//! its escapes read, `\" \\ \n \{ \} \u{hex}` each one character and
//! `\g{name}` one glyph of the font by its name, then its characters
//! composed by [`crate::nfc`]. The typed AST holds a text as these glyphs
//! (`ldh_ir::ast::Glyphs`), so D-TEXT-OUTSIDE-MAP's width and what the
//! interpreter draws are the glyphs the font draws (09 ▸ Fonts: a string's
//! length counts glyphs); D-UNKNOWN-DECOMPOSED (strings.rs) and an asset's
//! path (stmt_forms.rs) read escapes through [`escape`] too.

use ldh_ir::ast::{Glyph, Glyphs};

use crate::nfc;

/// One escape, read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Escape<'s> {
    /// A character.
    Char(char),
    /// `\g{name}`: a glyph by its name.
    Named(&'s str),
    /// A code point that is no character (D-LITERAL-RANGE's) or an escape
    /// that does not lex (D-SYNTAX's).
    Bad,
}

/// The escape at the start of `rest`, a backslash first, and its length in
/// bytes.
pub(crate) fn escape(rest: &str) -> (Escape<'_>, usize) {
    let b = rest.as_bytes();
    match b.get(1) {
        Some(b'"') => (Escape::Char('"'), 2),
        Some(b'\\') => (Escape::Char('\\'), 2),
        Some(b'n') => (Escape::Char('\n'), 2),
        Some(b'{') => (Escape::Char('{'), 2),
        Some(b'}') => (Escape::Char('}'), 2),
        Some(k @ (b'u' | b'g')) if b.get(2) == Some(&b'{') => {
            let body = b[3..]
                .iter()
                .position(|c| !(c.is_ascii_alphanumeric() || *c == b'_'))
                .unwrap_or(b.len() - 3);
            let closed = b.get(3 + body) == Some(&b'}');
            let len = 3 + body + usize::from(closed);
            let name = &rest[3..3 + body];
            let read = match k {
                _ if !closed || body == 0 => Escape::Bad,
                b'u' => u32::from_str_radix(name, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .map_or(Escape::Bad, Escape::Char),
                _ if name.as_bytes()[0].is_ascii_digit() => Escape::Bad,
                _ => Escape::Named(name),
            };
            (read, len)
        }
        Some(_) => {
            let width = rest[1..].chars().next().map_or(1, char::len_utf8);
            (Escape::Bad, 1 + width)
        }
        None => (Escape::Bad, 1),
    }
}

/// The glyphs a string's body `written` (its quotes off, no hole in it)
/// shows: each escape read, then composed. An escape that does not read,
/// which the lexer or D-LITERAL-RANGE has refused, stays as written.
pub(crate) fn glyphs(written: &str) -> Glyphs {
    let mut read = Vec::new();
    let mut rest = written;
    while let Some(c) = rest.chars().next() {
        if c != '\\' {
            read.push(Glyph::Char(c));
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let (e, len) = escape(rest);
        match e {
            Escape::Char(c) => read.push(Glyph::Char(c)),
            Escape::Named(name) => read.push(Glyph::Named(name.to_owned())),
            Escape::Bad => read.extend(rest[..len].chars().map(Glyph::Char)),
        }
        rest = &rest[len..];
    }
    let units = read.iter().enumerate().map(|(i, g)| match g {
        Glyph::Char(c) => (Some(*c), i),
        Glyph::Named(_) => (None, i),
    });
    let composed = nfc::compose(units).units;
    Glyphs(
        composed
            .into_iter()
            .map(|(c, i)| c.map_or_else(|| read[i].clone(), Glyph::Char))
            .collect(),
    )
}

/// `s` with its escapes read; an escape with no character of its own (a
/// `\g{name}` glyph) or one that does not read stays as written. Not
/// composed: a path (a test's `screen` file, an asset's `from` file or
/// target sheet) names a file, not text drawn in a font.
pub(crate) fn decoded(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('\\') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let (e, len) = escape(rest);
        match e {
            Escape::Char(c) => out.push(c),
            Escape::Named(_) | Escape::Bad => out.push_str(&rest[..len]),
        }
        rest = &rest[len..];
    }
    out.push_str(rest);
    out
}
