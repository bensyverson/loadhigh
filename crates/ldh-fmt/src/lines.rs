//! The flat tokens as lines: the writer's line breaks, kept (blank lines
//! as a flag), plus the breaks 08 adds: one statement per line, so a `;`
//! becomes a break, and a one-line block it splits opens over lines. A `{`
//! that a writer put on the line after `else`, `with`, `finally` or `=>`
//! joins its line (08: `{` on the same line). A trailing comma before a
//! closing bracket on the same line goes (08). Comments stay where they
//! were: one on its own line is a line of its own, one after code stays
//! after the same token.

use ldh_syntax::{NodeKind, TokenKind};

use crate::flat::Tok;

/// A comment and the column (in characters) the writer put it at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Comment<'a> {
    pub text: &'a str,
    pub column: usize,
}

/// One line before layout: its significant tokens and its trailing
/// comment, or, with no tokens, a comment on its own line.
#[derive(Debug, Clone)]
pub(crate) struct Line<'a> {
    pub toks: Vec<Tok<'a>>,
    pub comment: Option<Comment<'a>>,
    /// The writer left at least one blank line before it.
    pub blank_before: bool,
}

/// What separates a significant token from the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Break {
    None,
    Line,
    Blank,
    Semi,
}

struct Sig<'a> {
    tok: Tok<'a>,
    brk: Break,
    /// The writer's line, 0-based.
    line: usize,
    before: Vec<(bool, Comment<'a>)>,
    trailing: Option<Comment<'a>>,
    removed: bool,
}

/// The lines of the file.
pub(crate) fn lines<'a>(toks: &[Tok<'a>], source: &'a str) -> Vec<Line<'a>> {
    let (mut sigs, tail) = significant(toks, source);
    resolve_semicolons(&mut sigs);
    join_braces(&mut sigs);
    drop_trailing_commas(&mut sigs);
    assemble(sigs, tail)
}

/// The significant tokens with their breaks and comments, and the
/// comments after the last token.
fn significant<'a>(toks: &[Tok<'a>], source: &'a str) -> (Vec<Sig<'a>>, Vec<(bool, Comment<'a>)>) {
    let mut sigs: Vec<Sig> = Vec::new();
    let mut newlines = 0usize;
    let mut semi = false;
    let mut pending: Vec<(bool, Comment)> = Vec::new();
    let mut line = 0usize;
    for t in toks {
        match t.kind {
            TokenKind::Whitespace => {}
            TokenKind::Newline => {
                newlines += 1;
                line += 1;
            }
            TokenKind::Semi => semi = true,
            TokenKind::Comment => {
                let comment = Comment {
                    text: t.text.trim_end(),
                    column: column(source, t.start),
                };
                match sigs.last_mut() {
                    Some(last) if newlines == 0 && pending.is_empty() => {
                        last.trailing = Some(comment);
                    }
                    _ => {
                        pending.push((newlines >= 2, comment));
                        newlines = 0;
                    }
                }
            }
            _ => {
                let brk = match newlines {
                    0 if !pending.is_empty() => Break::Line,
                    0 if semi => Break::Semi,
                    0 => Break::None,
                    1 => Break::Line,
                    _ => Break::Blank,
                };
                sigs.push(Sig {
                    tok: *t,
                    // The first token starts a line, after a blank one if
                    // a comment and a blank line come first.
                    brk: if sigs.is_empty() && brk != Break::Blank {
                        Break::Line
                    } else {
                        brk
                    },
                    line,
                    before: std::mem::take(&mut pending),
                    trailing: None,
                    removed: false,
                });
                line += t.text.matches('\n').count();
                newlines = 0;
                semi = false;
            }
        }
    }
    (sigs, pending)
}

/// The column of byte `at` in its line, in characters, from 0.
fn column(source: &str, at: usize) -> usize {
    let start = source[..at].rfind('\n').map_or(0, |i| i + 1);
    source[start..at].chars().count()
}

fn is_opener(t: &Tok) -> bool {
    matches!(
        t.kind,
        TokenKind::LParen | TokenKind::LBrack | TokenKind::LBrace
    )
}

fn is_closer(t: &Tok) -> bool {
    matches!(
        t.kind,
        TokenKind::RParen | TokenKind::RBrack | TokenKind::RBrace
    )
}

/// Each `;` that separates two statements becomes a line break, and each
/// block around it that opens on the `;`'s line opens over lines: a break
/// after its `{` and before its `}`. A `;` with nothing after it on its
/// line, or before a closing bracket, or after an opening one, goes.
fn resolve_semicolons(sigs: &mut [Sig]) {
    for i in 1..sigs.len() {
        if sigs[i].brk != Break::Semi {
            continue;
        }
        if is_closer(&sigs[i].tok) || is_opener(&sigs[i - 1].tok) {
            sigs[i].brk = Break::None;
            continue;
        }
        sigs[i].brk = Break::Line;
        let line = sigs[i].line;
        // Back: the blocks this statement sits in that open on its line.
        let mut depth = 0usize;
        let mut j = i;
        while j > 0 && sigs[j - 1].line == line {
            j -= 1;
            if is_closer(&sigs[j].tok) {
                depth += 1;
            } else if is_opener(&sigs[j].tok) {
                if depth == 0 {
                    if sigs[j].tok.kind == TokenKind::LBrace && sigs[j + 1].brk == Break::None {
                        sigs[j + 1].brk = Break::Line;
                    }
                } else {
                    depth -= 1;
                }
            }
        }
        // Ahead: where those blocks close on the line.
        let mut depth = 0usize;
        for sig in sigs[i..].iter_mut() {
            if sig.line != line {
                break;
            }
            if is_opener(&sig.tok) {
                depth += 1;
            } else if is_closer(&sig.tok) {
                if depth == 0 {
                    if sig.tok.kind == TokenKind::RBrace
                        && matches!(sig.brk, Break::None | Break::Semi)
                    {
                        sig.brk = Break::Line;
                    }
                } else {
                    depth -= 1;
                }
            }
        }
    }
}

/// A `{` alone at the start of a line after `else`, `with`, `finally` or
/// `=>` joins the line before.
fn join_braces(sigs: &mut [Sig]) {
    for i in 1..sigs.len() {
        let joins_after = {
            let prev = &sigs[i - 1].tok;
            prev.kind == TokenKind::FatArrow
                || (prev.kind == TokenKind::Ident
                    && matches!(prev.text, "else" | "with" | "finally"))
        };
        if sigs[i].tok.kind == TokenKind::LBrace
            && matches!(sigs[i].brk, Break::Line | Break::Blank)
            && sigs[i].before.is_empty()
            && sigs[i - 1].trailing.is_none()
            && joins_after
        {
            sigs[i].brk = Break::None;
        }
    }
}

/// A comma just before a closing bracket on the same line goes, but for a
/// tuple's, where it could matter to the reading.
fn drop_trailing_commas(sigs: &mut [Sig]) {
    for i in 0..sigs.len().saturating_sub(1) {
        let (comma, next) = (&sigs[i], &sigs[i + 1]);
        if comma.tok.kind == TokenKind::Comma
            && comma.tok.parent != NodeKind::TupleExpr
            && comma.trailing.is_none()
            && is_closer(&next.tok)
            && next.brk == Break::None
        {
            sigs[i].removed = true;
        }
    }
}

fn assemble<'a>(sigs: Vec<Sig<'a>>, tail: Vec<(bool, Comment<'a>)>) -> Vec<Line<'a>> {
    let mut out: Vec<Line> = Vec::new();
    let own = |blank: bool, comment: Comment<'a>| Line {
        toks: Vec::new(),
        comment: Some(comment),
        blank_before: blank,
    };
    for sig in sigs {
        for (blank, c) in sig.before {
            out.push(own(blank, c));
        }
        if sig.brk != Break::None || out.last().is_none_or(|l| l.toks.is_empty()) {
            out.push(Line {
                toks: Vec::new(),
                comment: None,
                blank_before: sig.brk == Break::Blank,
            });
        }
        let line = out.last_mut().expect("a line was just made");
        if !sig.removed {
            line.toks.push(sig.tok);
        }
        if let Some(c) = sig.trailing {
            line.comment = Some(c);
        }
    }
    for (blank, c) in tail {
        out.push(own(blank, c));
    }
    out
}
