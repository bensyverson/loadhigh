//! Lines to text: each line's indentation, its wrapping past 100 columns,
//! its comment's column, the blank lines between lines, and a table's
//! aligned columns.
//!
//! **Indentation** (08: 2 spaces) follows the brackets: a line inside a
//! bracket opened on an earlier line sits one level deeper than the
//! statement that opened it, and a line that starts by closing one sits
//! where that statement does. A line that goes on with a statement begun
//! on an earlier line, outside any bracket the statement opened, sits one
//! level deeper still (Revision 1051).

use std::collections::{BTreeMap, VecDeque};

use ldh_syntax::{NodeKind, TokenKind};

use crate::flat::Tok;
use crate::lines::{Comment, Line};
use crate::render::{gap, render};
use crate::space::lists_after_a_space;

/// The width a line of code fits in (08).
const WIDTH: usize = 100;
/// One level of indentation (08), and a continued line's extra
/// indentation (Revision 1051).
const LEVEL: usize = 2;
/// A handler shorter than this many lines has no blank line inside (08).
const SHORT_HANDLER: usize = 8;

/// One line laid out.
struct Out<'a> {
    indent: usize,
    toks: Vec<Tok<'a>>,
    code: String,
    comment: Option<Comment<'a>>,
    blank_before: bool,
}

/// A bracket open at the start of a line.
struct Open {
    /// The indentation of what it holds, less one level: the line it
    /// opened on's, or for a `{`, its statement's.
    indent: usize,
    /// A `{` around statements or members, not a list: a line inside it
    /// that does not start a statement goes on with one.
    statements: bool,
    /// The indentation of the statement it opened in, which is current
    /// again once it closes.
    statement: usize,
}

/// The file's text.
pub(crate) fn layout(lines: Vec<Line>) -> String {
    let mut outs = indent_and_wrap(lines);
    align_tables(&mut outs);
    close_up_short_handlers(&mut outs);
    write(&outs)
}

fn indent_and_wrap(lines: Vec<Line>) -> Vec<Out> {
    let mut queue: VecDeque<Line> = lines.into();
    let mut outs: Vec<Out> = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    // The indentation of the line the current statement started on.
    let mut statement = 0;
    // Own-line comments waiting for the next line of code's indentation.
    let mut waiting: Vec<usize> = Vec::new();
    while let Some(mut line) = queue.pop_front() {
        if line.toks.is_empty() {
            if line.comment.is_some() {
                waiting.push(outs.len());
                outs.push(Out {
                    indent: 0,
                    toks: Vec::new(),
                    code: String::new(),
                    comment: line.comment,
                    blank_before: line.blank_before,
                });
            }
            continue;
        }
        let first = line.toks[0];
        let indent = if is_closer(&first) {
            stack.last().map_or(0, |o| o.indent)
        } else {
            let base = stack.last().map_or(0, |o| o.indent + LEVEL);
            let goes_on = stack.last().is_none_or(|o| o.statements) && !first.starts_statement;
            base + if goes_on { LEVEL } else { 0 }
        };
        if first.starts_statement {
            statement = indent;
        }
        // A comment before a closing bracket belongs to what it closes.
        let comment_indent = if is_closer(&first) {
            indent + LEVEL
        } else {
            indent
        };
        for i in waiting.drain(..) {
            outs[i].indent = comment_indent;
        }
        if let Some(Wrap { at, first_fits }) = wrap_point(&line.toks, indent) {
            let rest = line.toks.split_off(at + 1);
            queue.push_front(Line {
                toks: rest,
                comment: line.comment.take(),
                blank_before: false,
            });
            // A first part still too wide wraps again now, as the next run
            // would wrap it as a line of its own (rv200 F1).
            if !first_fits {
                queue.push_front(line);
                continue;
            }
        }
        for t in &line.toks {
            if is_opener(t) {
                let block = t.kind == TokenKind::LBrace;
                stack.push(Open {
                    indent: if block { statement } else { indent },
                    statements: block && holds_statements(t.parent),
                    statement,
                });
            } else if is_closer(t)
                && let Some(o) = stack.pop()
            {
                statement = o.statement;
            }
        }
        outs.push(Out {
            indent,
            code: render(&line.toks),
            toks: line.toks,
            comment: line.comment,
            blank_before: line.blank_before,
        });
    }
    let end = stack.last().map_or(0, |o| o.indent + LEVEL);
    for i in waiting {
        outs[i].indent = end;
    }
    outs
}

fn is_opener(t: &Tok) -> bool {
    !t.atomic
        && matches!(
            t.kind,
            TokenKind::LParen | TokenKind::LBrack | TokenKind::LBrace
        )
}

fn is_closer(t: &Tok) -> bool {
    !t.atomic
        && matches!(
            t.kind,
            TokenKind::RParen | TokenKind::RBrack | TokenKind::RBrace
        )
}

/// A `{` of this node opens statements, members, match arms, bands or
/// animations, not a list of items, a table's rows or an expression.
fn holds_statements(kind: NodeKind) -> bool {
    use NodeKind as N;
    matches!(
        kind,
        N::Block
            | N::Actor
            | N::Scene
            | N::TestBlock
            | N::MatchStmt
            | N::Raster
            | N::Sprite
            | N::AsmItem
            | N::AsmBody
    )
}

/// Where a line breaks: after its token `at`, and whether the part up to
/// it fits [`WIDTH`].
struct Wrap {
    at: usize,
    first_fits: bool,
}

/// Where to break a line too wide for [`WIDTH`]: after the binary operator
/// or the comma of an expression or argument list at the shallowest
/// bracket depth and the lowest precedence (08), the last such that fits,
/// or the first if none does (whose first part then wraps again). `None`
/// when the line fits or cannot break. A line that holds a brace, a
/// table's row or a token over several lines is left as the writer broke
/// it (Revision 1052).
///
/// Linear in the line's tokens: the widths of its prefixes are measured
/// once, and only as far as [`WIDTH`].
fn wrap_point(toks: &[Tok], indent: usize) -> Option<Wrap> {
    let keeps = |t: &Tok| {
        t.row.is_some()
            || t.text.contains('\n')
            || (!t.atomic && matches!(t.kind, TokenKind::LBrace | TokenKind::RBrace))
    };
    if toks.iter().any(keeps) {
        return None;
    }
    // How many tokens fit on the line, from the start.
    let fitting = fitting(toks, indent);
    if fitting == toks.len() {
        return None;
    }
    let mut depth = 0i32;
    // How many of the brackets open here hold a position or a
    // declaration's list (`at (0, 13 + i)`), inside which no line breaks.
    let mut fixed = 0usize;
    let mut fixed_at = Vec::new();
    // The best rank, and its first and last-fitting points.
    let mut best: Option<((i32, u8), usize, Option<usize>)> = None;
    for (i, t) in toks.iter().enumerate() {
        if is_opener(t) {
            depth += 1;
            let f = lists_after_a_space(t.parent);
            fixed += usize::from(f);
            fixed_at.push(f);
        } else if is_closer(t) {
            depth -= 1;
            if fixed_at.pop() == Some(true) {
                fixed -= 1;
            }
        }
        if fixed > 0 {
            continue;
        }
        let Some(rank) = precedence(t) else { continue };
        if toks.get(i + 1).is_none_or(is_closer) {
            continue;
        }
        let rank = (depth, rank);
        let fits = i < fitting;
        match &mut best {
            Some((r, _, last)) if *r == rank => {
                if fits {
                    *last = Some(i);
                }
            }
            Some((r, _, _)) if *r < rank => {}
            _ => best = Some((rank, i, fits.then_some(i))),
        }
    }
    let (_, first, last) = best?;
    Some(match last {
        Some(at) => Wrap {
            at,
            first_fits: true,
        },
        None => Wrap {
            at: first,
            first_fits: false,
        },
    })
}

/// How many of the tokens, from the first, fit in [`WIDTH`] at `indent`
/// as [`render`] spaces them.
fn fitting(toks: &[Tok], indent: usize) -> usize {
    let mut column = indent;
    for (i, t) in toks.iter().enumerate() {
        if i > 0 && gap(&toks[i - 1], t) {
            column += 1;
        }
        column += width(t.text);
        if column > WIDTH {
            return i;
        }
    }
    toks.len()
}

/// A token a line may break after, and its precedence, lowest first: the
/// comma of an argument, parameter, list or tuple, then 02's binary
/// operators from `||` up.
fn precedence(t: &Tok) -> Option<u8> {
    use NodeKind as N;
    use TokenKind as T;
    if t.kind == T::Comma {
        let listed = matches!(
            t.parent,
            N::Args | N::Params | N::ListExpr | N::TupleExpr | N::Pattern
        );
        return listed.then_some(0);
    }
    if !matches!(t.parent, N::BinExpr | N::CoalesceExpr) {
        return None;
    }
    Some(match t.kind {
        T::PipePipe => 1,
        T::AmpAmp => 2,
        T::EqEq | T::Neq | T::Lt | T::Le | T::Gt | T::Ge => 3,
        T::QuestionQuestion => 4,
        T::DotDot | T::DotDotEq => 5,
        T::Amp | T::Pipe | T::Caret => 6,
        T::Shl | T::Shr => 7,
        T::Plus | T::Minus | T::SatAdd | T::SatSub | T::WrapAdd | T::WrapSub => 8,
        T::Star | T::Slash | T::Percent | T::WrapMul => 9,
        _ => return None,
    })
}

/// A text's width in columns: its characters.
fn width(text: &str) -> usize {
    text.chars().count()
}

/// Lines a table's rows fill, by table: each row's label, then its cells,
/// each column as wide as its widest cell, numbers right-aligned and
/// anything else left-aligned (08).
fn align_tables(outs: &mut [Out]) {
    let mut tables: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, o) in outs.iter().enumerate() {
        let Some(first) = o.toks.first() else {
            continue;
        };
        if let (Some(table), Some(row)) = (first.table, first.row)
            && o.toks.iter().all(|t| t.row == Some(row))
        {
            tables.entry(table).or_default().push(i);
        }
    }
    for rows in tables.values() {
        let split: Vec<(String, Vec<(String, bool)>)> =
            rows.iter().map(|&i| cells(&outs[i].toks)).collect();
        let label_width = split.iter().map(|(l, _)| width(l)).max().unwrap_or(0);
        let columns = split.iter().map(|(_, c)| c.len()).max().unwrap_or(0);
        let widths: Vec<usize> = (0..columns)
            .map(|k| {
                split
                    .iter()
                    .filter_map(|(_, c)| c.get(k).map(|(s, _)| width(s)))
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        for (&i, (label, row)) in rows.iter().zip(&split) {
            let mut parts = Vec::new();
            if label_width > 0 {
                parts.push(format!("{label:<label_width$}"));
            }
            for (k, (cell, number)) in row.iter().enumerate() {
                let w = widths[k];
                parts.push(if *number {
                    format!("{cell:>w$}")
                } else {
                    format!("{cell:<w$}")
                });
            }
            outs[i].code = parts.join(" ").trim_end().to_owned();
        }
    }
}

/// A row's label (`SLIME:`, or empty) and its cells, each with whether it
/// is a number.
fn cells(toks: &[Tok]) -> (String, Vec<(String, bool)>) {
    let label: Vec<Tok> = toks
        .iter()
        .take_while(|t| t.cell.is_none())
        .copied()
        .collect();
    let mut groups: Vec<Vec<Tok>> = Vec::new();
    for t in &toks[label.len()..] {
        match groups.last_mut() {
            Some(g) if g[0].cell == t.cell => g.push(*t),
            _ => groups.push(vec![*t]),
        }
    }
    let cells = groups
        .iter()
        .map(|g| {
            let number = g
                .iter()
                .find(|t| t.kind != TokenKind::Minus)
                .is_some_and(|t| {
                    matches!(
                        t.kind,
                        TokenKind::Int | TokenKind::Hex | TokenKind::Bin | TokenKind::Fixed
                    )
                });
            (render(g), number)
        })
        .collect();
    (render(&label), cells)
}

/// No blank line inside a handler shorter than [`SHORT_HANDLER`] lines
/// (08), counting its lines from its trigger to its last token.
fn close_up_short_handlers(outs: &mut [Out]) {
    let mut spans: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    for (i, o) in outs.iter().enumerate() {
        for t in &o.toks {
            if let Some(h) = t.handler {
                let span = spans.entry(h).or_insert((i, i));
                span.1 = i;
            }
        }
    }
    for (first, last) in spans.into_values() {
        if last + 1 - first < SHORT_HANDLER {
            for o in &mut outs[first + 1..=last] {
                o.blank_before = false;
            }
        }
    }
}

fn write(outs: &[Out]) -> String {
    let mut text = String::new();
    for (n, o) in outs.iter().enumerate() {
        if o.blank_before && n > 0 {
            text.push('\n');
        }
        let mut line = " ".repeat(o.indent);
        line.push_str(&o.code);
        if let Some(c) = o.comment {
            if !o.code.is_empty() {
                // Where the writer put it, or one space past the code.
                let end = width(line.rsplit('\n').next().unwrap_or(&line));
                line.push_str(&" ".repeat(c.column.max(end + 1) - end));
            }
            line.push_str(c.text);
        }
        text.push_str(&line);
        text.push('\n');
    }
    text
}
