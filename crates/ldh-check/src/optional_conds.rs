//! What a condition rules out, for D-OPTIONAL-UNCHECKED's flow typing
//! (optional_flow.rs; question 223 option (a), rulings ▸ Forty-eighth round
//! 7): the subjects a condition proves are not none when it is true, and
//! when it is false.
//!
//! A subject is a bare name (`b`) or a field path (`self.target`). A test
//! of one is `s != none` (either side), `s.alive` (false for none, as `K.alive`
//! guards a single kind, 03 ▸ Single kinds; question 280), and their
//! negations, `&&`, `||` and parentheses: `a && b` true rules out what
//! either rules out true, false what both rule out false; `||` the dual;
//! `!a` swaps. Nothing else narrows: `f(b)` and `b == c` do not prove `b`
//! exists.
//!
//! This is the seam a condition chain or a `guard` calls (leaf `VFAGKn`):
//! [`rules_out`] of a clause gives what it narrows for what follows.

use ldh_syntax::ast::{BinOp, Expr, LitKind, UnOp};

fn is_none(e: Option<Expr<'_>>) -> bool {
    matches!(e, Some(Expr::Literal(l)) if l.kind() == LitKind::None)
}

/// Whether `e` can be a test's subject: a name, or a field path.
fn subject(e: Option<Expr<'_>>) -> Option<Expr<'_>> {
    match e? {
        Expr::Paren(p) => subject(p.inner()),
        e @ (Expr::Name(_) | Expr::Field(_)) => Some(e),
        _ => None,
    }
}

/// A subject's identity within one condition: its text, with `self.`
/// dropped, so `self.target` and `target` are one.
pub(crate) fn subject_text<'a>(e: Expr<'a>) -> &'a str {
    let t = e.syntax().text().trim();
    t.strip_prefix("self.").unwrap_or(t)
}

/// `s != none` or `s == none` (either side), for D-NEVER-NONE: the side
/// that is not `none`, and whether the operator is `!=`.
pub(crate) fn none_test(b: ldh_syntax::ast::BinExpr<'_>) -> Option<(Expr<'_>, bool)> {
    let ne = match b.op()? {
        BinOp::Ne => true,
        BinOp::Eq => false,
        _ => return None,
    };
    let (l, r) = (b.lhs(), b.rhs());
    let s = if is_none(r) {
        l
    } else if is_none(l) {
        r
    } else {
        None
    };
    Some((s?, ne))
}

/// The operands of the `op` chain `e` is, in source order: `a`, `b`, `c`
/// of `a && b && c`. Iterative, as long as the chain is.
pub(crate) fn chain<'a>(e: Expr<'a>, op: BinOp) -> Vec<Expr<'a>> {
    let mut out = Vec::new();
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        match e {
            Expr::Binary(b) if b.op() == Some(op) => {
                stack.extend(b.rhs());
                stack.extend(b.lhs());
            }
            e => out.push(e),
        }
    }
    out
}

/// Appends to `out` the subjects `cond` proves are not none when it
/// evaluates to `when`. Parentheses, `!` and a chain of one operator are
/// followed iteratively, so a condition as long as the parser allows
/// costs no stack; only operators nested inside one another recurse.
pub(crate) fn rules_out<'a>(cond: Expr<'a>, when: bool, out: &mut Vec<Expr<'a>>) {
    let (mut e, mut when) = (cond, when);
    loop {
        match e {
            Expr::Paren(p) => match p.inner() {
                Some(i) => e = i,
                None => return,
            },
            Expr::Unary(u) if u.op() == Some(UnOp::Not) => match u.operand() {
                Some(o) => {
                    e = o;
                    when = !when;
                }
                None => return,
            },
            _ => break,
        }
    }
    match e {
        Expr::Field(f) if when => {
            if f.name().is_some_and(|w| w.text == "alive")
                && let Some(s) = subject(f.base())
            {
                out.push(s);
            }
        }
        Expr::Binary(b) => match b.op() {
            Some(op @ (BinOp::And | BinOp::Or)) => {
                let operands = chain(e, op);
                if (op == BinOp::And) == when {
                    // Every operand holds (or fails): each one's subjects.
                    for o in operands {
                        rules_out(o, when, out);
                    }
                } else {
                    // Any one may: the subjects all of them rule out.
                    let mut common: Option<Vec<Expr<'a>>> = None;
                    for o in operands {
                        let mut v = Vec::new();
                        rules_out(o, when, &mut v);
                        let next = match common {
                            None => v,
                            Some(mut c) => {
                                c.retain(|x| {
                                    v.iter().any(|y| subject_text(*y) == subject_text(*x))
                                });
                                c
                            }
                        };
                        if next.is_empty() {
                            return;
                        }
                        common = Some(next);
                    }
                    out.extend(common.into_iter().flatten());
                }
            }
            Some(op @ (BinOp::Ne | BinOp::Eq)) if (op == BinOp::Ne) == when => {
                let (l, r) = (b.lhs(), b.rhs());
                let s = match (subject(l), subject(r)) {
                    (Some(s), _) if is_none(r) => Some(s),
                    (_, Some(s)) if is_none(l) => Some(s),
                    _ => None,
                };
                out.extend(s);
            }
            _ => {}
        },
        _ => {}
    }
}
