//! The value of each top-level `let` the checker can fold (rulings ▸
//! Fiftieth round 8 and 9, for D-DIVIDE-BY-ZERO, the constant shift count
//! and D-WAIT-ZERO; review rv28 F4): an integer folded from literals and
//! other such `let`s by the arithmetic the checker folds literals with
//! (ty.rs ▸ arith, shift), in each operation's result type: a `let` that
//! declares an integer type holds its value wrapped in that type, and an
//! operation on it wraps in the type 04 §6 gives the result (review rv29
//! F2), so `let S: u8 = Z + 10` with `Z: u8 = 250` is 4. A `let` whose
//! whole value is a fixed-point zero is 0 too, for D-DIVIDE-BY-ZERO
//! (review rv29 F6), and stays fixed-point: a constant folded from it is a
//! fixed-point value, never an integer literal (review rv43 M2), so
//! `let C = A + 1` with `A = 0.0` is 1.0. A value behind a `fn` call, or anything else,
//! is not followed (leaf `ei6pny` evaluates constants at check time). A
//! `let` of a constant cycle has no value here; the cycle is const_cycles.rs's
//! one D-RECURSION, and nothing loops on it. Indexed once per program,
//! before the walk; a use looks its name up.

use std::collections::HashMap;

use ldh_diag::Code;

use ldh_syntax::Parse;
use ldh_syntax::ast::{BinOp, Expr, ItemKind, LitKind, NameRef, Node, UnOp};

use crate::binary::arith_of;
use crate::check::Checker;
use crate::expr::{MAX_EXPR_DEPTH, parse_int};
use crate::literal_scan::{Lit, literal};
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::{IntTy, Ty, arith, shift};

/// A folded value: exact for a literal, or of an integer type, in its
/// range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Value {
    v: i64,
    ty: Option<IntTy>,
    /// An operation in it overflowed its typed result (question 401).
    overflow: bool,
    /// A fixed-point value, whole, folded from a fixed-point zero: `v` is
    /// its value, and it is no integer (review rv43 M2).
    fixed: bool,
}

impl Value {
    fn lit(v: i64) -> Value {
        Value {
            v,
            ty: None,
            overflow: false,
            fixed: false,
        }
    }

    fn fixed(v: i64) -> Value {
        Value {
            fixed: true,
            ..Value::lit(v)
        }
    }

    /// As the checker types it: a literal, or its integer type.
    fn ty(self) -> Ty {
        self.ty.map_or(Ty::IntLit(self.v), Ty::Int)
    }
}

/// `v` wrapped in `t`, two's complement (04 §6: integer overflow wraps).
pub(crate) fn wrap(v: i64, t: IntTy) -> i64 {
    let bits = u32::from(t.bits);
    let m = 1i64 << bits;
    let low = v.rem_euclid(m);
    if t.signed && low > t.max() {
        low - m
    } else {
        low
    }
}

/// The value of type `t` the exact result `v` is: wrapped where `t` is an
/// integer type, as is where it is a literal; None for any other type.
fn typed(v: i64, t: Ty) -> Option<Value> {
    match t {
        Ty::IntLit(x) => Some(Value::lit(x)),
        Ty::Int(t) => Some(Value {
            v: wrap(v, t),
            ty: Some(t),
            overflow: false,
            fixed: false,
        }),
        _ => None,
    }
}

/// Each top-level `let`'s folded value, by name. Boxed, so the value in
/// `check`'s frame, which sits under the whole walk, is one pointer
/// (project/gotchas.md).
#[derive(Default)]
pub(crate) struct ConstValues<'a> {
    // The box is for the frame's size, not the heap.
    maps: Box<Maps<'a>>,
}

#[derive(Default)]
struct Maps<'a> {
    values: HashMap<&'a str, Value>,
    /// The untyped `let`s of integer literals, each its literal at each use
    /// (rulings ▸ Fifty-second round 4 (8), question 380 (a)); a typed
    /// `let`'s value has its type, and a fixed-point zero, held as 0, is no
    /// integer literal.
    literal: std::collections::HashSet<&'a str>,
    /// The untyped `let`s of one fixed-point literal, each that literal at
    /// each use (question 380 (a); review rv37 F1), and those folded from
    /// a fixed-point zero, fixed-point values (review rv43 M2).
    fixed: std::collections::HashSet<&'a str>,
    /// Each of `fixed`'s values in 256ths, by which a use is held to its
    /// place's range (review rv44): a one-literal `let`'s literal rounded
    /// (04 §6, Revision 94; `i64::MAX` past `px`), a folded one's whole
    /// value ×256.
    fixed_nums: HashMap<&'a str, i64>,
    /// Each top-level `let` whose folded value overflowed (question 401),
    /// with the integer type its fold overflowed in: the elaborator's
    /// D-LITERAL-RANGE at the `let`, as `constant_overflow` is today's.
    overflows: HashMap<&'a str, IntTy>,
}

impl<'a> ConstValues<'a> {
    /// Each typed top-level `let` of an integer type the checker folds,
    /// with its value (`let SH: u8 = 8`).
    pub(crate) fn typed_integers(&self) -> impl Iterator<Item = (&'a str, i64)> + '_ {
        self.maps
            .values
            .iter()
            .filter(|(_, v)| v.ty.is_some() && !v.fixed)
            .map(|(name, v)| (*name, v.v))
    }

    /// Each top-level `let` the checker folds to zero, an integer or a
    /// fixed-point zero, typed or not: a constant zero divisor (rulings ▸
    /// Fiftieth round 8).
    pub(crate) fn zeros(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.maps
            .values
            .iter()
            .filter(|(_, v)| v.v == 0)
            .map(|(name, _)| *name)
    }

    /// Each top-level `let` whose folded value overflows an integer `+`,
    /// `-`, `*` or `/`'s type, with that type (question 401, provisional).
    pub(crate) fn overflows(&self) -> impl Iterator<Item = (&'a str, IntTy)> + '_ {
        self.maps.overflows.iter().map(|(name, t)| (*name, *t))
    }
}

impl ConstValues<'_> {
    fn value(&self, name: &str) -> Option<Value> {
        self.maps.values.get(name).copied()
    }

    /// The value of `name`, an untyped top-level `let` of integer literals
    /// the checker folds; None for any other.
    pub(crate) fn literal(&self, name: &str) -> Option<i64> {
        if !self.maps.literal.contains(name) {
            return None;
        }
        self.value(name)
            .filter(|v| v.ty.is_none() && !v.fixed)
            .map(|v| v.v)
    }

    /// Whether `name` is an untyped top-level `let` of one fixed-point
    /// literal, or folded from a fixed-point zero.
    pub(crate) fn fixed_literal(&self, name: &str) -> bool {
        self.maps.fixed.contains(name)
    }

    /// The value in 256ths of `name`, a fixed-point `let` (`fixed_literal`)
    /// whose value the checker knows; None for any other.
    fn fixed_num(&self, name: &str) -> Option<i64> {
        self.maps.fixed_nums.get(name).copied()
    }
}

/// The value of `e`, made of integer literals and names `name` gives a
/// value, negated, complemented and folded, each operation in its result
/// type, or None. `depth` bounds the recursion as the checker's own guard
/// does.
fn fold<'a>(
    e: Expr<'a>,
    name: &dyn Fn(NameRef<'a>) -> Option<Value>,
    depth: usize,
) -> Option<Value> {
    if depth > MAX_EXPR_DEPTH {
        return None;
    }
    match e {
        Expr::Literal(l) if l.kind() == LitKind::Int => parse_int(l.text()).map(Value::lit),
        Expr::Paren(p) => fold(p.inner()?, name, depth + 1),
        Expr::Unary(u) if u.op() == Some(UnOp::Neg) => {
            let x = fold(u.operand()?, name, depth + 1)?;
            // A typed negation's result type is not folded here.
            let v = x.ty.is_none().then(|| x.v.checked_neg())??;
            Some(Value { v, ..x })
        }
        Expr::Unary(u) if u.op() == Some(UnOp::BitNot) => {
            // Exact on a literal (a declared type flips it within that
            // type, let_value's wrap: Fifty-second round 8), in its type
            // on a typed value; no fixed-point value has bits to flip.
            let x = fold(u.operand()?, name, depth + 1)?;
            if x.fixed {
                return None;
            }
            match x.ty {
                None => Some(Value::lit(!x.v)),
                Some(t) => typed(!x.v, Ty::Int(t)),
            }
        }
        Expr::Name(n) => name(n),
        Expr::Binary(b) => {
            let op = b.op()?;
            let x = fold(b.lhs()?, name, depth + 1)?;
            let y = fold(b.rhs()?, name, depth + 1)?;
            if x.fixed || y.fixed {
                return fixed_op(op, x, y);
            }
            match op {
                BinOp::Shl | BinOp::Shr => {
                    let left = op == BinOp::Shl;
                    let t = shift(left, &x.ty(), &y.ty());
                    let n = u32::try_from(y.v).ok()?;
                    match t {
                        Ty::IntLit(v) => Some(Value::lit(v)),
                        // Bits shifted past the type's width are dropped; a
                        // value of at most 32 bits keeps its low ones in an
                        // i64's.
                        Ty::Int(it) if left => {
                            let v = if n >= u32::from(it.bits) {
                                0
                            } else {
                                x.v.wrapping_shl(n)
                            };
                            typed(v, t)
                        }
                        t => typed(
                            x.v.checked_shr(n).unwrap_or(if x.v < 0 { -1 } else { 0 }),
                            t,
                        ),
                    }
                }
                _ => {
                    let (x, y) = partner_flipped(b, x, y);
                    let a = match op {
                        BinOp::SatAdd | BinOp::SatSub => crate::ty::Arith::Saturating,
                        op => arith_of(op)?,
                    };
                    let t = arith(a, &x.ty(), &y.ty()).ok()?;
                    match (t, op) {
                        (Ty::IntLit(v), _) => Some(Value::lit(v)),
                        // Saturating, at its type's bounds (review rv32's
                        // SUSPECTED: `0 +| 3` was no constant).
                        (Ty::Int(it), BinOp::SatAdd | BinOp::SatSub) => {
                            let exact = if op == BinOp::SatAdd {
                                x.v.checked_add(y.v)?
                            } else {
                                x.v.checked_sub(y.v)?
                            };
                            Some(Value {
                                v: exact.clamp(it.min(), it.max()),
                                ty: Some(it),
                                overflow: x.overflow || y.overflow,
                                fixed: false,
                            })
                        }
                        (t, _) => {
                            let exact = crate::ty::fold(a, x.v, y.v)?;
                            let mut r = typed(exact, t)?;
                            let checked =
                                matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div);
                            r.overflow = x.overflow || y.overflow || (checked && r.v != exact);
                            Some(r)
                        }
                    }
                }
            }
        }
        _ => None,
    }
}

/// `x op y` where either is a fixed-point value and neither has an integer
/// type: a fixed-point literal's arithmetic, kept only while it is exact in
/// whole numbers (`+`, `-`, `*`, and a `/` that divides evenly). None for
/// any other, which is no constant here.
fn fixed_op(op: BinOp, x: Value, y: Value) -> Option<Value> {
    if x.ty.is_some() || y.ty.is_some() {
        return None;
    }
    let v = match op {
        BinOp::Add => x.v.checked_add(y.v)?,
        BinOp::Sub => x.v.checked_sub(y.v)?,
        BinOp::Mul => x.v.checked_mul(y.v)?,
        BinOp::Div if y.v != 0 && x.v.checked_rem(y.v)? == 0 => x.v / y.v,
        _ => return None,
    };
    Some(Value::fixed(v))
}

/// The operands `x` and `y` of `b`, a literal `~` beside a typed partner
/// flipped within the partner's type, as the checker types it
/// (complement.rs ▸ complement_partners; 04 §6, Revision 84).
fn partner_flipped(b: ldh_syntax::ast::BinExpr<'_>, x: Value, y: Value) -> (Value, Value) {
    use crate::complement::{flipped, is_complement};
    let flip = |e: Option<Expr<'_>>, lit: Value, partner: Value| match (lit.ty, partner.ty) {
        (None, Some(t)) if e.is_some_and(is_complement) => Value::lit(flipped(lit.v, t)),
        _ => lit,
    };
    (flip(b.lhs(), x, y), flip(b.rhs(), y, x))
}

/// The value of top-level `let` `init`, declared with `written` (its
/// type's text, if any), given its reads' values: wrapped in a declared
/// integer type, and the fixed-point 0 for a fixed-point zero.
fn let_value<'a>(
    init: Expr<'a>,
    written: Option<&str>,
    name: &dyn Fn(NameRef<'a>) -> Option<Value>,
) -> Option<Value> {
    if matches!(literal(init, false), Some(Lit::Fixed(0, _))) {
        return Some(Value::fixed(0));
    }
    let v = fold(init, name, 0)?;
    match written.and_then(int_named) {
        // A fixed-point value is no integer to wrap.
        Some(_) if v.fixed => None,
        Some(t) => Some(Value {
            v: wrap(v.v, t),
            ty: Some(t),
            overflow: v.overflow,
            fixed: false,
        }),
        None => Some(v),
    }
}

/// The integer type a written type names, if it names one.
fn int_named(text: &str) -> Option<IntTy> {
    Some(match text.trim() {
        "u8" => IntTy::U8,
        "i8" => IntTy::I8,
        "u16" => IntTy::U16,
        "i16" => IntTy::I16,
        "u32" => IntTy::U32,
        "i32" => IntTy::I32,
        _ => return None,
    })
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
    let mut types: HashMap<&str, &str> = HashMap::new();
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
                if let Some(t) = b.ty() {
                    types.insert(name.text, t.0.text());
                }
                order.push(name.text);
            }
        }
    }
    let mut values: HashMap<&str, Value> = HashMap::new();
    let mut overflows: HashMap<&str, IntTy> = HashMap::new();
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
            let (v, over) = {
                let look = |r: NameRef<'_>| r.name().and_then(|w| values.get(w.text).copied());
                let v = let_value(lets[name], types.get(name).copied(), &look);
                // The type the fold overflowed in, not the `let`'s: `A + 100`
                // in a `u16` `let` overflows `u8` (review rv32 F2).
                let over = match v
                    .filter(|v| v.overflow)
                    .and_then(|_| fold(lets[name], &look, 0))
                {
                    Some(Value {
                        ty: Some(t),
                        overflow: true,
                        ..
                    }) => Some(t),
                    _ => None,
                };
                (v, over)
            };
            if let Some(t) = over {
                overflows.insert(name, t);
            }
            // A value that overflowed is reported at its `let` (question
            // 401) and is no constant: its uses judge nothing by it, so one
            // cause draws one diagnostic.
            if let Some(v) = v.filter(|v| !v.overflow) {
                values.insert(name, v);
            }
        }
    }
    // An untyped `let` is fixed-point if it is one fixed-point literal or
    // folds from a fixed-point zero, else a candidate integer literal.
    let (fixed, literal): (std::collections::HashSet<&str>, _) = lets
        .iter()
        .filter(|(name, _)| !types.contains_key(*name))
        .map(|(name, _)| *name)
        .partition(|name| {
            matches!(literal(lets[name], false), Some(Lit::Fixed(..)))
                || values.get(name).is_some_and(|v| v.fixed)
        });
    let fixed_nums = fixed
        .iter()
        .filter_map(|&name| {
            let num = match crate::literal_scan::literal(lets[name], false) {
                Some(Lit::Fixed(n, _)) => n,
                _ => values.get(name)?.v.saturating_mul(256),
            };
            Some((name, num))
        })
        .collect();
    ConstValues {
        maps: Box::new(Maps {
            values,
            literal,
            fixed,
            fixed_nums,
            overflows,
        }),
    }
}

impl<'a> Checker<'a, '_> {
    /// The type top-level `let` `name` has where it is read: its written
    /// type, or, untyped and folded from integer literals, its literal,
    /// which adapts as a literal does (rulings ▸ Fifty-second round 4 (8),
    /// question 380 (a)), or of maps, their handles' array (map_types.rs).
    #[inline(never)]
    pub(crate) fn const_type(&self, name: &str) -> Ty {
        match self.syms.global(name) {
            Some(Ty::Unknown) | None if self.consts.fixed_literal(name) => Ty::FixedLit,
            Some(Ty::Unknown) | None if let Some(t) = self.map_array_ty(name) => t,
            Some(Ty::Unknown) | None => self.consts.literal(name).map_or(Ty::Unknown, Ty::IntLit),
            Some(t) => t.clone(),
        }
    }

    /// D-LITERAL-RANGE at `init`, top-level `let` `name`'s initializer,
    /// where an integer `+`, `-`, `*` or `/` the checker folds there does
    /// not fit its type (question 401, provisional: the run would stop at
    /// its first read). `let B: u8 = A + A` with `A: u8 = 200`.
    #[inline(never)]
    pub(crate) fn constant_overflow(&mut self, init: Expr<'a>, name: &str) {
        let Some(Value {
            ty: Some(t),
            overflow: true,
            ..
        }) = self.typed_const_value(init)
        else {
            return;
        };
        let place = format!("let {name}");
        let (max, ty) = (t.max().to_string(), t.to_string());
        let (start, end) = init.syntax().range();
        let d = self
            .diagnostic(
                Code::LiteralRange,
                start,
                end,
                &[
                    ("value", init.syntax().text().trim()),
                    ("ty", &ty),
                    ("max", &max),
                    ("place", &place),
                ],
            )
            .with_remedy(format!(
                "use smaller values, or cast the operands to a wider type than {ty} first"
            ));
        crate::shadow::judge_site(&mut self.out.diags, d);
    }

    /// The value of `e` where it is made of integer literals and top-level
    /// `let`s the checker folds (a name the walk resolved to one), or None.
    #[inline(never)]
    pub(crate) fn const_value(&self, e: Expr<'a>) -> Option<i64> {
        self.typed_const_value(e).map(|v| v.v)
    }

    /// The value in 256ths of `e` where it is a name the walk resolved to a
    /// fixed-point top-level `let` whose value the checker knows, or None.
    /// An expression of such names is not folded here.
    #[inline(never)]
    pub(crate) fn fixed_const_num(&self, e: Expr<'a>) -> Option<i64> {
        let Expr::Name(r) = e else { return None };
        let is_let = matches!(
            self.out.resolutions.get(&self.key(r.0)),
            Some(Resolution::Item(Def::Const))
        );
        is_let.then(|| self.consts.fixed_num(r.name()?.text))?
    }

    fn typed_const_value(&self, e: Expr<'a>) -> Option<Value> {
        let look = |r: NameRef<'a>| {
            let is_let = matches!(
                self.out.resolutions.get(&self.key(r.0)),
                Some(Resolution::Item(Def::Const))
            );
            if is_let {
                self.consts.value(r.name()?.text)
            } else {
                None
            }
        };
        fold(e, &look, 0)
    }
}
