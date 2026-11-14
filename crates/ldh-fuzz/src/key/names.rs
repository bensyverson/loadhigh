//! The program's names in a key, and the abstraction of one hole's value
//! ([`super`]).

use std::collections::{BTreeMap, BTreeSet};

use ldh_check::{Def, Symbols};
use ldh_syntax::TokenKind;

use crate::tokens::{TYPES, Toks};

/// The words of a hole's value no program name stands for in a key: the
/// English and the position words the checkers write into a place or a
/// reason (`a spawn into …`, `component x of …`, `nothing here expects
/// a type`). A program that declares one (a parameter `a`, a field `x`)
/// keeps the word, so the position reads as every other program's does;
/// where the message says the word is a name (after a position word, or
/// alone in a name hole) it is one.
const VOCABULARY: &[&str] = &[
    "a",
    "an",
    "the",
    "of",
    "in",
    "at",
    "is",
    "no",
    "with",
    "here",
    "nothing",
    "expects",
    "into",
    "x",
    "y",
    "argument",
    "component",
    "element",
    "condition",
    "operand",
    "count",
    "index",
    "return",
    "field",
    "spawn",
    "array",
    "lines",
    "edition",
    "value",
    "context",
    "types",
    "type",
];

/// The words that say what the name after them is, as the checkers write
/// a place (`argument w of pan`, `var k`, `field hp`, `let T`, `local
/// n`), and that tag. The tag comes from the message, so a name keys
/// alike whatever else the program declares with its spelling, and a
/// built-in's parameter keys as a program's does.
const POSITIONS: &[(&str, &str)] = &[
    ("argument", "param"),
    ("parameter", "param"),
    ("field", "field"),
    ("var", "var"),
    ("let", "let"),
    ("local", "local"),
];

/// The words that follow a position word in prose, not as the name it
/// introduces (`argument of pan`, `a field in …`).
const NOT_AFTER_POSITION: &[&str] = &["of", "in", "at", "is", "no", "with", "into", "the"];

/// What each name the program declares is, for a key.
#[derive(Clone, Debug, Default)]
pub struct Names {
    /// Each top-level declaration by its kind: one namespace, so a
    /// spelling is one of them.
    defs: BTreeMap<String, &'static str>,
    /// Every other name the program declares (a field, a parameter, an
    /// enum member, a union variant, a table row, a local), which one
    /// spelling may be several of.
    members: BTreeSet<String>,
}

/// What a template's hole holds, which says how its value is keyed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hole {
    /// A type: kept whole (`u16`, `u8[4]`), its declared names tagged.
    Type,
    /// A name, of the kind if the hole's name says it: one declared
    /// name alone in it is a name even if it is a word of VOCABULARY.
    Name(Option<&'static str>),
    /// Anything else: a place or a reason.
    Other,
}

impl Names {
    /// The names `source` declares, by what `symbols` (its checker's)
    /// says each is: a top-level declaration by its kind; a field, a
    /// parameter, an enum member, a union variant, a table row, and a
    /// local (`let`, `var` or `for` in a body) as a member. A built-in
    /// declaration (one an empty program has, `Dir`) is no name of the
    /// program's.
    pub fn of(source: &str, symbols: &Symbols<'_>) -> Self {
        let builtin = Symbols::collect(&[]);
        let toks = Toks::new(source);
        let mut names = Names::default();
        let code: Vec<_> = toks
            .all
            .iter()
            .filter(|t| !matches!(t.kind, TokenKind::Whitespace | TokenKind::Comment))
            .collect();
        for (i, t) in code.iter().enumerate() {
            if t.kind != TokenKind::Ident
                || ldh_syntax::is_reserved(t.text)
                || TYPES.contains(&t.text)
            {
                continue;
            }
            if let Some(tag) = def_tag(symbols, &builtin, t.text) {
                names.defs.insert(t.text.to_owned(), tag);
            } else if is_member(symbols, t.text)
                || (i > 0 && matches!(code[i - 1].text, "let" | "var" | "for"))
            {
                names.members.insert(t.text.to_owned());
            }
        }
        names
    }

    /// `text` abstracted as a hole of no particular kind: each
    /// parenthesized group `(…)`, each name the program declares its tag,
    /// each run of digits `N`.
    pub fn shape(&self, text: &str) -> String {
        let mut s = Shaper::new(self);
        s.hole(Hole::Other, text);
        s.out
    }
}

/// A message keyed piece by piece; a position word carries from one piece
/// to the next (`to {to} {what} {field}` filled `… argument` `w of pan`).
pub(crate) struct Shaper<'n> {
    names: &'n Names,
    pub(crate) out: String,
    /// The tag the next word takes, when the last word was a position
    /// word and only spaces follow it.
    position: Option<&'static str>,
}

impl<'n> Shaper<'n> {
    pub(crate) fn new(names: &'n Names) -> Self {
        Shaper {
            names,
            out: String::new(),
            position: None,
        }
    }

    /// The template's own words, kept.
    pub(crate) fn text(&mut self, t: &str) {
        self.words(t, |_, w| w.to_owned());
    }

    /// A hole of program text, left out.
    pub(crate) fn elided(&mut self) {
        self.out.push('…');
        self.position = None;
    }

    /// A hole's value, keyed by what the hole holds.
    pub(crate) fn hole(&mut self, hole: Hole, value: &str) {
        let names = self.names;
        match hole {
            Hole::Type => self.words(value, |_, w| match names.defs.get(w) {
                Some(tag) => format!("<{tag}>"),
                None => w.to_owned(),
            }),
            Hole::Name(kind) if is_name_like(value) => {
                let tag = kind
                    .or(self.position)
                    .or_else(|| names.defs.get(value).copied())
                    .or_else(|| names.members.contains(value).then_some("name"));
                match tag {
                    Some(tag) => self.words(value, |_, _| format!("<{tag}>")),
                    None => self.words(value, |_, w| w.to_owned()),
                }
            }
            Hole::Name(_) | Hole::Other => {
                self.words(&groups_out(value), |position, w| {
                    names.other_word(position, w)
                });
            }
        }
    }

    /// `s` copied with each word replaced by `word(position, w)`, where
    /// `position` is the tag the position word before it gives.
    fn words(&mut self, s: &str, mut word: impl FnMut(Option<&'static str>, &str) -> String) {
        let mut w = String::new();
        let mut flush = |w: &mut String, this: &mut Self| {
            if w.is_empty() {
                return;
            }
            let position = this.position.filter(|_| is_name_like(w));
            this.out.push_str(&word(position, w));
            this.position = if position.is_some() {
                None
            } else {
                POSITIONS.iter().find(|(p, _)| p == w).map(|(_, tag)| *tag)
            };
            w.clear();
        };
        for c in s.chars() {
            if c.is_alphanumeric() || c == '_' {
                w.push(c);
            } else {
                flush(&mut w, self);
                if c != ' ' {
                    self.position = None;
                }
                self.out.push(c);
            }
        }
        flush(&mut w, self);
    }
}

impl Names {
    /// A word of a place or a reason: after a position word, that
    /// position's tag; else a top-level declaration's kind, any other
    /// declared name `<name>` unless it is a word of VOCABULARY, and
    /// anything else its text with digits `N`.
    fn other_word(&self, position: Option<&'static str>, w: &str) -> String {
        if let Some(tag) = position {
            return format!("<{tag}>");
        }
        if let Some(tag) = self.defs.get(w) {
            return format!("<{tag}>");
        }
        if self.members.contains(w) && !VOCABULARY.contains(&w) {
            return "<name>".to_owned();
        }
        digits_out(w)
    }
}

/// Whether `w` is one word that can be a name: an identifier, not a
/// type's, a reserved word, or a word that follows a position word in
/// prose.
fn is_name_like(w: &str) -> bool {
    w.chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
        && w.chars().all(|c| c.is_alphanumeric() || c == '_')
        && !TYPES.contains(&w)
        && !ldh_syntax::is_reserved(w)
        && !NOT_AFTER_POSITION.contains(&w)
}

fn def_tag(symbols: &Symbols<'_>, builtin: &Symbols<'_>, name: &str) -> Option<&'static str> {
    let def = symbols.defs.get(name)?;
    if builtin.defs.contains_key(name) {
        return None;
    }
    Some(match def {
        Def::Var => "var",
        Def::Const => "let",
        Def::Fn => "fn",
        Def::Proc => "proc",
        Def::Task => "task",
        Def::Record => "record",
        Def::Union => "union",
        Def::Enum => "enum",
        Def::Protocol => "protocol",
        Def::Kind => "actor",
        Def::Scene => "scene",
        Def::Pool => "pool",
        Def::Table => "table",
        Def::Asset(_) => "asset",
        Def::Rng => "rng",
        Def::Raster => "raster",
        Def::Event => "event",
        Def::Module => "module",
        Def::Imported => "import",
    })
}

fn is_member(s: &Symbols<'_>, name: &str) -> bool {
    s.records.values().flatten().any(|f| f.name == name)
        || s.protocols.values().flatten().any(|f| f.name == name)
        || s.scenes.values().flatten().any(|f| f.name == name)
        || s.kinds
            .values()
            .any(|k| k.fields.iter().any(|f| f.name == name))
        || s.unions
            .values()
            .flatten()
            .any(|v| v.name == name || v.fields.iter().any(|f| f.name == name))
        || s.callables
            .values()
            .any(|c| c.params.iter().any(|p| p.name == name))
        || s.enums.values().flatten().any(|m| *m == name)
        || s.tables.values().any(|t| t.names.contains(&name))
}

/// `s` with each run of digits `N` (`127.996` is `N.N`).
pub fn digits_out(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            if !out.ends_with('N') {
                out.push('N');
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `s` with each outermost balanced `( … )` written `(…)`; an unbalanced
/// parenthesis is kept.
fn groups_out(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    let mut open_at = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => {
                if depth == 0 {
                    open_at = i;
                }
                depth += 1;
            }
            ')' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    out.push_str("(…)");
                }
            }
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    if depth > 0 {
        // Unbalanced: what followed the open parenthesis, as written.
        out.push_str(&s[open_at..]);
    }
    out
}
