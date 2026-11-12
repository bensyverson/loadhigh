//! The value of each top-level `let` the checker can fold (rulings ▸
//! Fiftieth round 8 and 9, for D-DIVIDE-BY-ZERO, the constant shift count
//! and D-WAIT-ZERO; review rv28 F4): an integer folded from literals and
//! other such `let`s by the arithmetic the checker folds literals with
//! (ty.rs ▸ arith, shift). A value behind a `fn` call, or anything else,
//! is not followed (leaf `ei6pny` evaluates constants at check time). A
//! `let` of a constant cycle has no value here; the cycle is const_cycles.rs's
//! one D-RECURSION, and nothing loops on it. Indexed once per program,
//! before the walk; a use looks its name up.

use std::collections::HashMap;

use ldh_syntax::Parse;
use ldh_syntax::ast::{BinOp, Expr, ItemKind, LitKind, NameRef, Node, UnOp};

use crate::binary::arith_of;
use crate::check::Checker;
use crate::expr::{MAX_EXPR_DEPTH, parse_int};
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::{Ty, arith, shift};

/// Each top-level `let`'s folded value, by name. Boxed, so the value in
/// `check`'s frame, which sits under the whole walk, is one pointer
/// (project/gotchas.md).
#[derive(Default)]
pub(crate) struct ConstValues<'a> {
    // The box is for the frame's size, not the heap.
    #[allow(clippy::box_collection)]
    values: Box<HashMap<&'a str, i64>>,
}

impl ConstValues<'_> {
    pub(crate) fn get(&self, name: &str) -> Option<i64> {
        self.values.get(name).copied()
    }
}

/// The value of `e`, made of integer literals and names `name` gives a
/// value, negated, complemented and folded, or None. `depth` bounds the recursion as the checker's own guard
/// does.
fn fold<'a>(e: Expr<'a>, name: &dyn Fn(NameRef<'a>) -> Option<i64>, depth: usize) -> Option<i64> {
    if depth > MAX_EXPR_DEPTH {
        return None;
    }
    let lit = |v: i64| Ty::IntLit(v);
    match e {
        Expr::Literal(l) if l.kind() == LitKind::Int => parse_int(l.text()),
        Expr::Paren(p) => fold(p.inner()?, name, depth + 1),
        Expr::Unary(u) if u.op() == Some(UnOp::Neg) => {
            fold(u.operand()?, name, depth + 1)?.checked_neg()
        }
        Expr::Unary(u) if u.op() == Some(UnOp::BitNot) => {
            Some(!fold(u.operand()?, name, depth + 1)?)
        }
        Expr::Name(n) => name(n),
        Expr::Binary(b) => {
            let op = b.op()?;
            let x = fold(b.lhs()?, name, depth + 1)?;
            let y = fold(b.rhs()?, name, depth + 1)?;
            let t = match op {
                BinOp::Shl | BinOp::Shr => shift(op == BinOp::Shl, &lit(x), &lit(y)),
                _ => arith(arith_of(op)?, &lit(x), &lit(y)).ok()?,
            };
            match t {
                Ty::IntLit(v) => Some(v),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The names of top-level `let`s `e` reads, any of which its value may
/// need.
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

/// Folds every top-level `let` of `files`, each once, its reads first
/// (iteratively, so a long chain costs no stack); a `let` met again while
/// its reads are folded is in a cycle and has no value.
#[inline(never)]
pub(crate) fn index(files: &[Parse]) -> ConstValues<'_> {
    let mut lets: HashMap<&str, Expr<'_>> = HashMap::new();
    let mut order: Vec<&str> = Vec::new();
    for parse in files {
        for item in parse.file().items() {
            if item.kind != ItemKind::Const {
                continue;
            }
            let Some(b) = item.binding() else { continue };
            let (Some(name), Some(init)) = (b.name(), b.init()) else {
                continue;
            };
            // A name declared twice is D-DECLARED-TWICE; the first is kept.
            if !lets.contains_key(name.text) {
                lets.insert(name.text, init);
                order.push(name.text);
            }
        }
    }
    let mut values: HashMap<&str, i64> = HashMap::new();
    let mut started: std::collections::HashSet<&str> = std::collections::HashSet::new();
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
            let v = {
                let look = |r: NameRef<'_>| r.name().and_then(|w| values.get(w.text).copied());
                fold(lets[name], &look, 0)
            };
            if let Some(v) = v {
                values.insert(name, v);
            }
        }
    }
    ConstValues {
        values: Box::new(values),
    }
}

impl<'a> Checker<'a, '_> {
    /// The value of `e` where it is made of integer literals and top-level
    /// `let`s the checker folds (a name the walk resolved to one), or None.
    #[inline(never)]
    pub(crate) fn const_value(&self, e: Expr<'a>) -> Option<i64> {
        let look = |r: NameRef<'a>| {
            let is_let = matches!(
                self.out.resolutions.get(&self.key(r.0)),
                Some(Resolution::Item(Def::Const))
            );
            if is_let {
                self.consts.get(r.name()?.text)
            } else {
                None
            }
        };
        fold(e, &look, 0)
    }
}
