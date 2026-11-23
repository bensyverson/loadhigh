//! `ldh help std [<module>]`: the std modules' pages, generated from the
//! embedded sources (07 ▸ Documentation layers, rule 3).
//!
//! Members, signatures and one-line docs are read from each module's parse
//! tree, so they follow std as it changes. Only a module's summary, its
//! prose and its example are written, in `text/std/<name>.md` (one file per
//! module, the title line the summary); the tests check every example.

use ldh_std::Module;
use ldh_syntax::ast::{Item, ItemKind};
use ldh_syntax::{Token, TokenKind};

use crate::page::{Row, StdKind, StdMember, StdModulePage};
use crate::text;

/// The written text of `module`: summary, prose and one example.
fn text_of(module: Module) -> &'static str {
    match module {
        Module::Platformer => include_str!("../text/std/platformer.md"),
        Module::Sound => include_str!("../text/std/sound.md"),
        Module::Sequencer => include_str!("../text/std/sequencer.md"),
        Module::Grid => include_str!("../text/std/grid.md"),
        Module::Racer => include_str!("../text/std/racer.md"),
        Module::Bands => include_str!("../text/std/bands.md"),
        Module::Reg => include_str!("../text/std/reg.md"),
        Module::Shmup => include_str!("../text/std/shmup.md"),
        Module::Framing => include_str!("../text/std/framing.md"),
        Module::Draw => include_str!("../text/std/draw.md"),
        Module::Wipes => include_str!("../text/std/wipes.md"),
        Module::Bigsprite => include_str!("../text/std/bigsprite.md"),
    }
}

/// The module `word` names, read without case: its name (`platformer`,
/// `reg`), its path (`std.platformer`, `std.hw.gb.reg`) or its path less
/// the `std.` (`hw.gb.reg`).
pub(crate) fn module(word: &str) -> Option<Module> {
    let word = word.to_lowercase();
    Module::ALL.into_iter().find(|m| {
        m.name() == word || m.path() == word || m.path().strip_prefix("std.") == Some(&word)
    })
}

/// Every module's name, in the list's order.
pub(crate) fn names() -> Vec<&'static str> {
    Module::ALL.iter().map(|m| m.name()).collect()
}

/// The list of `ldh help std`: the path to type and the summary.
pub(crate) fn rows() -> Vec<Row> {
    Module::ALL
        .iter()
        .map(|&m| Row {
            name: m.path(),
            title: parsed(m).title.expect("a std text has a title"),
        })
        .collect()
}

fn parsed(module: Module) -> text::Parsed {
    text::parse(module.path(), text_of(module))
}

/// The page of one module.
pub(crate) fn page(module: Module) -> StdModulePage {
    let p = parsed(module);
    let mut examples = p.examples.into_iter();
    let example = match (examples.next(), examples.next()) {
        (Some(one), None) => one,
        _ => panic!("{}: a std text has exactly one example", module.path()),
    };
    StdModulePage {
        path: module.path(),
        summary: p.title.expect("a std text has a title"),
        body: p.body,
        members: members(module),
        example,
    }
}

/// The module's declarations in source order, `use` lines left out.
fn members(module: Module) -> Vec<StdMember> {
    let source = module.source();
    let parse = ldh_syntax::parse(module.file(), source);
    let all: Vec<Token> = parse.root().tokens();
    let mut out = Vec::new();
    for item in parse.file().items() {
        let (Some(kind), Some(name)) = (kind_of(&item, source), item.name()) else {
            continue;
        };
        let Some(first) = item.syntax().first_token() else {
            continue;
        };
        out.push(StdMember {
            kind,
            name: name.text.to_owned(),
            signature: signature(&item, kind, source),
            doc: doc(source, &all, first.start),
        });
    }
    out
}

fn kind_of(item: &Item<'_>, source: &str) -> Option<StdKind> {
    Some(match item.kind {
        ItemKind::Use | ItemKind::Game | ItemKind::Shade | ItemKind::Start | ItemKind::Test => {
            return None;
        }
        ItemKind::Enum | ItemKind::Union | ItemKind::Record | ItemKind::Protocol => StdKind::Type,
        ItemKind::Const => StdKind::Const,
        ItemKind::Var => StdKind::Var,
        ItemKind::Fn => StdKind::Fn,
        ItemKind::Proc => StdKind::Proc,
        ItemKind::Task => StdKind::Task,
        ItemKind::Asm => {
            // `asm fn` or `asm proc`: the second word says which.
            let second = item.syntax().significant_tokens().nth(1);
            match second.map(|t| t.text(source)) {
                Some("proc") => StdKind::Proc,
                _ => StdKind::Fn,
            }
        }
        _ => StdKind::Other,
    })
}

/// The longest a constant's value may be and still show in its signature.
const SHORT_VALUE: usize = 40;

/// The declaration as one line: its significant tokens, a space where the
/// source had any gap, cut before the body of a script and before a long
/// value of a constant.
fn signature(item: &Item<'_>, kind: StdKind, source: &str) -> String {
    let tokens: Vec<Token> = item
        .syntax()
        .tokens()
        .into_iter()
        .filter(|t| !t.kind.is_trivia() && t.kind != TokenKind::Semi)
        .collect();
    let mut depth = 0usize;
    let mut cut = tokens.len();
    for (i, t) in tokens.iter().enumerate() {
        match t.kind {
            TokenKind::LParen | TokenKind::LBrack => depth += 1,
            TokenKind::RParen | TokenKind::RBrack => depth = depth.saturating_sub(1),
            TokenKind::LBrace
                if depth == 0 && matches!(kind, StdKind::Fn | StdKind::Proc | StdKind::Task) =>
            {
                cut = i;
                break;
            }
            _ => {}
        }
    }
    let mut text = join(&tokens[..cut], source);
    if matches!(kind, StdKind::Const | StdKind::Var) && text.len() > SHORT_VALUE {
        let eq = tokens[..cut]
            .iter()
            .position(|t| t.kind == TokenKind::Eq)
            .unwrap_or(cut);
        if eq > 0 {
            text = join(&tokens[..eq], source);
        }
    }
    text
}

fn join(tokens: &[Token], source: &str) -> String {
    let mut out = String::new();
    let mut prev_end = None;
    for t in tokens {
        if prev_end.is_some_and(|end| end < t.start) {
            out.push(' ');
        }
        out.push_str(t.text(source));
        prev_end = Some(t.end());
    }
    out
}

/// The doc of the declaration whose first token starts at `start`: the
/// comment trailing its first line, else the first sentence of the comment
/// lines directly above it (never the file's first lines, which describe
/// the file, and never a `// ----` rule).
fn doc(source: &str, all: &[Token], start: usize) -> Option<String> {
    let line_start = source[..start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = source[start..]
        .find('\n')
        .map_or(source.len(), |i| start + i);
    let trailing = all
        .iter()
        .find(|t| t.kind == TokenKind::Comment && t.start >= start && t.start < line_end);
    if let Some(t) = trailing {
        return comment_text(t.text(source));
    }
    let mut lines: Vec<&str> = Vec::new();
    let mut at = line_start;
    while at > 0 {
        let prev_start = source[..at - 1].rfind('\n').map_or(0, |i| i + 1);
        let line = source[prev_start..at - 1].trim();
        if !line.starts_with("//") || line.starts_with("// --") {
            break;
        }
        if prev_start == 0 {
            // The block runs up from the file's first line: it is the
            // file's header, which describes the file, not this member.
            return None;
        }
        lines.push(line);
        at = prev_start;
    }
    lines.reverse();
    let words: Vec<String> = lines.into_iter().filter_map(comment_text).collect();
    let joined = words.join(" ");
    let first = first_sentence(&joined);
    let first = first.trim_end().trim_end_matches('.');
    (!first.is_empty()).then(|| first.to_owned())
}

fn comment_text(comment: &str) -> Option<String> {
    let text = comment.trim_start_matches('/').trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// `text` up to the end of its first sentence: a `. ` that follows no
/// other `.` (an ellipsis, `...`) and ends no abbreviation (`e.g.`,
/// `i.e.`), else all of it.
fn first_sentence(text: &str) -> &str {
    let mut from = 0;
    while let Some(i) = text[from..].find(". ").map(|i| from + i) {
        let before = &text[..i];
        let ellipsis = before.ends_with('.');
        let abbrev = before.ends_with("e.g") || before.ends_with("i.e");
        if !ellipsis && !abbrev {
            return before;
        }
        from = i + 2;
    }
    text
}
