//! The edits of the fixes that delete code that cannot run or does nothing
//! (rulings ▸ Hundred-twenty-first round 2; 08 ▸ `ldh fix`): `wait 0`, a
//! `speed` on a fixed font, an identical second setting line,
//! W-UNREACHABLE's statements, and an `if` D-NEVER-NONE knows the outcome
//! of (never_none_if.rs). Nothing here deletes code that runs.

use ldh_diag::Diagnostic;
use ldh_syntax::Parse;

/// Whether `s` holds only blanks (a CRLF line's `\r` among them).
fn blank(s: &str) -> bool {
    s.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r'))
}

/// Whether `s` is blanks and then a `//` comment: a deleted statement's
/// trailing comment, which goes with it.
fn comment(s: &str) -> bool {
    s.trim_start_matches([' ', '\t']).starts_with("//")
}

/// Where the line holding byte `at` starts.
fn line_start(src: &str, at: usize) -> usize {
    src[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// Where the line holding byte `at` ends: its newline, or the end.
fn line_end(src: &str, at: usize) -> usize {
    src[at..].find('\n').map_or(src.len(), |i| at + i)
}

/// The bytes deleting `start..end` of `src` takes: its whole lines, their
/// last newline too, where nothing but blanks shares them; else the
/// blanks after it on its line (`{ wait 0 }` reads `{ }`), or before it
/// where none follow.
pub(crate) fn range(src: &str, start: usize, end: usize) -> (usize, usize) {
    let (from, to) = (line_start(src, start), line_end(src, end));
    if blank(&src[from..start]) && (blank(&src[end..to]) || comment(&src[end..to])) {
        return (from, (to + 1).min(src.len()));
    }
    // A statement closing its block on the line, after a `;` that
    // separated it: the `;` goes too (`{ return; n = 2 }` reads
    // `{ return }`).
    let before_text = src[from..start].trim_end_matches([' ', '\t']);
    if before_text.ends_with(';')
        && src[end..to]
            .trim_start_matches([' ', '\t'])
            .starts_with('}')
    {
        return (from + before_text.len() - 1, end);
    }
    let after = &src[end..to];
    let trailing = after.len() - after.trim_start_matches([' ', '\t']).len();
    if trailing > 0 {
        return (start, end + trailing);
    }
    let before = &src[from..start];
    let leading = before.len() - before.trim_end_matches([' ', '\t']).len();
    (start - leading, end)
}

/// `d` with a fix deleting `start..end` of `parse` as [`range`] widens
/// it; `d` unchanged where the code takes no fix.
pub(crate) fn delete(d: Diagnostic, parse: &Parse, start: usize, end: usize) -> Diagnostic {
    let src = parse.source();
    let (s, e) = range(src, start, end);
    d.clone()
        .with_fix(parse.span(s, e), &src[s..e], "")
        .unwrap_or(d)
}

/// The deletions that replace statement `stmt` (its bytes in `src`) with
/// the statements from `keep.0` to `keep.1` inside it, a level out: the
/// text before and after them, and on a statement over several lines the
/// kept lines' extra indent. None where the layout is not one this reads:
/// the statement not alone on its lines, or its block opened on one line
/// and closed on another.
pub(crate) fn unwrap(
    src: &str,
    stmt: (usize, usize),
    keep: (usize, usize),
) -> Option<Vec<(usize, usize)>> {
    let opens_on_line = !src[stmt.0..keep.0].contains('\n');
    let closes_on_line = !src[keep.1..stmt.1].contains('\n');
    if opens_on_line && closes_on_line {
        return Some(vec![(stmt.0, keep.0), (keep.1, stmt.1)]);
    }
    if opens_on_line || closes_on_line {
        return None;
    }
    let from = line_start(src, stmt.0);
    let first = line_start(src, keep.0);
    if !blank(&src[from..stmt.0])
        || !blank(&src[first..keep.0])
        || !blank(&src[stmt.1..line_end(src, stmt.1)])
    {
        return None;
    }
    let extra = (keep.0 - first).saturating_sub(stmt.0 - from);
    let mut out = vec![(from, first + extra)];
    let mut line = line_end(src, keep.0) + 1;
    while line < keep.1 {
        let end = line_end(src, line);
        let lead = src[line..end].len() - src[line..end].trim_start_matches([' ', '\t']).len();
        let cut = lead.min(extra);
        if cut > 0 {
            out.push((line, line + cut));
        }
        line = end + 1;
    }
    // Stop before the closing line's `\r`, which the kept line keeps.
    let mut close = line_end(src, stmt.1);
    if src[..close].ends_with('\r') {
        close -= 1;
    }
    out.push((keep.1, close));
    Some(out)
}

/// `d` with a fix making `deletions` in `parse`; `d` unchanged where the
/// code takes no fix.
pub(crate) fn delete_all(d: Diagnostic, parse: &Parse, deletions: &[(usize, usize)]) -> Diagnostic {
    let src = parse.source();
    let mut out = d.clone();
    for &(s, e) in deletions.iter().filter(|(s, e)| s < e) {
        match out.with_fix(parse.span(s, e), &src[s..e], "") {
            Ok(with) => out = with,
            Err(_) => return d,
        }
    }
    out
}
