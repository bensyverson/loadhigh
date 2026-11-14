//! Literal-only locals (rulings ▸ Eighty-first round 2; 03 ▸ Inference): a
//! `let` or `var` with no written type whose initializer is made of
//! literals alone takes its literals' own type at its declaration, the
//! type they take with no context (if_expr.rs ▸ default_scalar): `u8` for
//! `1`, `i8` for `-1`, `u16` for `300`, `fx` for `0.5`, `px` for `200.0`.
//! No later line widens it: every write is held to that type, as a write
//! to a typed local is.
//!
//! What stays here is the declaration's record, for one remedy: a value
//! written to such a local that its type does not hold, a literal
//! (D-LITERAL-RANGE) or a typed value (D-NARROWING), names the type to
//! write at the declaration, and one fix writes it (literal_fix.rs).

use std::collections::{HashMap, HashSet};

use ldh_ir::ast::{Block as IrBlock, Origin, Type};
use ldh_tables::Scalar;

use super::super::resolve::{Res, Slot};
use super::super::stmt::{Block, Pattern, PatternKind};
use super::super::tree::{Expr, ExprKind, Place, PlaceBase};
use super::if_expr::default_scalar;
use super::literal_fix::{Use, Wording};
use super::work::PendingIf;
use super::{Elab, Lit, Val, Work};

/// One literal-only declaration, and what its body writes to it and reads
/// of it, from which the remedy's type and its fix are made at the body's
/// end (literal_fix.rs).
pub(crate) struct LiteralDecl {
    pub(super) ty: Scalar,
    /// The range every value written to it spans, its initializer's
    /// literals first, and its own type's whole range once a step writes
    /// it: integers, or 256ths for a fixed-point local.
    pub(super) range: (i64, i64),
    /// A value written to it that no type of its kind can join (a typed
    /// value of another kind, a write whose type is not known).
    pub(super) unjoinable: bool,
    /// A use a wider type would break or change: a typed write that reads
    /// the local itself (`k += n`), which would meet another type
    /// (D-MIXED-TYPES), or a step, literal or comparison whose value
    /// depends on the type's width ([`width_free`]).
    pub(super) tied: bool,
    pub(super) keyword: &'static str,
    pub(super) name: String,
    pub(super) name_at: Origin,
    pub(super) init: Origin,
    /// Its names that a wider type cannot break: the places written, a
    /// step's reads, a read compared with literals.
    pub(super) covered: HashSet<Origin>,
    /// Each other read, with what it was checked against.
    pub(super) uses: HashMap<Origin, Use>,
    /// The diagnostics whose remedy names its type, by index in the
    /// elaborator's output, in the order reported.
    pub(super) pending: Vec<(usize, Wording)>,
}

impl LiteralDecl {
    /// Joins value `raw` (an integer, or 256ths) into the range.
    pub(super) fn join(&mut self, raw: i64) {
        self.range = (self.range.0.min(raw), self.range.1.max(raw));
    }

    /// Joins literal `l`, or marks the local unjoinable where `l` has no
    /// value of its kind.
    pub(super) fn join_lit(&mut self, l: Lit) {
        match raw_of(l, self.ty) {
            Some(raw) => self.join(raw),
            None => self.unjoinable = true,
        }
    }

    /// Joins every value of type `w`, the type of a typed write.
    fn join_type(&mut self, w: &Work) {
        match w {
            Work::Known(Type::Scalar(s))
                if (s.integer() && self.ty.integer()) || (s.fixed() && self.ty.fixed()) =>
            {
                self.join(s.lo());
                self.join(s.hi());
            }
            // A built-in call the checker folds (`abs(-300)`) is its value.
            Work::IntLit(v) if self.ty.integer() => self.join(*v),
            _ => self.unjoinable = true,
        }
    }
}

/// One body's literal-only locals.
#[derive(Default)]
pub(crate) struct LiteralLocals {
    pub(super) decls: HashMap<Slot, LiteralDecl>,
    /// The local a write being checked gives literals alone, or a step.
    pub(super) writing: Option<Slot>,
    /// The value of a typed write to a literal-only local being checked,
    /// and that local.
    pub(super) typed_write: Option<(Origin, Slot)>,
    /// The type that value took before meeting the local's.
    pub(super) captured: Option<Work>,
    /// The item's bodies already done (an actor's handlers, before its
    /// script, whose span holds theirs): their names are their own
    /// locals', though the resolver numbers them in the script's slots.
    pub(super) done: Vec<Origin>,
}

/// What [`Elab::begin_local_write`] replaced, for
/// [`Elab::end_local_write`].
pub(super) struct WriteMark {
    writing: Option<Slot>,
    typed_write: Option<(Origin, Slot)>,
    captured: Option<Work>,
    typed: Option<Slot>,
    /// Whether the typed write's value is [`width_free`], which a value
    /// the checker folds from literals must be.
    width_free: bool,
}

impl<'a> Elab<'a, '_> {
    /// `b`, a body (a callable's, a handler's, a script, a test), with a
    /// fresh record of its literal-only locals, whose remedies are written
    /// at its end.
    pub(super) fn body_block(&mut self, b: &Block<'a>) -> IrBlock {
        let mut outer = std::mem::take(&mut self.frame.literal);
        self.frame.literal.done = std::mem::take(&mut outer.done);
        let block = self.block(b);
        self.finish_literal_locals(b.origin);
        outer.done = std::mem::take(&mut self.frame.literal.done);
        outer.done.push(b.origin);
        self.frame.literal = outer;
        block
    }

    /// The type of the local `pattern` binds to `v` with no written type,
    /// where `v` is made of literals alone and gives a number: its
    /// literals' own type, recorded for the remedy.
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
                unjoinable: false,
                tied: false,
                keyword: if mutable { "var" } else { "let" },
                name: id.text.to_owned(),
                name_at: self.token_origin(id.span),
                init: v.origin,
                covered: HashSet::new(),
                uses: HashMap::new(),
                pending: Vec::new(),
            };
            self.frame.literal.decls.insert(slot, decl);
        }
        Some(Type::Scalar(ty))
    }

    /// The literal values `e`, a literal-only value, folds to; `rand` of
    /// two literals gives both bounds (rulings ▸ Thirty-third round 2).
    pub(super) fn literals_of(&mut self, e: &Expr<'a>) -> Vec<Lit> {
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

    /// The literal-only local of this body that `place` names bare.
    fn literal_place(&self, place: &Place<'a>) -> Option<Slot> {
        if !place.segs.is_empty() || !matches!(place.base, PlaceBase::Name(_)) {
            return None;
        }
        match self.names.by_origin.get(&place.origin) {
            Some(Res::Local(slot)) if self.frame.literal.decls.contains_key(slot) => Some(*slot),
            _ => None,
        }
    }

    /// Records the write of `value` to `place` before it is checked: where
    /// `place` is a literal-only local, its literals join the local's
    /// range (a step's too: the local and literals, `k = k + 300`, which a
    /// compound assignment of literals is), or the write is typed and its
    /// value's type is captured as it is checked.
    pub(super) fn begin_local_write(&mut self, place: &Place<'a>, value: &Expr<'a>) -> WriteMark {
        let literal = &mut self.frame.literal;
        let mut mark = WriteMark {
            writing: literal.writing.take(),
            typed_write: literal.typed_write.take(),
            captured: literal.captured.take(),
            typed: None,
            width_free: true,
        };
        let Some(slot) = self.literal_place(place) else {
            return mark;
        };
        let fixed = self.literal_decl(slot).ty.fixed();
        let decl = self.literal_decl(slot);
        decl.covered.insert(place.origin);
        mark.width_free = width_free(value, fixed);
        let mut lits = Vec::new();
        if super::stmt_leaves::literal_only(value) {
            lits = self.literals_of(value);
        } else if self.step_of(value, slot) {
            // A step runs in the local's own type, which no later line
            // widens (rulings ▸ Eighty-first round 2), so it may leave any
            // value of that type there: the type named holds them all, and
            // the fix only widens (review rv81 F3: `k = k * 2` holds 200,
            // which the `i8` that 100 and -1 alone would name does not).
            let own = self.literal_decl(slot).ty;
            self.literal_decl(slot).join(own.lo());
            self.literal_decl(slot).join(own.hi());
            let mut stack = vec![value];
            while let Some(x) = stack.pop() {
                match &x.kind {
                    _ if super::stmt_leaves::literal_only(x) => lits.extend(self.literals_of(x)),
                    ExprKind::Unary(_, a) => stack.push(a),
                    ExprKind::Binary(_, a, b) => stack.extend([&**a, &**b]),
                    _ => {
                        self.literal_decl(slot).covered.insert(x.origin);
                    }
                }
            }
        } else {
            if self.reads(value, slot) {
                self.literal_decl(slot).tied = true;
            }
            self.frame.literal.typed_write = Some((value.origin, slot));
            mark.typed = Some(slot);
            return mark;
        }
        let decl = self.literal_decl(slot);
        decl.tied |= !mark.width_free;
        for l in lits {
            decl.join_lit(l);
        }
        self.frame.literal.writing = Some(slot);
        mark
    }

    /// Ends the write [`Self::begin_local_write`] began: a typed write's
    /// value type joins its local's range.
    pub(super) fn end_local_write(&mut self, mark: WriteMark) {
        let literal = &mut self.frame.literal;
        let captured = std::mem::replace(&mut literal.captured, mark.captured);
        literal.writing = mark.writing;
        literal.typed_write = mark.typed_write;
        if let Some(slot) = mark.typed {
            let decl = self.literal_decl(slot);
            match captured {
                Some(w) => {
                    // A built-in call the checker folds is literals too.
                    decl.tied |= matches!(w, Work::IntLit(_)) && !mark.width_free;
                    decl.join_type(&w);
                }
                None => decl.unjoinable = true,
            }
        }
    }

    pub(super) fn literal_decl(&mut self, slot: Slot) -> &mut LiteralDecl {
        self.frame
            .literal
            .decls
            .get_mut(&slot)
            .expect("a literal-only local's record")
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
                ExprKind::Name(_) if self.is_local(x, slot) => reads = true,
                _ => return false,
            }
        }
        reads
    }

    /// Whether `x` is a read of the local at `slot`.
    pub(super) fn is_local(&self, x: &Expr<'_>, slot: Slot) -> bool {
        matches!(x.kind, ExprKind::Name(_))
            && self.names.by_origin.get(&x.origin) == Some(&Res::Local(slot))
    }

    /// Whether `value` reads the local at `slot` anywhere: a name the
    /// resolver gave that slot, within its span.
    fn reads(&self, value: &Expr<'_>, slot: Slot) -> bool {
        let at = value.origin;
        self.names
            .slot_names(at.file.0, slot, at.span.start, at.span.end)
            .iter()
            .any(|o| o.span.end <= at.span.end)
    }

    /// The literal-only local of type `s` that the write being checked
    /// gives literals alone (or a step of it), or whose whole value is
    /// the literal at `at` (a built-in call the checker folds), where
    /// literal `raw` (an integer, or 256ths) refused there is reported;
    /// `raw` joins its range.
    pub(super) fn literal_written(&mut self, raw: i64, s: Scalar, at: Origin) -> Option<Slot> {
        let slot = self
            .frame
            .literal
            .writing
            .or_else(|| self.typed_local_write(at))?;
        let decl = self.frame.literal.decls.get_mut(&slot)?;
        if decl.ty != s {
            return None;
        }
        decl.join(raw);
        Some(slot)
    }
}

/// Whether `e`'s value is the same in every type of its kind that holds
/// it, so that widening the literal-only local it writes or is compared
/// with keeps its meaning (08 rule 5). 04 §6 (Revision 87) names the
/// operators widening changes: a complement (`~k` and `~1`, which flips
/// within its place's or partner's type), a shift, a wrap, a saturation,
/// and `/` or `%` into fixed point (`fixed`, the local's kind). Exact
/// arithmetic, `& | ^`, unary `-` and integer `/` and `%` give one value in
/// any type holding it, and stop the interpreter where the narrower type
/// does not hold it.
pub(super) fn width_free(e: &Expr<'_>, fixed: bool) -> bool {
    use ldh_syntax::ast::{BinOp as B, UnOp};
    let mut stack = vec![e];
    while let Some(x) = stack.pop() {
        match &x.kind {
            ExprKind::Unary(UnOp::BitNot, _) => return false,
            ExprKind::Unary(_, a) => stack.push(a),
            ExprKind::Binary(
                B::Shl | B::Shr | B::SatAdd | B::SatSub | B::WrapAdd | B::WrapSub | B::WrapMul,
                ..,
            ) => return false,
            ExprKind::Binary(B::Div | B::Rem, ..) if fixed => return false,
            ExprKind::Binary(_, a, b) => stack.extend([&**a, &**b]),
            ExprKind::If(c, a, b) => stack.extend([&**c, &**a, &**b]),
            ExprKind::Cast(_, a, _) => stack.push(a),
            ExprKind::Call(c) => {
                stack.extend(c.args.iter().filter_map(super::call_args::written_value))
            }
            _ => {}
        }
    }
    true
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
