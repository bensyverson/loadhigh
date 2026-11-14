//! Optional chaining `b?.vx` and the default operator `a ?? d` (rulings ▸
//! Fifty-first round 11 to 16; project/2026-11-11-optional-chaining-design.md):
//! the helpers the CST passes and the elaborator share. A chain is a
//! postfix sequence with a `?.` in it; it skips the rest of the sequence
//! when a link is none, so its type is the last member's made optional,
//! flattened (P2: `b?.target` with `target: Foe?` is `Foe?`). A pool
//! subscript is `Kind?` (P4, [`element`]). The chain's typing and its
//! D-NEVER-NONE and D-OPTIONAL-UNCHECKED are the elaborator's
//! (core_lang/elab/chains.rs, chain_links.rs); on a name the flow walk
//! narrowed, optional_never.rs says so.

use ldh_diag::Code;
use ldh_syntax::ast::{CoalesceExpr, Expr};

use crate::ty::Ty;

/// `t` made optional, flattened: an optional stays as it is, and Unknown
/// stays Unknown.
pub(crate) fn optional(t: Ty) -> Ty {
    match t {
        Ty::Unknown | Ty::Optional(_) => t,
        t => Ty::Optional(Box::new(t)),
    }
}

/// What `t` is when present: an optional's inner type, or `t`.
pub(crate) fn present(t: &Ty) -> &Ty {
    match t {
        Ty::Optional(inner) => inner,
        t => t,
    }
}

/// The element of an array or ring of type `t` (or of one reached through
/// a chain): a pool's subscript is its kind made optional, since a slot
/// may be empty (rulings ▸ Fifty-first round 11; a pool is the only array
/// of references whose length is unknown, expr.rs ▸ def_value), and a
/// protocol's pool parameter's its protocol made optional, as its `first`
/// is (03 ▸ Pool parameters, Revision 143).
pub(crate) fn element(t: &Ty) -> Ty {
    match present(t) {
        Ty::Array(k, None) if matches!(**k, Ty::Kind(_) | Ty::Protocol(_)) => {
            optional((**k).clone())
        }
        Ty::Array(e, _) | Ty::Ring(e, _) => (**e).clone(),
        _ => Ty::Unknown,
    }
}

/// Whether `e` stands in a chain: a `?.` link, or a field, subscript or
/// call continuing one. A parenthesized chain ends there.
pub(crate) fn in_chain(e: Expr<'_>) -> bool {
    let mut e = e;
    loop {
        let next = match e {
            Expr::OptField(_) => return true,
            Expr::Field(f) => f.base(),
            Expr::Index(i) => i.base(),
            Expr::Call(c) => c.callee(),
            _ => None,
        };
        match next {
            Some(n) => e = n,
            None => return false,
        }
    }
}

/// `d`, a D-NEVER-NONE at the `?.` at `start..end` of `source`, with the
/// fix that writes `.` for it: from the end of the base, so a space before
/// the `?.` goes too, since `b .hp` would start an implicit member (review
/// rv31 F2). `span` makes a span of the file.
pub(crate) fn link_fix(
    d: ldh_diag::Diagnostic,
    source: &str,
    start: usize,
    end: usize,
    span: impl Fn(usize, usize) -> ldh_diag::Span,
) -> ldh_diag::Diagnostic {
    let from = source[..start].trim_end_matches([' ', '\t']).len();
    let old = &source[from..end];
    d.with_fix(span(from, end), old, ".")
        .expect("D-NEVER-NONE is fixable at a ?.")
}

/// D-NEVER-NONE for `a ?? d` whose `a`, written `subject`, is never none
/// for `why`, built by `diagnostic` and fixed over the span `span` makes:
/// shared by the checker and the flow walk (optional_never.rs).
pub(crate) fn never_used_diagnostic(
    c: CoalesceExpr<'_>,
    subject: &str,
    why: &str,
    diagnostic: impl Fn(Code, usize, usize, &[(&str, &str)]) -> ldh_diag::Diagnostic,
    span: impl Fn(usize, usize) -> ldh_diag::Span,
) -> Option<ldh_diag::Diagnostic> {
    let (lhs, rhs, op) = (c.lhs()?, c.rhs()?, c.op_token()?);
    let rhs_text = rhs.syntax().text().trim();
    let test = format!("?? {rhs_text}");
    let action = format!("drop ?? {rhs_text}");
    let d = diagnostic(
        Code::NeverNone,
        op.start,
        op.end(),
        &[
            ("subject", subject),
            ("why", why),
            ("test", &test),
            ("outcome", "is never used"),
            ("action", &action),
        ],
    );
    let (from, to) = (lhs.syntax().range().1, rhs.syntax().range().1);
    let old = c.0.source.get(from..to)?;
    d.with_fix(span(from, to), old, "").ok()
}
