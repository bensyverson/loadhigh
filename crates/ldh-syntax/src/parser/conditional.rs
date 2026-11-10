//! The Python and C conditionals, `a if c else b` and `c ? a : b`: parsed
//! as recovery and reported as D-COND-SPELLING (02 ▸ Notes), with the fix
//! that spells them `if c { a } else { b }`.

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use super::depth::NESTING_LIMIT;
use super::exprs::or_expr;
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
        p.bump();
        let second_start = p.cur_range().0;
        or_expr(p);
        let second = text_since(p, second_start);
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
            Conditional::C => p.at(T::Question),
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

/// The source text from `start` to the end of the last token bumped; empty
/// if nothing was bumped since (an operand that failed to parse).
fn text_since(p: &Parser, start: usize) -> String {
    let end = p.prev_range(1).1;
    p.source().get(start..end).unwrap_or("").to_owned()
}
