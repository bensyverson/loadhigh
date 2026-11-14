//! Literal-only locals (rulings ▸ Eighty-first round 2; 03 ▸ Inference): a
//! `let` or `var` with no written type whose initializer is made of
//! literals alone takes its literals' own type at its declaration, the
//! type they take with no context (if_expr.rs ▸ default_scalar): `u8` for
//! `1`, `i8` for `-1`, `u16` for `300`, `fx` for `0.5`, `px` for `200.0`.
//! No later line widens it: every write is held to that type, as a write
//! to a typed local is.
//!
//! What stays here is the declaration's record, for one remedy: a literal
//! written to such a local (`k = 300`, or a step of it, `k += 300`) that
//! its type does not hold is D-LITERAL-RANGE at the write, and its remedy
//! writes the declaration's type, the smallest of the local's kind holding
//! its initializer's literals and that literal, with a fix inserting it.

use std::collections::HashMap;

use ldh_diag::Diagnostic;
use ldh_ir::ast::{Block as IrBlock, Origin, Span, Type};
use ldh_tables::Scalar;

use super::super::resolve::{Res, Slot};
use super::super::stmt::{Block, Pattern, PatternKind};
use super::super::tree::{Expr, ExprKind, Place, PlaceBase};
use super::if_expr::default_scalar;
use super::work::PendingIf;
use super::{Elab, Lit, Val};

/// One literal-only declaration, as the remedy writes it.
pub(crate) struct LiteralDecl {
    ty: Scalar,
    /// The range its initializer's literals span: integers, or 256ths for
    /// a fixed-point local.
    range: (i64, i64),
    keyword: &'static str,
    name: String,
    name_at: Origin,
    init: Origin,
}

/// One body's literal-only locals.
#[derive(Default)]
pub(crate) struct LiteralLocals {
    decls: HashMap<Slot, LiteralDecl>,
    /// The local a write being checked gives literals alone, or a step.
    writing: Option<Slot>,
}

impl<'a> Elab<'a, '_> {
    /// `b`, a body (a callable's, a handler's, a script, a test), with a
    /// fresh record of its literal-only locals.
    pub(super) fn body_block(&mut self, b: &Block<'a>) -> IrBlock {
        self.frame.literal = LiteralLocals::default();
        self.block(b)
    }

    /// The type of the local `pattern` binds to `v` with no written type,
    /// where `v` is made of literals alone and gives a number: its
    /// literals' own type, recorded for [`Self::declared_type_remedy`].
    pub(super) fn literal_local_type(
        &mut self,
        pattern: &Pattern<'a>,
        v: &Expr<'a>,
        mutable: bool,
    ) -> Option<Type> {
        let PatternKind::Name(id) = &pattern.kind else {
            return None;
        };
        if !super::stmt_leaves::literal_only(v) {
            return None;
        }
        let lits = self.literals_of(v);
        let ty = default_scalar(&lits)?;
        let range = lits
            .iter()
            .filter_map(|l| raw_of(*l, ty))
            .fold(None, |r: Option<(i64, i64)>, v| {
                Some(r.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v))))
            })?;
        if let Some(slot) = self.binder_slot(*id) {
            let decl = LiteralDecl {
                ty,
                range,
                keyword: if mutable { "var" } else { "let" },
                name: id.text.to_owned(),
                name_at: self.token_origin(id.span),
                init: v.origin,
            };
            self.frame.literal.decls.insert(slot, decl);
        }
        Some(Type::Scalar(ty))
    }

    /// The literal values `e`, a literal-only value, folds to; `rand` of
    /// two literals gives both bounds (rulings ▸ Thirty-third round 2).
    fn literals_of(&mut self, e: &Expr<'a>) -> Vec<Lit> {
        if let ExprKind::Call(c) = &e.kind
            && super::stmt_leaves::is_rand(c)
        {
            let mut out = Vec::new();
            for a in &c.args {
                if let Some(x) = super::call_args::written_value(a) {
                    out.extend(self.literals_of(x));
                }
            }
            return out;
        }
        let quiet = std::mem::replace(&mut self.quiet, true);
        let v = self.synth(e);
        self.quiet = quiet;
        match v {
            Val::Lit { lit, .. } => vec![lit],
            Val::Set(s) => s.values.clone(),
            Val::Pending(p) => PendingIf::literals_of(&p.then, &p.otherwise),
            _ => Vec::new(),
        }
    }

    /// The literal-only local `place` writes, where `value` is literals
    /// alone or a step of it (the local and literals, `k = k + 300`, which
    /// a compound assignment of literals is).
    pub(super) fn literal_write(&self, place: &Place<'a>, value: &Expr<'a>) -> Option<Slot> {
        if !place.segs.is_empty() || !matches!(place.base, PlaceBase::Name(_)) {
            return None;
        }
        let Some(Res::Local(slot)) = self.names.by_origin.get(&place.origin) else {
            return None;
        };
        let literal = super::stmt_leaves::literal_only(value) || self.step_of(value, *slot);
        (literal && self.frame.literal.decls.contains_key(slot)).then_some(*slot)
    }

    /// Whether `value` is a step of the local at `slot`: that local and
    /// literals alone, joined by operators, reading the local.
    fn step_of(&self, value: &Expr<'_>, slot: Slot) -> bool {
        let mut reads = false;
        let mut stack = vec![value];
        while let Some(x) = stack.pop() {
            match &x.kind {
                ExprKind::Lit(..) | ExprKind::Folded(_) => {}
                ExprKind::Unary(_, a) => stack.push(a),
                ExprKind::Binary(_, a, b) => {
                    stack.push(a);
                    stack.push(b);
                }
                ExprKind::Name(_)
                    if self.names.by_origin.get(&x.origin) == Some(&Res::Local(slot)) =>
                {
                    reads = true;
                }
                _ => return false,
            }
        }
        reads
    }

    /// Marks the write to `slot` as being checked, returning the mark it
    /// replaces, which [`Self::end_literal_write`] puts back.
    pub(super) fn begin_literal_write(&mut self, slot: Option<Slot>) -> Option<Slot> {
        std::mem::replace(&mut self.frame.literal.writing, slot)
    }

    pub(super) fn end_literal_write(&mut self, before: Option<Slot>) {
        self.frame.literal.writing = before;
    }

    /// D-LITERAL-RANGE `d`, at a literal of value `raw` (an integer, or
    /// 256ths where `s` is fixed point) that `s` does not hold: where it
    /// is written to a literal-only local of type `s`, the remedy writes
    /// the declaration's type, and the fix inserts it.
    pub(super) fn declared_type_remedy(&self, d: Diagnostic, raw: i64, s: Scalar) -> Diagnostic {
        let Some(decl) = self
            .frame
            .literal
            .writing
            .and_then(|slot| self.frame.literal.decls.get(&slot))
        else {
            return d;
        };
        let range = (decl.range.0.min(raw), decl.range.1.max(raw));
        let Some(t) = scalar_holding(decl.ty, range).filter(|t| decl.ty == s && *t != s) else {
            return d;
        };
        let at = decl.name_at;
        let line = self.span(at.file.0, at.span).line;
        let remedy = format!(
            "write the type at :{line}: {} {}: {} = {} (ldh fix writes it), or use a smaller value",
            decl.keyword,
            decl.name,
            t.name(),
            self.text(decl.init)
        );
        let end = Span {
            start: at.span.end,
            end: at.span.end,
        };
        let insert = format!(": {}", t.name());
        let d = d.with_remedy(remedy);
        match d.clone().with_fix(self.span(at.file.0, end), "", insert) {
            Ok(fixed) => fixed,
            Err(_) => d,
        }
    }
}

/// Literal `l` as a value of `ty`'s kind: an integer, or 256ths.
fn raw_of(l: Lit, ty: Scalar) -> Option<i64> {
    if ty.integer() {
        l.int()
    } else {
        match (l.int(), l.ratio()) {
            (Some(v), _) => v.checked_mul(256),
            (None, Some(r)) => Some(r.fixed().raw),
            _ => None,
        }
    }
}

/// The smallest type of `like`'s kind holding `range`: an integer type,
/// unsigned where nothing is negative, or `fx` then `px`.
fn scalar_holding(like: Scalar, (lo, hi): (i64, i64)) -> Option<Scalar> {
    let widths: &[Scalar] = if !like.integer() {
        &[Scalar::Fx, Scalar::Px]
    } else if lo >= 0 {
        &[Scalar::U8, Scalar::U16, Scalar::U32]
    } else {
        &[Scalar::I8, Scalar::I16, Scalar::I32]
    };
    widths
        .iter()
        .copied()
        .find(|s| s.lo() <= lo && hi <= s.hi())
}
