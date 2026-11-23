//! Place reads in evaluation order where a later part of a statement can
//! write a place (leaf VFc2jf). The lowering leaves a read of a `var` or a
//! field as that place's operand, read when an op consumes it: a record's
//! field when the record is stored, a sum's left side at the sum, an
//! argument when the frame is filled. That is the interpreter's left to
//! right only while nothing evaluated in between writes. An expression is
//! pure but in one way: a record's field default may be a proc call (03 ▸
//! Records; a `fn`, a parameter's default and an argument call no proc,
//! D-FN-IMPURE and D-PROC-IN-EXPRESSION), and it runs wherever a
//! construction leaves its field out, inside any expression. So in a
//! statement that can run such a default, every place read is copied into
//! a temporary as it is evaluated, before anything after it runs
//! (crates/ldh-oracle/tests/it/construction_order.rs). A program with no
//! such default lowers as before.

use ldh_ir::ast::{self, Callee, ExprKind, Origin};
use ldh_ir::lir::{Op, Operand};

use crate::LowerError;
use crate::code::Lower;

/// How deep a default's own defaults are followed; past it, effectful.
pub(crate) const DEPTH: u8 = 16;

/// Whether some record field's or union payload field's default can run
/// a proc (review rv159 L3: a payload's runs wherever a variant's
/// construction leaves its field out, as a record's does).
pub fn effectful_defaults(p: &ast::Program) -> bool {
    let payloads = p.unions.iter().flat_map(|u| &u.variants);
    p.records
        .iter()
        .map(|r| &r.fields)
        .chain(payloads.map(|v| &v.fields))
        .flatten()
        .filter_map(|f| f.default.as_ref())
        .any(|d| effectful(p, d, DEPTH))
}

/// Whether evaluating `e` can write state: a proc call, `rand`, a ring's
/// mutation, or a left-out field or parameter whose default can.
pub(crate) fn effectful(p: &ast::Program, e: &ast::Expr, depth: u8) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return true;
    };
    match &e.kind {
        ExprKind::Default(d) => {
            crate::composite::default_of(p, d).is_some_and(|d| effectful(p, d, depth))
        }
        ExprKind::Call(c) | ExprKind::ChainCall(c)
            if matches!(
                c.callee,
                Callee::Proc(_)
                    | Callee::Task(_)
                    | Callee::Builtin(ast::Builtin::Rand(_) | ast::Builtin::Reseed(_))
                    | Callee::Ring(ast::RingOp::Pop | ast::RingOp::Push | ast::RingOp::Clear)
            ) =>
        {
            true
        }
        _ => crate::reach::expr_children(e)
            .into_iter()
            .chain(default_args(e))
            .any(|x| effectful(p, x, depth)),
    }
}

/// A call's left-out arguments, which [`crate::reach::expr_children`]
/// passes over with the other arguments it does not read as values.
fn default_args(e: &ast::Expr) -> Vec<&ast::Expr> {
    match &e.kind {
        ExprKind::Call(c) | ExprKind::ChainCall(c) => c
            .args
            .iter()
            .filter_map(|a| match a {
                ast::Arg::Value(x) if matches!(x.kind, ExprKind::Default(_)) => Some(x),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether statement `s`'s own expressions can run an effectful default.
fn pins(p: &ast::Program, s: &ast::Stmt) -> bool {
    let mut roots = crate::reach::stmt_roots(s);
    // A `for`'s bounds, which `stmt_roots` leaves to the walk's own code.
    if let ast::StmtKind::For { source, .. } = &s.kind {
        match source {
            ast::ForSource::Range { from, to, .. } => roots.extend([from, to]),
            ast::ForSource::Elements { source, .. } => roots.push(source),
            ast::ForSource::Pool { .. }
            | ast::ForSource::Protocol { .. }
            | ast::ForSource::Table { .. } => {}
        }
    }
    roots.into_iter().any(|e| effectful(p, e, DEPTH))
}

impl Lower<'_> {
    /// A statement, its place reads pinned where it can run an effectful
    /// default (this module's head).
    pub(crate) fn stmt(&mut self, s: &ast::Stmt) -> Result<(), LowerError> {
        let pin = self.m.effectful_defaults && pins(self.m.p, s);
        let was = std::mem::replace(&mut self.pin_reads, pin);
        let out = self.stmt_unpinned(s);
        self.pin_reads = was;
        out
    }

    /// An operand holding `e`'s value ([`Lower::expr_unpinned`]), a place
    /// read copied into a temporary while reads are pinned.
    pub fn expr(&mut self, e: &ast::Expr) -> Result<Operand, LowerError> {
        let v = self.expr_unpinned(e)?;
        if self.pin_reads && reads_place(e) {
            return self.pinned(v, &e.origin);
        }
        Ok(v)
    }

    /// The leaves of `e`'s value ([`Lower::parts_unpinned`]), a place
    /// read's copied into temporaries while reads are pinned.
    pub(crate) fn parts(&mut self, e: &ast::Expr) -> Result<Vec<Operand>, LowerError> {
        let vs = self.parts_unpinned(e)?;
        if self.pin_reads && reads_place(e) {
            return vs.into_iter().map(|v| self.pinned(v, &e.origin)).collect();
        }
        Ok(vs)
    }

    /// `v` copied into a fresh temporary, unless it is one or a constant.
    fn pinned(&mut self, v: Operand, o: &Origin) -> Result<Operand, LowerError> {
        if matches!(v, Operand::Imm { .. } | Operand::Tmp { .. }) {
            return Ok(v);
        }
        let t = self.temp(&ast::Type::Scalar(v.ty()), o)?;
        self.op(
            o,
            Op::Copy {
                dst: t.clone(),
                src: v,
            },
        );
        Ok(t)
    }
}

/// Whether `e` is a read of a place: a name or a field.
fn reads_place(e: &ast::Expr) -> bool {
    matches!(e.kind, ExprKind::Name(_) | ExprKind::Field { .. })
}
