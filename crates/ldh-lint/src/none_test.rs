//! L-NONE-TEST (rulings ▸ Forty-eighth round 22; 08 Revision 1100):
//! comparing an optional with `none` is a legal `bool` test that unwraps
//! nothing (Seventy-sixth round 1), so `ldh check` is silent on it, and
//! `ldh lint` points at the unwrapping form.
//!
//! Reach: an `if` whose whole condition is `b != none` (or `none != b`),
//! rewritten to `if let b`; and an `if` with no `else` whose whole
//! condition is `b == none` and whose block ends by leaving (`return`,
//! `break`, `continue`, `goto`, `kill self`), rewritten to `guard let b
//! else`. `b` is an optional local or parameter: `if let` cannot unwrap a
//! field or a top-level `var` (D-UNWRAP-NOT-LOCAL). A test inside a longer
//! condition (`b != none && c`), in a `while`, or kept in a `let` has no
//! one-for-one rewrite, and is not judged. The fix is withheld where the
//! name's scope after it (the `if let` block, or the rest of the block a
//! `guard let` ends) assigns `b`, which makes it a `let` (Seventy-eighth
//! round 1), reads it through `?.` or `??`, or compares it with `none`
//! again, which the unwrapped name refuses (D-NEVER-NONE); the lint stays.
//! Where that withheld block, with no `else`, is one write or one call
//! through `b` (`b?.f = v`), the lint suggests the statement alone for the
//! whole `if` (optional chaining's P13): a suggestion, never a fix.
//! Every body the author wrote, at any depth.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    Arg, BinaryOp, Block, Clause, Expr, ExprKind, KillTarget, Name, Place, PlaceBase, Stmt,
    StmtKind, Sugar, Type,
};
use ldh_tables::BinOp;

use crate::Ctx;
use crate::walk::{self, Visit};

/// Whether code uses the name in a way its unwrapped form refuses: an
/// assignment (`if let` and `guard let` make it a `let`), a `?.` or `??`
/// through it, or another comparison with `none` (D-NEVER-NONE).
struct Uses {
    name: Name,
    found: bool,
}

impl Uses {
    fn names(&self, e: &Expr) -> bool {
        matches!(&bare(e).kind, ExprKind::Name(n) if *n == self.name)
    }
}

impl<'a> Visit<'a> for Uses {
    fn write(&mut self, p: &'a Place) {
        match &p.base {
            PlaceBase::Name(n) => self.found |= p.segs.is_empty() && *n == self.name,
            // A write through an optional actor reference is `t?.hp = 1`.
            PlaceBase::ActorField { actor, .. } => self.found |= self.names(actor),
        }
    }

    /// `t?.hp = 1` is an `if let` the elaborator made over `t`.
    fn enter(&mut self, s: &'a Stmt) {
        if let StmtKind::If { clauses, .. } = &s.kind
            && s.origin.sugar == Some(Sugar::ChainWrite)
        {
            self.found |= clauses
                .iter()
                .any(|c| matches!(c, Clause::Let { value, .. } if self.names(value)));
        }
    }

    fn expr(&mut self, e: &'a Expr) {
        let through = match &e.kind {
            ExprKind::OptField { base, .. }
            | ExprKind::OptAlive(base)
            | ExprKind::Coalesce { value: base, .. } => self.names(base),
            ExprKind::ChainCall(c) => c
                .args
                .iter()
                .any(|a| matches!(a, Arg::Value(v) if self.names(v))),
            ExprKind::Binary { .. } => none_test(e).is_some_and(|(_, n)| self.names(n)),
            _ => false,
        };
        self.found |= through;
    }
}

/// Every `if` in `block` at any depth, with the statements after it in
/// its own block.
fn ifs<'a>(block: &'a Block, out: &mut Vec<(&'a Stmt, &'a [Stmt])>) {
    for (i, s) in block.iter().enumerate() {
        if matches!(s.kind, StmtKind::If { .. }) {
            out.push((s, &block[i + 1..]));
        }
        for b in walk::sub_blocks(s) {
            ifs(b, out);
        }
    }
}

fn bare(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Convert { value, .. } => bare(value),
        _ => e,
    }
}

/// `b != none` or `b == none` (either way round): the operator and `b`.
fn none_test(e: &Expr) -> Option<(BinOp, &Expr)> {
    let ExprKind::Binary {
        op: BinaryOp::Arith(op @ (BinOp::Ne | BinOp::Eq)),
        lhs,
        rhs,
        ..
    } = &e.kind
    else {
        return None;
    };
    let (lhs, rhs) = (bare(lhs), bare(rhs));
    let named = match (&lhs.kind, &rhs.kind) {
        (_, ExprKind::None) => lhs,
        (ExprKind::None, _) => rhs,
        _ => return None,
    };
    let local = matches!(named.kind, ExprKind::Name(Name::Local(_) | Name::Param(_)));
    (local && matches!(named.ty, Type::Optional(_))).then_some((*op, named))
}

/// Optional chaining's P13 (rulings ▸ Fifty-first round 16): the text of
/// the one statement of an `if b != none` block with no `else`, when it is
/// a write or a call through `b` (`b?.f = v`, `b?.hist.push(3)`), which
/// does nothing when `b` is none and so stands for the whole `if`.
fn chained<'a>(
    cx: &Ctx<'a>,
    uses: &Uses,
    then: &Block,
    otherwise: &Option<Block>,
) -> Option<&'a str> {
    let ([only], None) = (then.as_slice(), otherwise) else {
        return None;
    };
    let StmtKind::If { clauses, .. } = &only.kind else {
        return None;
    };
    let through = only.origin.sugar == Some(Sugar::ChainWrite)
        && matches!(clauses.first(), Some(Clause::Let { value, .. }) if uses.names(value));
    (through && cx.own(only.origin)).then(|| cx.text(only.origin).trim())
}

fn leaves(b: &Block) -> bool {
    matches!(
        b.last().map(|s| &s.kind),
        Some(
            StmtKind::Return(_)
                | StmtKind::Break
                | StmtKind::Continue
                | StmtKind::Goto { .. }
                | StmtKind::Kill(KillTarget::SelfActor)
        )
    )
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for u in walk::units(cx) {
        let mut found = Vec::new();
        ifs(&u.body.block, &mut found);
        for (s, after) in found {
            if let Some(d) = judge(cx, s, after) {
                out.push(d.with_item(u.label.clone()));
            }
        }
    }
    out
}

fn judge(cx: &Ctx<'_>, s: &Stmt, after: &[Stmt]) -> Option<Diagnostic> {
    let StmtKind::If {
        clauses,
        then,
        otherwise,
    } = &s.kind
    else {
        return None;
    };
    let [Clause::Test(cond)] = clauses.as_slice() else {
        return None;
    };
    let (op, named) = none_test(cond)?;
    if !cx.own(s.origin) || !cx.own(cond.origin) || s.origin.sugar.is_some() {
        return None;
    }
    let ExprKind::Name(name) = named.kind else {
        return None;
    };
    let text = cx.text(named.origin).trim();
    let mut uses = Uses { name, found: false };
    let at = cx.span(cond.origin);
    match op {
        BinOp::Ne => {
            walk::block(then, &mut uses);
            let d = cx.diag(Code::NoneTest, cond.origin, &[("name", text)]);
            if uses.found {
                return Some(match chained(cx, &uses, then, otherwise) {
                    Some(chain) => d
                        .with_suggestion(cx.span(s.origin), cx.text(s.origin), chain)
                        .expect("a statement's edit"),
                    None => d,
                });
            }
            Some(
                d.with_fix(at, cx.text(cond.origin), format!("let {text}"))
                    .expect("a condition's edit"),
            )
        }
        _ if otherwise.is_none() && leaves(then) => {
            for later in after {
                walk::stmt(later, &mut uses);
            }
            let d = Diagnostic::from_catalog_also(Code::NoneTest, at, &[("name", text)])
                .expect("08's second template, filled with its holes");
            if uses.found {
                return Some(d);
            }
            let start = s.origin.span.start as usize;
            let end = cond.origin.span.end as usize;
            let head = &cx.parse(s.origin).source()[start..end];
            Some(
                d.with_fix(
                    cx.parse(s.origin).span(start, end),
                    head,
                    format!("guard let {text} else"),
                )
                .expect("a condition's edit"),
            )
        }
        _ => None,
    }
}
