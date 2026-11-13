//! The untyped top-level `let`s whose value folds exactly from literals,
//! at least one of them fixed-point, and other such `let`s (rulings ▸
//! Fifty-sixth round 2; 04:82): `let C = A + 1000` with `A = 0.0` is the
//! exact 1000, and is that value at each use, judged where a place or a
//! typed partner meets it, never at its declaration. The integer ones are
//! const_values.rs's; a single fixed-point literal stays its literal
//! (items.rs ▸ literal_value), so its text is kept for its own diagnostics.
//!
//! Each `let` is folded once, its reads first, by an explicit stack, so a
//! long chain costs no stack; a `let` met again while its reads are folded
//! is in a cycle and has no value.

use std::collections::{HashMap, HashSet};

use ldh_syntax::Parse;
use ldh_syntax::ast::{BinOp, Expr, ItemKind, LitKind, NameRef, Node, UnOp};

use crate::core_lang::elab::exact::{self, Ratio};

/// A folded value: an integer literal's, or an exact fraction where a
/// fixed-point literal took part.
#[derive(Clone, Copy)]
enum Folded {
    Int(i64),
    Fixed(Ratio),
}

impl Folded {
    fn ratio(self) -> Ratio {
        match self {
            Folded::Int(v) => Ratio::int(v),
            Folded::Fixed(r) => r,
        }
    }
}

/// Each untyped top-level `let` of `files` whose value folds exactly with
/// a fixed-point literal in it, by name, with its value. The first
/// declaration of a name wins (a second is D-MEMBER-TWICE).
pub(super) fn fixed_constants<'a>(
    files: &'a [Parse],
    ints: &crate::const_values::ConstValues<'_>,
) -> HashMap<&'a str, Ratio> {
    let mut lets: HashMap<&str, Expr<'_>> = HashMap::new();
    let mut typed: HashSet<&str> = HashSet::new();
    let mut order = Vec::new();
    for parse in files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Const) {
            let Some(b) = item.binding() else { continue };
            let (Some(name), Some(init)) = (b.name(), b.init()) else {
                continue;
            };
            if lets.contains_key(name.text) || typed.contains(name.text) {
                continue;
            }
            if b.ty().is_some() {
                typed.insert(name.text);
                continue;
            }
            lets.insert(name.text, init);
            order.push(name.text);
        }
    }
    let mut values: HashMap<&str, Folded> = HashMap::new();
    let mut started: HashSet<&str> = HashSet::new();
    for root in order {
        if !started.insert(root) {
            continue;
        }
        let mut stack = vec![(root, reads(lets[root], &lets), 0usize)];
        while let Some(top) = stack.last_mut() {
            if let Some(&d) = top.1.get(top.2) {
                top.2 += 1;
                if started.insert(d) {
                    stack.push((d, reads(lets[d], &lets), 0));
                }
                continue;
            }
            let name = top.0;
            stack.pop();
            let look = |w: &str| match ints.literal(w) {
                Some(v) => Some(Folded::Int(v)),
                None => values.get(w).copied(),
            };
            if let Some(v) = fold(lets[name], &look, 0) {
                values.insert(name, v);
            }
        }
    }
    values
        .into_iter()
        .filter_map(|(name, v)| match v {
            Folded::Fixed(r) => Some((name, r)),
            Folded::Int(_) => None,
        })
        .collect()
}

/// The names of untyped top-level `let`s `e` reads.
fn reads<'a>(e: Expr<'a>, lets: &HashMap<&'a str, Expr<'a>>) -> Vec<&'a str> {
    let n = e.syntax();
    n.node
        .descendants()
        .into_iter()
        .map(|d| Node::new(d, n.source))
        .filter_map(NameRef::cast)
        .filter_map(|r| r.name().map(|w| w.text))
        .filter(|w| lets.contains_key(w))
        .collect()
}

/// The value of `e` as the elaborator folds literals alone (operands_fold.rs):
/// two integers by integer arithmetic, anything with a fixed-point value in
/// it exactly; None for any other operator, a division by zero, a value
/// past 64 bits, a literal past `px`, or a name `look` gives no value.
fn fold(e: Expr<'_>, look: &dyn Fn(&str) -> Option<Folded>, depth: usize) -> Option<Folded> {
    if depth > crate::expr::MAX_EXPR_DEPTH {
        return None;
    }
    match e {
        Expr::Literal(l) => literal(l.kind(), l.text(), false),
        Expr::Paren(p) => fold(p.inner()?, look, depth + 1),
        Expr::Unary(u) if u.op() == Some(UnOp::Neg) => match u.operand()? {
            // Read with its sign: px's least value negates one px lacks.
            Expr::Literal(l) if l.kind() == LitKind::Fixed => literal(l.kind(), l.text(), true),
            x => match fold(x, look, depth + 1)? {
                Folded::Int(v) => v.checked_neg().map(Folded::Int),
                Folded::Fixed(r) => r.neg().ok().map(Folded::Fixed),
            },
        },
        Expr::Name(n) => look(n.name()?.text),
        Expr::Binary(b) => {
            let op = b.op()?;
            let x = fold(b.lhs()?, look, depth + 1)?;
            let y = fold(b.rhs()?, look, depth + 1)?;
            if let (Folded::Int(x), Folded::Int(y)) = (x, y) {
                if !matches!(
                    op,
                    BinOp::Add
                        | BinOp::Sub
                        | BinOp::Mul
                        | BinOp::Div
                        | BinOp::WrapAdd
                        | BinOp::WrapSub
                        | BinOp::WrapMul
                ) {
                    return None;
                }
                return crate::ty::fold(crate::binary::arith_of(op)?, x, y).map(Folded::Int);
            }
            let op = match op {
                BinOp::Add | BinOp::WrapAdd => ldh_tables::BinOp::Add,
                BinOp::Sub | BinOp::WrapSub => ldh_tables::BinOp::Sub,
                BinOp::Mul | BinOp::WrapMul => ldh_tables::BinOp::Mul,
                BinOp::Div => ldh_tables::BinOp::Div,
                _ => return None,
            };
            exact::fold(op, x.ratio(), y.ratio())?
                .ok()
                .map(Folded::Fixed)
        }
        _ => None,
    }
}

/// A numeric literal's value, negated where `negated`; None past `px`.
fn literal(kind: LitKind, text: &str, negated: bool) -> Option<Folded> {
    match kind {
        LitKind::Int => crate::expr::parse_int(text).map(Folded::Int),
        LitKind::Fixed => {
            let text = if negated {
                format!("-{}", text.trim())
            } else {
                text.to_owned()
            };
            // Its nearest 256th (04:82); past px it has none.
            let f = ldh_tables::fixed_literal(text.trim(), ldh_tables::Scalar::Px).ok()?;
            Some(Folded::Fixed(Ratio::of_raw(f.raw)))
        }
        _ => None,
    }
}
