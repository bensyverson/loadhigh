//! `??`, the default operator (rulings ▸ Fifty-first round 12 and 16; the
//! optional-chaining design ▸ P1 (b)): right-associative, between `.. ..=`
//! and the comparisons, the `coal_expr` rule. An operand that is an
//! unparenthesized arithmetic, shift or bitwise expression reads two ways,
//! `p?.hp ?? 0 + 1` as `p?.hp ?? (0 + 1)` or `(p?.hp ?? 0) + 1`, and is
//! D-SYNTAX showing both, at the first operator of a right operand or at
//! the `??` after a left one.

use ldh_diag::{Code, Diagnostic};

use super::Parser;
use super::exprs::range_expr;
use crate::cst::Checkpoint;
use crate::error::{escape_text, found_text};
use crate::syntax_kind::NodeKind as N;
use crate::token::TokenKind as T;

/// The binary operators an operand took outside any bracket, as byte
/// ranges: the first and the last. Only the levels below a range record
/// any for `??` to see (exprs.rs ▸ range_expr).
#[derive(Clone, Copy, Default)]
pub(super) struct Ops {
    first: Option<(usize, usize)>,
    last: Option<(usize, usize)>,
}

impl Ops {
    pub fn add(&mut self, op: (usize, usize)) {
        self.first.get_or_insert(op);
        self.last = Some(op);
    }

    /// These operators followed by `later`'s.
    pub fn then(self, later: Ops) -> Ops {
        Ops {
            first: self.first.or(later.first),
            last: later.last.or(self.last),
        }
    }
}

/// `range ("??" coal)?`. The chain is parsed in a loop, each `??` opening
/// a node that holds the rest, so a long chain costs no recursion.
pub(super) fn coal_expr(p: &mut Parser) {
    let start = p.cur_range().0;
    let cp = p.checkpoint();
    let ops = range_expr(p);
    if p.at(T::QuestionQuestion) {
        chain(p, cp, start, ops);
    }
}

/// An operand that mixes with `??`.
enum Mix {
    /// `a + b ?? c`: the operand, its last operator, and the `??`.
    Left {
        operand: (usize, usize),
        op: (usize, usize),
        qq: (usize, usize),
    },
    /// `a ?? b + c`: the operand before the `??`, the operand, and its
    /// first operator.
    Right {
        before: (usize, usize),
        operand: (usize, usize),
        op: (usize, usize),
    },
}

/// The bytes of an operand that began at `start`: empty where it took no
/// token, as a missing one does.
fn operand_from(p: &Parser, start: usize) -> (usize, usize) {
    (start, p.prev_range(1).1.max(start))
}

fn chain(p: &mut Parser, mut cp: Checkpoint, start: usize, ops: Ops) {
    let mut operand = operand_from(p, start);
    let mut ops = ops;
    let mut mix = None;
    let mut open = 0;
    while p.at(T::QuestionQuestion) && p.wrap_fits(cp) {
        let qq = p.cur_range();
        if let (None, Some(op)) = (&mix, ops.last) {
            mix = Some(Mix::Left { operand, op, qq });
        }
        p.start_at(cp, N::CoalesceExpr);
        open += 1;
        p.bump();
        cp = p.checkpoint();
        let before = operand;
        let start = p.cur_range().0;
        ops = range_expr(p);
        operand = operand_from(p, start);
        if let (None, false, Some(op)) = (&mix, p.at(T::QuestionQuestion), ops.first) {
            mix = Some(Mix::Right {
                before,
                operand,
                op,
            });
        }
    }
    let end = operand.1;
    for _ in 0..open {
        p.finish();
    }
    if let Some(mix) = mix {
        let d = mixed(p, mix, end);
        p.coded(d);
    }
}

/// D-SYNTAX for `mix`, in a chain that ends at byte `end`.
fn mixed(p: &Parser, mix: Mix, end: usize) -> Diagnostic {
    let src = p.source();
    let text = |(a, b): (usize, usize)| src[a..b].trim();
    let (at, first, second, one, two) = match mix {
        Mix::Left { operand, op, qq } => {
            let (l, o, r) = (text(operand), text(op), text((qq.1, end)));
            let x = text((operand.0, op.0));
            let y = text((op.1, operand.1));
            (
                qq,
                o,
                "??",
                format!("({l}) ?? {r}"),
                format!("{x} {o} ({y} ?? {r})"),
            )
        }
        Mix::Right {
            before,
            operand,
            op,
        } => {
            let (l, o, r) = (text(before), text(op), text(operand));
            let head = text((operand.0, op.0));
            let rest = text((op.1, operand.1));
            (
                op,
                "??",
                o,
                format!("{l} ?? ({r})"),
                format!("({l} ?? {head}) {o} {rest}"),
            )
        }
    };
    let found = found_text(text(at), false);
    let expected = format!(
        "parentheses, since {first} and {second} read two ways: {} or {}",
        escape_text(&one),
        escape_text(&two)
    );
    Diagnostic::from_catalog(
        Code::Syntax,
        p.span(at.0, at.1),
        &[
            ("found", &found),
            ("expected", &expected),
            ("help", "ldh help types"),
        ],
    )
    .expect("08's template")
}
