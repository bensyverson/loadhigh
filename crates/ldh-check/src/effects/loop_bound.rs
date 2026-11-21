//! D-LOOP-UNBOUNDED's fix for a counted loop (rulings ▸ Hundred-twenty-first
//! round 8; the diagnostics audit ▸ Waiting): a `while` that counts a
//! local from a constant to a constant by a constant step, which nothing
//! else writes, makes at most as many passes as the count reaches, so
//! ` max N` with that count is a bound that never binds. Only the shape
//! read exactly here takes it:
//!
//! - the local is `var i: T = C` (T an integer type, C a literal) earlier
//!   in the loop's block, and no statement between them names `i`;
//! - the condition is `i < K` (or `i > K`), K a literal, alone or one side
//!   of an `&&`;
//! - the body's own statements hold one `i += S` (or `i -= S`), S a literal
//!   from 1, and nothing else in the body writes `i` (an assignment or a
//!   `&i`) or holds a `continue`, which could skip the step;
//! - the last step cannot pass `T`'s range.

use ldh_syntax::TokenKind;
use ldh_syntax::ast::{BinOp, Expr, LitKind, Node, Stmt, StmtKind};

use crate::expr::parse_int;

/// Where to insert ` max N` in `s`, a `while` in a body that may not wait
/// whose earlier siblings in its block are `prior`, and N.
pub(crate) fn counted(prior: &[Stmt<'_>], s: Stmt<'_>) -> Option<(usize, i64)> {
    if s.kind() != StmtKind::While {
        return None;
    }
    let cond = s.syntax().children().find_map(Expr::cast)?;
    let (name, up, limit) = conjuncts(cond).into_iter().find_map(counter_test)?;
    let (ty, start) = declared(prior, name)?;
    let body = s.blocks().next()?;
    let step = step_of(body.stmts().collect(), name, up)?;
    let (min, max) = range(ty)?;
    let count = if up {
        // The last pass starts below `limit`: `limit - 1 + step` must fit.
        if limit - 1 + step > max {
            return None;
        }
        (limit - start + step - 1) / step
    } else {
        if limit + 1 - step < min {
            return None;
        }
        (start - limit + step - 1) / step
    };
    (count >= 1).then_some((cond.syntax().range().1, count))
}

/// `e`'s sides joined by `&&`, or `e` alone.
fn conjuncts(e: Expr<'_>) -> Vec<Expr<'_>> {
    let mut out = Vec::new();
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        match e {
            Expr::Binary(b) if b.op() == Some(BinOp::And) => {
                stack.extend(b.rhs());
                stack.extend(b.lhs());
            }
            e => out.push(e),
        }
    }
    out
}

/// `i < K` as (i, counting up, K); `i > K` as (i, counting down, K).
fn counter_test(e: Expr<'_>) -> Option<(&str, bool, i64)> {
    let Expr::Binary(b) = e else { return None };
    let up = match b.op()? {
        BinOp::Lt => true,
        BinOp::Gt => false,
        _ => return None,
    };
    let (Expr::Name(n), k) = (b.lhs()?, b.rhs()?) else {
        return None;
    };
    Some((n.syntax().text().trim(), up, int(k)?))
}

/// The value of an integer literal.
fn int(e: Expr<'_>) -> Option<i64> {
    match e {
        Expr::Literal(l) if l.kind() == LitKind::Int => parse_int(l.text()),
        _ => None,
    }
}

/// `var name: T = C` among `prior`, with no later statement naming it: T's
/// text and C.
fn declared<'a>(prior: &[Stmt<'a>], name: &str) -> Option<(&'a str, i64)> {
    for (i, s) in prior.iter().enumerate().rev() {
        let Stmt::Var(v) = s else {
            continue;
        };
        if v.name().map(|n| n.text) != Some(name) {
            continue;
        }
        if prior[i + 1..].iter().any(|t| names(t.syntax(), name)) {
            return None;
        }
        let ty = v.ty()?.syntax().text().trim();
        return Some((ty, int(v.value()?)?));
    }
    None
}

/// The step `S` of the one `name += S` (or `-=`) among `stmts`, a loop
/// body's own, where nothing else in the body writes `name` or continues.
fn step_of(stmts: Vec<Stmt<'_>>, name: &str, up: bool) -> Option<i64> {
    let want = if up { BinOp::Add } else { BinOp::Sub };
    let mut step = None;
    for s in &stmts {
        if let Stmt::Assign(a) = s
            && a.place().is_some_and(|p| p.syntax().text().trim() == name)
        {
            if step.is_some() || !a.is_compound() || a.op() != Some(want) {
                return None;
            }
            step = Some(int(a.value()?).filter(|&v| v >= 1)?);
            continue;
        }
        if writes_or_continues(s.syntax(), name) {
            return None;
        }
    }
    step
}

/// Whether a token of `n` is the word `name`.
fn names(n: Node<'_>, name: &str) -> bool {
    tokens(n)
        .iter()
        .any(|(k, t)| *k == TokenKind::Ident && *t == name)
}

/// Whether `n` writes `name` (an assignment to it, or `&name`) or holds a
/// `continue`.
fn writes_or_continues(n: Node<'_>, name: &str) -> bool {
    let toks = tokens(n);
    toks.iter().enumerate().any(|(i, (k, t))| {
        (*k == TokenKind::Ident && *t == "continue")
            || (*k == TokenKind::Ident
                && *t == name
                && (toks.get(i + 1).is_some_and(|(k, _)| k.is_assign_op())
                    || i.checked_sub(1)
                        .is_some_and(|j| toks[j].0 == TokenKind::Amp)))
    })
}

/// `n`'s significant tokens, its descendants' too, as kind and text.
fn tokens(n: Node<'_>) -> Vec<(TokenKind, &str)> {
    n.node
        .tokens()
        .into_iter()
        .filter(|t| !t.kind.is_trivia())
        .map(|t| (t.kind, t.text(n.source)))
        .collect()
}

/// The range of integer type `ty`.
fn range(ty: &str) -> Option<(i64, i64)> {
    Some(match ty {
        "u8" => (0, 255),
        "i8" => (-128, 127),
        "u16" => (0, 65535),
        "i16" => (-32768, 32767),
        _ => return None,
    })
}
