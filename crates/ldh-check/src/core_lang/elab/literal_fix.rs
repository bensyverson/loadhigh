//! The remedy that writes a literal-only local's type at its declaration
//! (infer_locals.rs; rulings ▸ Eighty-first round 2), and its fix.
//!
//! A value written to such a local that its type does not hold, a literal
//! (D-LITERAL-RANGE) or a typed value (D-NARROWING), names the smallest
//! type of the local's kind holding every value written to it anywhere in
//! its body, its initializer's literals first, and the whole of its own
//! type where a step writes it, since a step may leave any value of that
//! type (review rv81 F3): `write the type at :2: var k: i16 = 1`. Each such diagnostic of one declaration names that one
//! type, and the first carries the one fix inserting it, so that applying
//! every fix writes one annotation (review rv79 F1).
//!
//! The fix is offered only where the wider type breaks no other line: each
//! name of the local must be a place written, a step's read, a read
//! compared with literals (whose literals join the type), or a read
//! checked against a type that holds the wider one (`let m: u16 = k`).
//! Any other use (`let m: u8 = k`, `&k` passed `inout`, `k + n`, a typed
//! write reading the local, `k += n`) ties the local to its type: the
//! remedy still names the type, with no fix (08 rule 5: a fix never
//! changes meaning silently). So does a step, a literal written or a
//! literal compared whose value the wider type would change (`k << 1`,
//! `~k`, `k == ~0`; infer_locals.rs ▸ width_free).

use ldh_diag::Diagnostic;
use ldh_ir::ast::{Origin, Span, Type};
use ldh_syntax::ast::BinOp;
use ldh_tables::Scalar;

use super::super::resolve::Slot;
use super::super::tree::{Expr, ExprKind};
use super::{Elab, Reported, Val, Want};

/// What a read of a literal-only local was checked against.
#[derive(Clone, Debug)]
pub(crate) enum Use {
    /// A place of this number type.
    Holds(Scalar),
    /// Any integer, or any unsigned one.
    Integer { unsigned: bool },
    /// Anything else: no expected type (an operand), or not a number.
    Other,
}

impl Use {
    fn of(want: &Want) -> Use {
        match want {
            Want::Exactly(Type::Scalar(s), _) => Use::Holds(*s),
            Want::Integer(_) => Use::Integer { unsigned: false },
            Want::Unsigned(_) => Use::Integer { unsigned: true },
            _ => Use::Other,
        }
    }

    /// Whether a value of type `t` meets this use.
    fn takes(&self, t: Scalar) -> bool {
        match self {
            Use::Holds(w) => holds(*w, t),
            Use::Integer { unsigned } => t.integer() && !(*unsigned && t.signed()),
            Use::Other => false,
        }
    }
}

/// How a diagnostic's remedy goes on after naming the type.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Wording {
    /// D-LITERAL-RANGE: `…, or use a smaller value`.
    Range,
    /// D-NARROWING: `…, or ` and its cast remedy.
    Narrowing,
}

impl<'a> Elab<'a, '_> {
    /// Notes `e`, checked against `want`, where it is a read of a
    /// literal-only local, or a comparison of one with literals.
    #[inline(never)]
    pub(super) fn note_local_use(&mut self, e: &Expr<'a>, want: &Want) {
        if self.quiet || self.frame.literal.decls.is_empty() {
            return;
        }
        match &e.kind {
            ExprKind::Name(_) => {
                if let Some(slot) = self.literal_local_read(e) {
                    let decl = self.literal_decl(slot);
                    decl.uses.entry(e.origin).or_insert_with(|| Use::of(want));
                }
            }
            ExprKind::Binary(
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge,
                l,
                r,
            ) => {
                for (a, b) in [(&**l, &**r), (&**r, &**l)] {
                    if let Some(slot) = self.literal_local_read(a)
                        && super::stmt_leaves::literal_only(b)
                    {
                        let lits = self.literals_of(b);
                        let decl = self.literal_decl(slot);
                        // `k == ~0` compares with 255 in a `u8`, 65,535 in
                        // a `u16`.
                        decl.tied |= !super::infer_locals::width_free(b, decl.ty.fixed());
                        decl.covered.insert(a.origin);
                        for l in lits {
                            decl.join_lit(l);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// The literal-only local of this body that `e` reads by name.
    fn literal_local_read(&self, e: &Expr<'_>) -> Option<Slot> {
        let ExprKind::Name(_) = e.kind else {
            return None;
        };
        match self.names.by_origin.get(&e.origin) {
            Some(super::super::resolve::Res::Local(slot))
                if self.frame.literal.decls.contains_key(slot) =>
            {
                Some(*slot)
            }
            _ => None,
        }
    }

    /// Captures `v`, the value at `at` before it meets its want, where it
    /// is the value of the typed write to a literal-only local being
    /// checked.
    #[inline(never)]
    pub(super) fn capture_local_write(&mut self, at: Origin, v: &Val) {
        if self.frame.literal.typed_write.map(|(o, _)| o) == Some(at) {
            self.frame.literal.captured = Some(v.work());
        }
    }

    /// The literal-only local whose typed write has its value at `at`.
    pub(super) fn typed_local_write(&self, at: Origin) -> Option<Slot> {
        self.frame
            .literal
            .typed_write
            .and_then(|(o, slot)| (o == at).then_some(slot))
    }

    /// Reports `d`; where it is refused at a write to the literal-only
    /// local `local`, its remedy names that local's type once the body is
    /// done ([`Self::finish_literal_locals`]).
    pub(super) fn report_local(
        &mut self,
        d: Diagnostic,
        local: Option<(Slot, Wording)>,
    ) -> Reported {
        let before = self.out.diags.len();
        let why = self.report(d);
        if let Some((slot, wording)) = local
            && self.out.diags.len() > before
        {
            self.literal_decl(slot).pending.push((before, wording));
        }
        why
    }

    /// Writes each literal-only local's remedy, and its one fix, into the
    /// diagnostics refused at writes to it in the body at `body`.
    pub(super) fn finish_literal_locals(&mut self, body: Origin) {
        let decls = std::mem::take(&mut self.frame.literal.decls);
        for (slot, decl) in &decls {
            if decl.pending.is_empty() || decl.unjoinable {
                continue;
            }
            let Some(t) = scalar_holding(decl.ty, decl.range).filter(|t| *t != decl.ty) else {
                continue;
            };
            let fixable = !decl.tied && self.uses_take(*slot, decl, t, body);
            let at = decl.name_at;
            let line = self.span(at.file.0, at.span).line;
            let named = format!(
                "write the type at :{line}: {} {}: {} = {}{}",
                decl.keyword,
                decl.name,
                t.name(),
                self.text(decl.init),
                if fixable { " (ldh fix writes it)" } else { "" }
            );
            let end = self.span(
                at.file.0,
                Span {
                    start: at.span.end,
                    end: at.span.end,
                },
            );
            for (i, (index, wording)) in decl.pending.iter().enumerate() {
                let d = &mut self.out.diags[*index];
                let remedy = match wording {
                    Wording::Range => format!("{named}, or use a smaller value"),
                    Wording::Narrowing => {
                        format!("{named}, or {}", d.remedy.as_deref().unwrap_or("cast"))
                    }
                };
                let with = d.clone().with_remedy(remedy);
                *d = if fixable && i == 0 {
                    match with
                        .clone()
                        .with_fix(end.clone(), "", format!(": {}", t.name()))
                    {
                        Ok(fixed) => fixed,
                        Err(_) => with,
                    }
                } else {
                    with
                };
            }
        }
    }

    /// Whether every name of the local at `slot` in the body at `body`
    /// takes type `t`: a place written, a step's read, a read compared
    /// with literals, or a read checked against a type holding `t`.
    fn uses_take(
        &self,
        slot: Slot,
        decl: &super::infer_locals::LiteralDecl,
        t: Scalar,
        body: Origin,
    ) -> bool {
        // Slots are numbered per item, and an actor's handler numbers its
        // own inside its script's span: a name of the slot counts after the
        // declaration, spelled as it is, and outside the bodies done before
        // this one (review rv80 F5).
        let from = decl.name_at.span.end;
        let inner: Vec<Span> = (self.frame.literal.done.iter())
            .filter(|d| d.file == body.file && d.span != body.span)
            .filter(|d| body.span.start <= d.span.start && d.span.end <= body.span.end)
            .map(|d| d.span)
            .collect();
        self.names
            .slot_names(body.file.0, slot, from, body.span.end)
            .iter()
            .filter(|o| self.text(**o) == decl.name)
            .filter(|o| {
                !inner
                    .iter()
                    .any(|d| d.start <= o.span.start && o.span.end <= d.end)
            })
            .all(|o| decl.covered.contains(o) || decl.uses.get(o).is_some_and(|u| u.takes(t)))
    }
}

/// Whether number type `w` holds every value of `t`, of one kind: integer
/// or fixed point (raw values compare, `fx` inside `px`).
fn holds(w: Scalar, t: Scalar) -> bool {
    let kind = (w.integer() && t.integer()) || (w.fixed() && t.fixed());
    kind && w.lo() <= t.lo() && t.hi() <= w.hi()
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
