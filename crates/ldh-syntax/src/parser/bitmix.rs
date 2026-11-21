//! `& ^ |`, one left-associative level, the `bit_expr` rule (rulings ▸
//! Fifty-second round 6; question 390 (a)). An unparenthesized mix of two
//! different operators among them reads two ways, `a & b | c` as
//! `(a & b) | c` or `a & (b | c)`, and is D-SYNTAX showing both, at the
//! first operator that differs from those before it. The level is
//! parsed in full either way.

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use super::coalesce::Ops;
use crate::error::{escape_text, found_text};
use crate::syntax_kind::NodeKind as N;
use crate::token::TokenKind as T;

/// A mix: where the level began, the operator before the one that differs,
/// that operator, and where its right operand ends.
struct Mix {
    start: usize,
    before: (usize, usize),
    op: (usize, usize),
    end: usize,
}

/// `sub (("&" | "^" | "|") sub)*`, as exprs.rs ▸ binary parses a level,
/// with the mix check. Gives the operators it and its operands took
/// outside any bracket, for `??` (coalesce.rs).
pub(super) fn bit_expr(p: &mut Parser, sub: fn(&mut Parser) -> Ops) -> Ops {
    let cp = p.checkpoint();
    let start = p.cur_range().0;
    let mut seen = sub(p);
    let mut first = None;
    let mut before = None;
    let mut mix = None;
    while let Some(k) = p
        .kind()
        .filter(|k| matches!(k, T::Amp | T::Caret | T::Pipe))
    {
        if !p.wrap_fits(cp) {
            break;
        }
        let op = p.cur_range();
        let differs = *first.get_or_insert(k) != k;
        p.start_at(cp, N::BinExpr);
        seen.add(op);
        p.bump();
        seen = seen.then(sub(p));
        p.finish();
        if let (true, None, Some(before)) = (differs, &mix, before) {
            let end = p.prev_range(1).1.max(op.1);
            mix = Some(Mix {
                start,
                before,
                op,
                end,
            });
        }
        before = Some(op);
    }
    if let Some(mix) = mix {
        let d = mixed(p, mix);
        p.coded(d);
    }
    seen
}

/// D-SYNTAX for `mix`.
fn mixed(p: &Parser, mix: Mix) -> Diagnostic {
    let src = p.source();
    let text = |(a, b): (usize, usize)| src[a..b].trim();
    let Mix {
        start,
        before,
        op,
        end,
    } = mix;
    let (first, second) = (text(before), text(op));
    let left = text((start, op.0));
    let right = text((op.1, end));
    let x = text((start, before.0));
    let y = text((before.1, op.0));
    let one = format!("({left}) {second} {right}");
    let two = format!("{x} {first} ({y} {second} {right})");
    let found = found_text(second, false);
    let expected = format!(
        "parentheses, since {first} and {second} read two ways: {} or {}",
        escape_text(&one),
        escape_text(&two)
    );
    Diagnostic::from_catalog(
        Code::Syntax,
        p.span(op.0, op.1),
        &[
            ("found", &found),
            ("expected", &expected),
            ("help", "ldh help numbers"),
        ],
    )
    .expect("08's template")
}
