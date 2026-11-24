//! A text as it shows (02 ▸ Literals and NFC; 09 ▸ Fonts): its escapes
//! read and its characters composed, one entry a glyph, so every reader of
//! a text's width or its glyphs (the checker's D-TEXT-OUTSIDE-MAP, the
//! interpreter's `text`, `center`, `say`, `menu` and `shown`) counts and
//! draws what the font draws, never the escapes as written.

use std::fmt;

/// One glyph of a text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    /// A character, after its escape is read and its marks are composed.
    Char(char),
    /// `\g{name}`: a glyph of the text's font by its name, which may have
    /// no character.
    Named(String),
}

/// A text's glyphs in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Glyphs(pub Vec<Glyph>);

impl Glyphs {
    /// The glyphs of `s`, every character one glyph: a text that has no
    /// escapes and is already composed.
    pub fn plain(s: &str) -> Glyphs {
        Glyphs(s.chars().map(Glyph::Char).collect())
    }

    /// How many glyphs it shows.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The text written back as a string's body: a quote, a backslash, a
/// newline, a brace and a control character escaped, and a named glyph
/// as `\g{name}`, so it reads back as the same glyphs.
impl fmt::Display for Glyphs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for g in &self.0 {
            match g {
                Glyph::Char(c @ ('"' | '\\' | '{' | '}')) => write!(f, "\\{c}")?,
                Glyph::Char('\n') => f.write_str("\\n")?,
                Glyph::Char(c) if c.is_control() => write!(f, "\\u{{{:X}}}", u32::from(*c))?,
                Glyph::Char(c) => write!(f, "{c}")?,
                Glyph::Named(name) => write!(f, "\\g{{{name}}}")?,
            }
        }
        Ok(())
    }
}
