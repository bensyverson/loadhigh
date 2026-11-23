//! D-OPTIONAL-UNCHECKED's suggestions (diagnostics audit ▸ Part 1): a
//! statement that writes through the optional named at its head, `b.vx =
//! 2`, chains it, `b?.vx = 2`, which skips the write when `b` is none; any
//! other access through a spawn's binding appends `else { return }` to
//! the binding. And D-NOT-SINGLE-KIND's: a write through a pooled kind's
//! name chains through its pool's first, `paddles.first?.pos.y = 3`.
//! Added after the two checkers' reports are merged, so they read the one
//! diagnostic each site keeps, whichever checker made it.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::{LetStmt, Node};

use crate::symbols::Symbols;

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

/// The text after byte `end` of `src` to its line's end, where the line
/// before `start` holds only blanks and the rest no block or second
/// statement: the rest of a one-line statement `start..end` heads.
fn heads_line(src: &str, start: usize, end: usize) -> Option<&str> {
    let from = src.get(..start)?.rfind('\n').map_or(0, |i| i + 1);
    let to = src[end..].find('\n').map_or(src.len(), |i| end + i);
    let rest = &src[end..to];
    (src[from..start].trim().is_empty() && !rest.contains(['{', '}', ';'])).then_some(rest)
}

/// D-NOT-SINGLE-KIND's suggestion (diagnostics audit ▸ Part 1 §5): a
/// one-line statement writing a field through a kind with one pool named
/// at its head, `Paddle.pos.y = 3`, writes through the pool's first
/// instead, `paddles.first?.pos.y = 3`, skipped when the pool is empty. A
/// read takes none: `paddles.first?.pos.y` may be none, which a place
/// cannot hold (D-OPTIONAL-RESULT).
pub(crate) fn pooled_kind(files: &[Parse], syms: &Symbols<'_>, diags: &mut [Diagnostic]) {
    for d in diags.iter_mut() {
        if d.code != Code::NotSingleKind || !d.suggestions.is_empty() {
            continue;
        }
        let Some(parse) = files.iter().find(|p| p.file_name() == d.primary.file) else {
            continue;
        };
        let src = parse.source();
        let start = d.primary.start;
        let Some(tail) = src.get(start..) else {
            continue;
        };
        let n = tail
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        let kind = &tail[..n];
        let pool = match syms.kinds.get(kind).map(|k| k.pools.as_slice()) {
            Some([pool]) => *pool,
            _ => continue,
        };
        let end = start + n;
        if !heads_line(src, start, end).is_some_and(writes_a_field) {
            continue;
        }
        let first = format!("{pool}.first?");
        if let Ok(with) = d
            .clone()
            .with_suggestion(parse.span(start, end), kind, first)
        {
            *d = with;
        }
    }
}

/// D-OPTIONAL-UNCHECKED's suggestion where a spawn bound the name, for an
/// access no chain fits (diagnostics audit ▸ Part 1 §5): ` else { return
/// }` appended to the binding, `let b = spawn Ball() in balls else {
/// return }`, which leaves the body when the spawn fails, so the name is
/// never none after it. Only where a bare `return` leaves the body
/// (insertion.rs ▸ bare_return_leaves), at the nearest `let` of the name
/// to a spawn with no `else` before the access, in its item.
pub(crate) fn spawn_else(files: &[Parse], diags: &mut [Diagnostic]) {
    for d in diags.iter_mut() {
        if d.code != Code::OptionalUnchecked
            || !d.suggestions.is_empty()
            || !d.message.contains("(spawn ")
        {
            continue;
        }
        let Some(parse) = files.iter().find(|p| p.file_name() == d.primary.file) else {
            continue;
        };
        let src = parse.source();
        let (start, end) = (d.primary.start, d.primary.end);
        let Some(name) = src.get(start..end) else {
            continue;
        };
        let item = parse.file().items().find_map(|i| {
            let (s, e) = Node::new(i.syntax(), i.source_text()).range();
            (s..e).contains(&start).then_some((s, e))
        });
        let Some((item_start, _)) = item else {
            continue;
        };
        let binding = parse
            .root()
            .descendants()
            .into_iter()
            .map(|n| Node::new(n, src))
            .filter_map(LetStmt::cast)
            .filter(|l| {
                let (s, e) = l.syntax().range();
                s >= item_start
                    && e <= start
                    && l.else_block().is_none()
                    && l.pattern().is_some_and(|p| p.syntax().text() == name)
                    && l.value()
                        .is_some_and(|v| v.syntax().text().starts_with("spawn "))
            })
            .max_by_key(|l| l.syntax().range().0);
        let Some(at) = binding.map(|l| l.syntax().range().1) else {
            continue;
        };
        if !crate::insertion::bare_return_leaves(parse, at) {
            continue;
        }
        if let Ok(with) = d
            .clone()
            .with_suggestion(parse.span(at, at), "", " else { return }")
        {
            *d = with;
        }
    }
}
