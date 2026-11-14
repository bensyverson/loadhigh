//! A program's tokens with the neighbors the mutator asks about.

use ldh_syntax::TokenKind::{self, *};

/// One token and its text.
#[derive(Clone, Copy, Debug)]
pub struct Tok<'a> {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
    pub text: &'a str,
}

/// The tokens of a source, trivia included.
pub struct Toks<'a> {
    pub all: Vec<Tok<'a>>,
}

/// The binary operators of numbers and bits, which one swap stays within.
pub const NUMERIC_OPS: &[(TokenKind, &str)] = &[
    (Plus, "+"),
    (Minus, "-"),
    (Star, "*"),
    (Slash, "/"),
    (Percent, "%"),
    (WrapAdd, "+%"),
    (WrapSub, "-%"),
    (WrapMul, "*%"),
    (SatAdd, "+|"),
    (SatSub, "-|"),
    (Amp, "&"),
    (Pipe, "|"),
    (Caret, "^"),
    (Shl, "<<"),
    (Shr, ">>"),
];

pub const COMPARISONS: &[(TokenKind, &str)] = &[
    (Lt, "<"),
    (Le, "<="),
    (Gt, ">"),
    (Ge, ">="),
    (EqEq, "=="),
    (Neq, "!="),
];

pub const LOGICAL: &[(TokenKind, &str)] = &[(AmpAmp, "&&"), (PipePipe, "||")];

pub const COMPOUND: &[(TokenKind, &str)] = &[
    (PlusEq, "+="),
    (MinusEq, "-="),
    (StarEq, "*="),
    (SlashEq, "/="),
    (PercentEq, "%="),
    (AmpEq, "&="),
    (PipeEq, "|="),
    (CaretEq, "^="),
    (ShlEq, "<<="),
    (ShrEq, ">>="),
    (SatAddEq, "+|="),
    (SatSubEq, "-|="),
    (WrapAddEq, "+%="),
    (WrapSubEq, "-%="),
    (WrapMulEq, "*%="),
];

/// The scalar and vector type names a type swap moves between.
pub const TYPES: &[&str] = &[
    "u8", "i8", "u16", "i16", "u32", "i32", "fx", "px", "bool", "v2", "vel2",
];

/// The words after which a value starts.
const VALUE_WORDS: &[&str] = &["return", "if", "while", "until", "wait", "expect"];

fn in_family(kind: TokenKind, family: &[(TokenKind, &str)]) -> bool {
    family.iter().any(|(k, _)| *k == kind)
}

/// Whether `kind` is a binary operator of any family, `??` included.
pub fn binary(kind: TokenKind) -> bool {
    in_family(kind, NUMERIC_OPS)
        || in_family(kind, COMPARISONS)
        || in_family(kind, LOGICAL)
        || kind == QuestionQuestion
}

pub fn is_number(kind: TokenKind) -> bool {
    matches!(kind, Int | Hex | Bin | Fixed)
}

/// A name a program may give: an identifier that is no reserved word, in
/// lower case (a value's, not a type's).
pub fn value_name(t: &Tok<'_>) -> bool {
    t.kind == Ident
        && !ldh_syntax::is_reserved(t.text)
        && t.text
            .starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
}

/// A type's name: a scalar or vector type, or a capitalized name.
pub fn type_name(t: &Tok<'_>) -> bool {
    t.kind == Ident
        && (TYPES.contains(&t.text) || t.text.starts_with(|c: char| c.is_ascii_uppercase()))
}

impl<'a> Toks<'a> {
    pub fn new(source: &'a str) -> Toks<'a> {
        let (tokens, _) = ldh_syntax::lex(source);
        let all = tokens
            .iter()
            .map(|t| Tok {
                kind: t.kind,
                start: t.start,
                end: t.start + t.len,
                text: &source[t.start..t.start + t.len],
            })
            .collect();
        Toks { all }
    }

    /// The significant token before `i`, newlines skipped.
    pub fn prev(&self, i: usize) -> Option<(usize, Tok<'a>)> {
        (0..i)
            .rev()
            .map(|j| (j, self.all[j]))
            .find(|(_, t)| !t.kind.is_trivia())
    }

    /// The significant token after `i`, newlines skipped.
    pub fn next(&self, i: usize) -> Option<(usize, Tok<'a>)> {
        (i + 1..self.all.len())
            .map(|j| (j, self.all[j]))
            .find(|(_, t)| !t.kind.is_trivia())
    }

    /// The token after `i` on its line: a newline counts, spaces and
    /// comments do not.
    pub fn next_on_line(&self, i: usize) -> Option<Tok<'a>> {
        self.all[i + 1..]
            .iter()
            .copied()
            .find(|t| !matches!(t.kind, Whitespace | Comment))
    }

    /// Whether token `i` is a whole value where an expression stands: a
    /// number or a value's name, after an operator, `=`, `(`, `,`, `[` or
    /// a word that takes a value, and before the end of its expression.
    pub fn atom(&self, i: usize) -> bool {
        let t = self.all[i];
        if !is_number(t.kind) && !value_name(&t) {
            return false;
        }
        let before = match self.prev(i) {
            Some((_, p)) => {
                binary(p.kind)
                    || in_family(p.kind, COMPOUND)
                    || matches!(p.kind, Eq | LParen | Comma | LBrack)
                    || (p.kind == Ident && VALUE_WORDS.contains(&p.text))
            }
            None => false,
        };
        let after = match self.next_on_line(i) {
            None => true,
            Some(n) => {
                binary(n.kind)
                    || matches!(n.kind, Newline | RParen | Comma | RBrack | RBrace | LBrace)
            }
        };
        before && after
    }

    /// Whether the operator at `i` is binary: a value ends before it.
    pub fn after_value(&self, i: usize) -> bool {
        match self.prev(i) {
            Some((_, p)) => {
                is_number(p.kind)
                    || matches!(p.kind, RParen | RBrack)
                    || (p.kind == Ident && (!ldh_syntax::is_reserved(p.text) || p.text == "true"))
            }
            None => false,
        }
    }

    /// Whether a `ring<…>` opens within the few tokens before `i`, so a `<`
    /// or `>` there is a bracket, not a comparison.
    pub fn in_ring_brackets(&self, i: usize) -> bool {
        self.all[i.saturating_sub(12)..i]
            .iter()
            .any(|t| t.kind == Ident && t.text == "ring")
    }

    /// The names declared after `word` (`actor K`, `pool p`), in order,
    /// once each.
    pub fn declared_after(&self, word: &str) -> Vec<&'a str> {
        let mut out: Vec<&str> = Vec::new();
        for (i, t) in self.all.iter().enumerate() {
            if t.kind == Ident
                && t.text == word
                && let Some((_, n)) = self.next(i)
                && n.kind == Ident
                && !ldh_syntax::is_reserved(n.text)
                && !out.contains(&n.text)
            {
                out.push(n.text);
            }
        }
        out
    }
}

/// The text of `kind` in `family`.
pub fn text_of(kind: TokenKind, family: &[(TokenKind, &'static str)]) -> Option<&'static str> {
    family.iter().find(|(k, _)| *k == kind).map(|(_, t)| *t)
}
