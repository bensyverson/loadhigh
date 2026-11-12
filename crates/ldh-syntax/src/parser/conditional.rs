//! The conditional expression, `if c { a } else { b }`; and the Python and
//! C conditionals, `a if c else b` and `c ? a : b`, parsed as recovery and
//! reported as D-COND-SPELLING (02 ▸ Notes), with the fix that spells them
//! `if c { a } else { b }`.

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use super::depth::NESTING_LIMIT;
use super::exprs::{expr, or_expr};
use super::items::node;
use crate::cst::Checkpoint;
use crate::syntax_kind::NodeKind as N;
use crate::token::TokenKind as T;

/// The two conditionals LoadHigh spells `if c { a } else { b }`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Conditional {
    /// `a if c else b`
    Python,
    /// `c ? a : b`
    C,
}

/// At the `if` or `?` after a first operand that began at `start`: parses
/// the rest and reports D-COND-SPELLING at the operator, with the fix that
/// rewrites the whole expression. A chain groups to the right, as in Python
/// and C (`a if b else c if d else e` is `a if b else (c if d else e)`),
/// so it is one mistake, rewritten to an else-if chain.
pub(super) fn conditional(p: &mut Parser, start: usize, cp: Checkpoint, form: Conditional) {
    let at = p.cur_range();
    p.start_at(cp, N::IfExpr);
    let mut first = text_since(p, start);
    // Each `(condition, value)` of the chain, in order.
    let mut arms = Vec::new();
    // The IfExpr nodes open: the outer one, then one per link of a chain,
    // each nested as the else value of the one before, as the canonical
    // else-if nests.
    let mut open = 1;
    let last = loop {
        // `c ?.up : .down`: the `.` of the token is the member's.
        let member = if p.at(T::QuestionDot) { "." } else { "" };
        p.bump();
        let second_start = p.cur_range().0;
        or_expr(p);
        let second = format!("{member}{}", text_since(p, second_start));
        let separated = match form {
            Conditional::Python => p.eat_word("else"),
            Conditional::C => p.eat(T::Colon),
        };
        if !separated {
            p.error(match form {
                Conditional::Python => "else",
                Conditional::C => "`:`",
            });
            for _ in 0..open {
                p.finish();
            }
            return;
        }
        arms.push(match form {
            Conditional::Python => (second, first),
            Conditional::C => (first, second),
        });
        let third_start = p.cur_range().0;
        let third_cp = p.checkpoint();
        or_expr(p);
        let third = text_since(p, third_start);
        let goes_on = match form {
            Conditional::Python => p.at_word("if"),
            Conditional::C => p.at(T::Question) || c_conditional_ahead(p),
        };
        if !goes_on {
            break third;
        }
        if !p.wrap_fits(third_cp) {
            // Too deep, reported: the rest of the chain is not read, so a
            // rewrite of the part read would be wrong.
            for _ in 0..open {
                p.finish();
            }
            return;
        }
        p.start_at(third_cp, N::IfExpr);
        open += 1;
        first = third;
    };
    let written = match form {
        Conditional::Python => "a if c else b",
        Conditional::C => "c ? a : b",
    };
    let end = p.prev_range(1).1;
    let mut d = Diagnostic::from_catalog(
        Code::CondSpelling,
        p.span(at.0, at.1),
        &[("written", written), ("canonical", "if c { a } else { b }")],
    )
    .expect("08's template");
    // The rewrite is built from the operands' text, so it would drop a
    // comment between them. Its else-if chain nests one `if` per link, so
    // past the nesting limit it would not parse; the chain itself is capped
    // only by the deeper tree limit.
    let rewrite_fits = p.depth + arms.len() <= NESTING_LIMIT;
    if rewrite_fits && !p.comment_within(start, end) {
        let ifs: Vec<String> = arms
            .iter()
            .map(|(c, a)| format!("if {c} {{ {a} }}"))
            .collect();
        let old = p.source()[start..end].to_owned();
        let new = format!("{} else {{ {last} }}", ifs.join(" else "));
        d = d
            .with_fix(p.span(start, end), old, new)
            .expect("D-COND-SPELLING is fixable");
    }
    p.coded(d);
    for _ in 0..open {
        p.finish();
    }
}

/// How far [`c_conditional_ahead`] looks for the `:`, so a long line of
/// spaced chains costs no square.
const COLON_LOOKAHEAD: usize = 256;

/// At a `?.`: whether it is the `?` of a C conditional before an implicit
/// member (`c ?.up : .down`, review rv31 F8), which the lexer reads as the
/// chain token. It is when a space comes before it, a name after it, and a
/// `:` later on the line outside brackets, before any `,` or `=`, that no
/// enclosing construct claims (review rv33 F1: `expect within b ?.n : c`);
/// `b ?.hp` with no such `:` stays a chain.
pub(super) fn c_conditional_ahead(p: &Parser) -> bool {
    if !p.at(T::QuestionDot) || p.pos == 0 || p.prev_range(1).1 == p.cur_range().0 {
        return false;
    }
    if p.nth(1) != Some(T::Ident) || p.nth_term(1) {
        return false;
    }
    colon_ahead(p, 2).is_some_and(|i| p.claimed_colon != Some(p.pos + i))
}

/// How many tokens ahead of the current one the first `:` outside brackets
/// on the line is, looking from `from` ahead and stopping at a `,` or `=`
/// outside brackets.
fn colon_ahead(p: &Parser, from: usize) -> Option<usize> {
    let mut depth = 0usize;
    for i in from..COLON_LOOKAHEAD {
        if p.nth_term(i) {
            return None;
        }
        match p.nth(i) {
            None => return None,
            Some(T::Colon) if depth == 0 => return Some(i),
            Some(T::Comma | T::Eq) if depth == 0 => return None,
            Some(T::LParen | T::LBrack | T::LBrace) => depth += 1,
            Some(T::RParen | T::RBrack | T::RBrace) => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    None
}

/// Runs `f`, an expression that its construct follows with a `:` of its
/// own, with that `:` claimed, so a spaced chain in it (`b ?.n`) is not
/// read as a C conditional's `?` (review rv33 F1).
pub(super) fn claiming_colon(p: &mut Parser, f: impl FnOnce(&mut Parser)) {
    let claim = colon_ahead(p, 0).map(|i| p.pos + i);
    let saved = std::mem::replace(&mut p.claimed_colon, claim);
    f(p);
    p.claimed_colon = saved;
}

/// The source text from `start` to the end of the last token bumped; empty
/// if nothing was bumped since (an operand that failed to parse).
fn text_since(p: &Parser, start: usize) -> String {
    let end = p.prev_range(1).1;
    p.source().get(start..end).unwrap_or("").to_owned()
}

/// `if expr { expr TERM? } else ({ expr TERM? } | if_expr)`. `in_arm`: it
/// is a match arm's whole body, whose branches may hold a statement written
/// by mistake (open question 114).
pub(super) fn if_expr(p: &mut Parser, in_arm: bool) {
    node(p, N::IfExpr, |p| {
        p.bump();
        expr(p);
        // After a statement in a branch, the arm's recovery skips the rest,
        // which may not hold an `else` (`2 => if c { break }`).
        if !braced_expr(p, in_arm) {
            return;
        }
        p.expect_word("else");
        if p.at_word("if") {
            p.nest(|p| if_expr(p, in_arm));
        } else {
            braced_expr(p, in_arm);
        }
    });
}

/// A branch's `{ expr }`; false where it held a statement, reported.
fn braced_expr(p: &mut Parser, in_arm: bool) -> bool {
    p.expect(T::LBrace, "`{`");
    if in_arm && p.at(T::Ident) && crate::keyword::starts_statement_only(p.nth_text(0)) {
        statement_in_arm_if(p);
        return false;
    }
    expr(p);
    p.eat_term();
    p.expect(T::RBrace, "`}`");
    true
}

/// D-STATEMENT-IN-ARM at the current word, which starts a statement as
/// a branch's value of an if expression that is a match arm's body
/// (open question 114, the builder's choice). Skips the branch to its
/// `}`, and enters panic mode, so the arm's recovery skips the rest.
fn statement_in_arm_if(p: &mut Parser) {
    let word = p.nth_text(0);
    let (start, end) = p.cur_range();
    let remedy = format!("make the arm a block: => {{ if … {{ {word} … }} }}");
    let d =
        Diagnostic::from_catalog_also(Code::StatementInArm, p.span(start, end), &[("word", word)])
            .expect("08's second template, filled with its holes")
            .with_remedy(remedy);
    p.coded(d);
    p.start(N::Error);
    let mut depth = 0usize;
    while !p.at_eof() {
        match p.nth(0) {
            Some(T::RBrace) if depth == 0 => break,
            Some(T::LBrace | T::LParen | T::LBrack) => depth += 1,
            Some(T::RBrace | T::RParen | T::RBrack) => {
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
        p.term_used = false;
        p.bump();
    }
    p.finish();
    p.eat_term();
    p.eat(T::RBrace);
    p.panicking = true;
}
