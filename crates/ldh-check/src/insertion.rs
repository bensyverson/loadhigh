//! Where a suggestion inserts a statement into a block, as the first or
//! the last of its statements, laid out as the block already is: on a
//! line of its own at the body's indent where the block spans lines, and
//! joined by `;` where it sits on one line; and the bytes deleting a
//! statement or declaration takes. Public for ldh-lint's suggestions.

use ldh_diag::Diagnostic;
use ldh_syntax::Parse;

/// Where the line holding byte `at` of `src` starts.
fn line_start(src: &str, at: usize) -> usize {
    src[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// The spaces and tabs that start the line holding byte `at`.
fn indent_of(src: &str, at: usize) -> &str {
    let line = &src[line_start(src, at)..];
    let n = line.len() - line.trim_start_matches([' ', '\t']).len();
    &line[..n]
}

/// The line ending `src` uses: `\r\n` where it holds one, else `\n`.
fn eol_of(src: &str) -> &'static str {
    if src.contains("\r\n") { "\r\n" } else { "\n" }
}

/// Whether `s` holds only blanks.
fn blank(s: &str) -> bool {
    s.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r'))
}

/// The indent of the block's statements: that of the first line after
/// the `{` at `open` that holds text before the `}` at `close`, else the
/// brace line's indent and two spaces more.
fn body_indent(src: &str, open: usize, close: usize) -> String {
    let inner = &src[open + 1..line_start(src, close)];
    inner
        .split('\n')
        .skip(1)
        .find(|l| !blank(l))
        .map(|l| {
            let n = l.len() - l.trim_start_matches([' ', '\t']).len();
            l[..n].to_owned()
        })
        .unwrap_or_else(|| format!("{}  ", indent_of(src, close)))
}

/// The insertion `(at, text)` that makes `stmt` the last statement of the
/// block whose `{` is byte `open` and `}` byte `close` of `src`.
pub fn append(src: &str, open: usize, close: usize, stmt: &str) -> (usize, String) {
    let from = line_start(src, close);
    if from > open && blank(&src[from..close]) {
        return (
            from,
            format!("{}{stmt}{}", body_indent(src, open, close), eol_of(src)),
        );
    }
    let before = src[open + 1..close].trim_end_matches([' ', '\t']);
    let end = open + 1 + before.len();
    if blank(before) {
        let pad = if src[open + 1..close].is_empty() {
            " "
        } else {
            ""
        };
        (close, format!("{pad}{stmt} "))
    } else {
        (end, format!("; {stmt}"))
    }
}

/// The insertion `(at, text)` that makes `stmt` the first statement of
/// the block whose `{` is byte `open` and `}` byte `close` of `src`.
pub fn prepend(src: &str, open: usize, close: usize, stmt: &str) -> (usize, String) {
    let eol = src[open..].find('\n').map_or(src.len(), |i| open + i);
    let rest = &src[open + 1..eol.min(close)];
    if eol < close && (blank(rest) || rest.trim_start().starts_with("//")) {
        return (
            eol + 1,
            format!("{}{stmt}{}", body_indent(src, open, close), eol_of(src)),
        );
    }
    if src[open + 1..close].is_empty() {
        (open + 1, format!(" {stmt} "))
    } else if blank(&src[open + 1..close]) {
        (open + 1, format!(" {stmt}"))
    } else {
        (open + 1, format!(" {stmt};"))
    }
}

/// The bytes deleting `start..end` of `src` takes: its whole lines where
/// nothing else shares them (deletion.rs ▸ range).
pub fn removal(src: &str, start: usize, end: usize) -> (usize, usize) {
    crate::deletion::range(src, start, end)
}

/// The lines `(start, end)` of `src` stand on, their last newline too, and
/// the comment lines directly above them, which are theirs: where nothing
/// but blanks or a trailing comment shares those lines, the bytes moving
/// the declaration there takes; None where something else does.
pub(crate) fn own_lines(src: &str, (start, end): (usize, usize)) -> Option<(usize, usize)> {
    let from = line_start(src, start);
    let to = src[end..].find('\n').map_or(src.len(), |i| end + i);
    let after = src[end..to].trim_start_matches([' ', '\t', '\r']);
    if !blank(&src[from..start]) || !(after.is_empty() || after.starts_with("//")) {
        return None;
    }
    let mut at = from;
    while at > 0 {
        let above = line_start(src, at - 1);
        if !src[above..at].trim_start().starts_with("//") {
            break;
        }
        at = above;
    }
    Some((at, (to + 1).min(src.len())))
}

/// Whether a bare `return` at byte `at` of `parse` leaves its body: the
/// item holding it is no test and nothing in it before `at` declares a
/// result (`->`), so no callable around `at` wants a value. Conservative:
/// an actor with a proc of a result before `at` answers no.
pub(crate) fn bare_return_leaves(parse: &Parse, at: usize) -> bool {
    parse.file().items().any(|item| {
        let (start, end) = ldh_syntax::ast::Node::new(item.syntax(), item.source_text()).range();
        (start..end).contains(&at)
            && item.item_words().first().map(|w| w.text) != Some("test")
            && !parse.source()[start..at].contains("->")
    })
}

/// The statement on the line holding byte `at` of `src`, as `(start, end)`
/// without its indent, where wrapping it in a block keeps its meaning but
/// for the test: the line holds one whole statement (no brace, `;` or
/// comment, its parentheses and brackets balanced, not ending in an
/// operator or a comma), it binds no name (`let`, `var`), and the line
/// before it ends a statement or opens a block.
pub(crate) fn wrappable_line(src: &str, at: usize) -> Option<(usize, usize)> {
    let from = src[..at].rfind('\n').map_or(0, |i| i + 1);
    let to = src[at..].find('\n').map_or(src.len(), |i| at + i);
    let line = &src[from..to];
    let text = line.trim();
    let start = from + (line.len() - line.trim_start().len());
    let end = start + text.len();
    let depth = |open: char, close: char| {
        text.chars().filter(|&c| c == open).count() == text.chars().filter(|&c| c == close).count()
    };
    let opens = [
        "let ", "var ", "return", "break", "continue", "goto ", "kill",
    ];
    if text.is_empty()
        || text.contains(['{', '}', ';'])
        || text.contains("//")
        || !depth('(', ')')
        || !depth('[', ']')
        || opens.iter().any(|w| text.starts_with(w))
        || text.ends_with(|c: char| ",+-*/%&|^<>=.!".contains(c))
    {
        return None;
    }
    let before = src[..from].trim_end();
    if is_field_line(text) {
        return None;
    }
    let ends = before.is_empty()
        || before.ends_with(|c: char| c.is_alphanumeric() || "_)]\"{}".contains(c));
    ends.then_some((start, end))
}

/// Whether `text` reads as a field declaration, `NAME: TYPE …`, which is
/// no statement to wrap.
fn is_field_line(text: &str) -> bool {
    let n = text
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count();
    n > 0 && text[n..].trim_start().starts_with(':')
}

/// `d` with the suggestion that wraps the statement on the line holding
/// byte `at` of `parse` in `if TEST { … }`, where [`wrappable_line`] finds
/// one.
pub(crate) fn wrapped(d: Diagnostic, parse: &Parse, at: usize, test: &str) -> Diagnostic {
    let Some((from, to)) = wrappable_line(parse.source(), at) else {
        return d;
    };
    let old = &parse.source()[from..to];
    d.clone()
        .with_suggestion(parse.span(from, to), old, format!("if {test} {{ {old} }}"))
        .unwrap_or(d)
}

/// `d` with the suggestion that writes the statement on the line holding
/// byte `at` of `parse` inside `HEAD { … }` (`cut`, `if has_save(0)`),
/// where [`wrappable_line`] finds one. Public for ldh-lint's suggestions.
pub fn enclosed(d: Diagnostic, parse: &Parse, at: usize, head: &str) -> Diagnostic {
    let Some((from, to)) = wrappable_line(parse.source(), at) else {
        return d;
    };
    let old = &parse.source()[from..to];
    d.clone()
        .with_suggestion(parse.span(from, to), old, format!("{head} {{ {old} }}"))
        .unwrap_or(d)
}

/// `d` with the suggestion that makes `line` the first of the block whose
/// `{` is byte `open` and `}` byte `close` of `parse` ([`prepend`]).
pub(crate) fn prepended(
    d: Diagnostic,
    parse: &Parse,
    open: usize,
    close: usize,
    line: &str,
) -> Diagnostic {
    let (at, text) = prepend(parse.source(), open, close, line);
    d.clone()
        .with_suggestion(parse.span(at, at), "", text)
        .unwrap_or(d)
}

/// `d` with the suggestion that makes `line` the first of `item`'s body:
/// the block from the first `{` after byte `after` to the item's end.
pub(crate) fn first_in_body(
    d: Diagnostic,
    parse: &Parse,
    item: &ldh_syntax::ast::Item<'_>,
    after: usize,
    line: &str,
) -> Diagnostic {
    let src = parse.source();
    let close = ldh_syntax::ast::Node::new(item.syntax(), item.source_text())
        .range()
        .1;
    match src[after..close].find('{') {
        Some(i) if src[..close].ends_with('}') => prepended(d, parse, after + i, close - 1, line),
        _ => d,
    }
}
