//! A failure's key: what groups failures as one defect. It must keep one
//! class one key across seeds and programs, and give two rules two keys.
//!
//! A diagnostic's key is its code and its message as 08's catalog writes
//! it, the template's own words kept and each hole filled by what it
//! holds, abstracted:
//!
//! - a hole of program text (an expression, a fix, a literal, the nearest
//!   names: [`PROGRAM_TEXT`]) is `…`;
//! - any other hole (a type, a place, a name) keeps its words, except
//!   that a name the program declares is `<what it is>` (`<var>`,
//!   `<actor>`, `<field>`, `<param>`, `<local>`; [`Names`]), digits are
//!   `N` (`u8` is `uN`), and a parenthesized group is `(…)`.
//!
//! So `expected px in component x of ((72 as i8), 112), found i8 (72 as
//! i8)` is `expected px in component x of (…), found iN (…)`, whatever the
//! program's names. A name the program does not declare keeps its text: a
//! built-in (`Actor`, `push`), or a misspelling, which the mutator never
//! makes (it moves names between places, never invents one), so it comes
//! from a seed and is stable. A message no template of its code matches
//! (a hand-written one) is abstracted whole, as a hole is.

use std::collections::BTreeMap;

use ldh_check::{Def, Symbols};
use ldh_diag::Code;
use ldh_syntax::TokenKind;

use crate::tokens::{TYPES, Toks};

/// The template holes that hold the program's own text, left out of a
/// key: an expression or a part of one, a fix or an example, a literal
/// and its bound, the names a misspelling is near.
pub const PROGRAM_TEXT: &[&str] = &[
    "expr", "a", "b", "fix", "clamp", "call", "example", "nearest", "test", "subject", "action",
    "written", "ignored", "binds", "operand", "arg", "line", "max", "value", "via",
];

/// The words of a hole's value no program name stands for in a key: the
/// English and the position words the checkers write into a place or a
/// reason (`a spawn into …`, `component x of …`, `nothing here expects
/// a type`). A program that declares one (a parameter `a`, a field `x`)
/// keeps the word, so the position reads as every other program's does;
/// a word that names a program's item in a position (`to`, the parameter
/// of `argument to of pan`) is not one.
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

/// What each name the program declares is, for a key.
#[derive(Clone, Debug, Default)]
pub struct Names {
    tags: BTreeMap<String, &'static str>,
}

impl Names {
    /// The names `source` declares, by what `symbols` (its checker's)
    /// says each is: a top-level declaration by its kind, then a field, a
    /// parameter, an enum member, a union variant, a table row, and a
    /// local (`let`, `var` or `for` in a body). A built-in declaration
    /// (one an empty program has, `Dir`) is no name of the program's.
    pub fn of(source: &str, symbols: &Symbols<'_>) -> Self {
        let builtin = Symbols::collect(&[]);
        let toks = Toks::new(source);
        let mut tags = BTreeMap::new();
        let code: Vec<_> = toks
            .all
            .iter()
            .filter(|t| !matches!(t.kind, TokenKind::Whitespace | TokenKind::Comment))
            .collect();
        for (i, t) in code.iter().enumerate() {
            if t.kind != TokenKind::Ident
                || ldh_syntax::is_reserved(t.text)
                || TYPES.contains(&t.text)
                || VOCABULARY.contains(&t.text)
            {
                continue;
            }
            let after_let = i > 0 && matches!(code[i - 1].text, "let" | "var" | "for");
            let tag = def_tag(symbols, &builtin, t.text)
                .or_else(|| member_tag(symbols, t.text))
                .or(after_let.then_some("local"));
            if let Some(tag) = tag {
                // A later `let` of a name the program declares otherwise
                // keeps the declaration's tag.
                tags.entry(t.text.to_owned()).or_insert(tag);
            }
        }
        Names { tags }
    }

    /// `text` abstracted: each parenthesized group `(…)`, each name the
    /// program declares its tag, each run of digits `N`.
    pub fn shape(&self, text: &str) -> String {
        let mut out = String::new();
        let mut word = String::new();
        let flush = |word: &mut String, out: &mut String| {
            if word.is_empty() {
                return;
            }
            match self.tags.get(word.as_str()) {
                Some(tag) => {
                    out.push('<');
                    out.push_str(tag);
                    out.push('>');
                }
                None => out.push_str(&digits_out(word)),
            }
            word.clear();
        };
        for c in groups_out(text).chars() {
            if c.is_alphanumeric() || c == '_' {
                word.push(c);
            } else {
                flush(&mut word, &mut out);
                out.push(c);
            }
        }
        flush(&mut word, &mut out);
        out
    }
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
        Def::Module => "module",
        Def::Imported => "import",
    })
}

fn member_tag(s: &Symbols<'_>, name: &str) -> Option<&'static str> {
    let field = s.records.values().flatten().any(|f| f.name == name)
        || s.protocols.values().flatten().any(|f| f.name == name)
        || s.scenes.values().flatten().any(|f| f.name == name)
        || s.kinds
            .values()
            .any(|k| k.fields.iter().any(|f| f.name == name))
        || s.unions
            .values()
            .flatten()
            .any(|v| v.fields.iter().any(|f| f.name == name));
    if field {
        return Some("field");
    }
    if s.callables
        .values()
        .any(|c| c.params.iter().any(|p| p.name == name))
    {
        return Some("param");
    }
    if s.enums.values().flatten().any(|m| *m == name) {
        return Some("member");
    }
    if s.unions.values().flatten().any(|v| v.name == name) {
        return Some("variant");
    }
    if s.tables.values().any(|t| t.names.contains(&name)) {
        return Some("row");
    }
    None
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

/// One piece of a template: its own text, or a `{name}` hole.
enum Piece<'t> {
    Text(&'t str),
    Hole(&'t str),
}

fn pieces(template: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        if open > 0 {
            out.push(Piece::Text(&rest[..open]));
        }
        out.push(Piece::Hole(&rest[open + 1..open + close]));
        rest = &rest[open + close + 1..];
    }
    if !rest.is_empty() {
        out.push(Piece::Text(rest));
    }
    out
}

/// The holes' values when `text` is `pieces` filled, each hole non-empty
/// and as short as lets the rest match; None when it is not.
fn bind<'s>(pieces: &[Piece<'_>], text: &'s str) -> Option<Vec<&'s str>> {
    match pieces.split_first() {
        None => text.is_empty().then(Vec::new),
        Some((Piece::Text(t), rest)) => bind(rest, text.strip_prefix(t)?),
        Some((Piece::Hole(_), [])) => (!text.is_empty()).then(|| vec![text]),
        Some((Piece::Hole(_), rest)) => {
            let ends: Vec<usize> = match rest.first() {
                Some(Piece::Text(t)) => text.match_indices(t).map(|(i, _)| i).collect(),
                _ => text.char_indices().map(|(i, _)| i).collect(),
            };
            ends.into_iter().filter(|e| *e > 0).find_map(|e| {
                let mut values = bind(rest, &text[e..])?;
                values.insert(0, &text[..e]);
                Some(values)
            })
        }
    }
}

/// `message` keyed by `template`, if it is that template filled.
fn templated(template: &str, message: &str, names: &Names) -> Option<String> {
    let ps = pieces(template);
    let values = bind(&ps, message)?;
    let mut values = values.into_iter();
    let mut out = String::new();
    for p in &ps {
        match p {
            Piece::Text(t) => out.push_str(t),
            Piece::Hole(h) => {
                let v = values.next().unwrap_or("");
                if PROGRAM_TEXT.contains(h) {
                    out.push('…');
                } else {
                    out.push_str(&names.shape(v));
                }
            }
        }
    }
    Some(out)
}

fn templates(code: Code) -> impl Iterator<Item = &'static str> {
    std::iter::once(code.message_template()).chain(code.also_template())
}

/// A diagnostic's class: its code and its message keyed by the first of
/// its code's templates it fills, or abstracted whole.
pub fn message_class(code: Code, message: &str, names: &Names) -> String {
    let body = templates(code)
        .find_map(|t| templated(t, message, names))
        .unwrap_or_else(|| names.shape(message));
    format!("{} {body}", code.name())
}

/// The class of one line of the elaborator's probe: a diagnostic
/// (`CODE [subject] message | remedy`, or a desugarer's `CODE message`),
/// or a defect (`[subject] what: particulars`) by its words before the
/// particulars.
pub fn line_class(line: &str, names: &Names) -> String {
    let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
    let Some(code) = Code::from_name(head) else {
        return defect_class(line, names);
    };
    let Some(after) = rest.strip_prefix('[') else {
        return message_class(code, rest, names);
    };
    // The subject may hold `] ` and the message ` | `: the message is
    // where one of the code's templates matches.
    let starts = after.match_indices("] ").map(|(i, _)| i + 2);
    for s in starts.clone() {
        let region = &after[s..];
        let ends = region
            .match_indices(" | ")
            .map(|(i, _)| i)
            .chain([region.len()]);
        for e in ends {
            let message = &region[..e];
            if let Some(body) = templates(code).find_map(|t| templated(t, message, names)) {
                return format!("{} {body}", code.name());
            }
        }
    }
    let region = starts.map(|s| &after[s..]).next().unwrap_or(after);
    let message = region.split(" | ").next().unwrap_or(region);
    message_class(code, message, names)
}

/// A defect's or other line's words before its particulars (`a cast with
/// no conversion`), its subject in brackets left out.
fn defect_class(line: &str, names: &Names) -> String {
    let what = match line.strip_prefix('[') {
        Some(after) => after.split_once("] ").map_or(after, |(_, w)| w),
        None => line,
    };
    names.shape(what.split(':').next().unwrap_or(what).trim())
}
