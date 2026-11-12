//! What checking an expression gives (design part 12 ▸ The pipeline,
//! "Where the types live"): a typed-AST expression, or one of the states
//! that exist only while checking, a literal waiting for its context or
//! Unknown after an error. They sit beside ldh-ir's `Type`, never inside
//! it, so no state of checking can reach the typed AST.

use ldh_ir::ast::{Expr as Typed, Origin, Type};
use ldh_tables::Scalar;

/// Proof that a diagnostic was reported, or a defect recorded, before an
/// Unknown was made (rulings ▸ Fifty-eighth round: never a silent
/// Unknown). Only the sink makes one, so a path that forgets to report
/// cannot type-check.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reported(());

/// Who reported the error an Unknown stands after, where it was not the
/// elaborator itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Upstream {
    /// A part the source does not complete: the parser reported it.
    Parser,
    /// A name the resolver could not find: it reported D-UNKNOWN-NAME.
    Resolver,
}

impl Reported {
    /// Made by the sink as it reports (mod.rs ▸ Elab::report).
    pub(super) fn issued() -> Self {
        Reported(())
    }

    /// An error an earlier stage reported.
    pub(super) fn upstream(_by: Upstream) -> Self {
        Reported(())
    }
}

/// A literal, as synthesized: its value, with no type yet (part 12 ▸
/// Typing, Literals).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lit {
    Int(i64),
    Fixed(Fixed),
    /// `none`, which only an optional place types.
    None,
}

/// A fixed-point literal's value in 256ths, after 04 Revision 94's
/// rounding (nearest, ties away from zero), and the other 256th beside
/// its exact value; `raw` is `i64::MAX` past `px`, which no type holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Fixed {
    pub raw: i64,
    pub exact: bool,
    pub neighbor: i64,
}

impl Fixed {
    /// The value of decimal text `text` (`1.5`, `-0.25`); None for text
    /// that is no plain decimal, which the lexer never makes.
    pub fn of(text: &str) -> Option<Fixed> {
        match ldh_tables::fixed_literal(text.trim(), Scalar::Px) {
            Ok(l) => Some(Fixed {
                raw: l.raw,
                exact: l.exact,
                neighbor: l.neighbor,
            }),
            Err(ldh_tables::LiteralError::OutOfRange) => Some(Fixed {
                raw: i64::MAX,
                exact: true,
                neighbor: i64::MAX,
            }),
            Err(_) => None,
        }
    }

    /// Whether fixed-point type `s` holds it.
    pub fn fits(self, s: Scalar) -> bool {
        (s.lo()..=s.hi()).contains(&self.raw)
    }
}

/// An elaborated expression.
#[derive(Debug)]
pub(crate) enum Val {
    /// A typed-AST expression: a concrete type, every conversion a node.
    Typed(Typed),
    /// A literal no context has typed yet: only under `Nothing`, until
    /// `fit`, a partner (`operands`) or the default types it.
    Lit { lit: Lit, origin: Origin },
    /// After an error: it silences the checks that would follow from it.
    Unknown { origin: Origin, why: Reported },
}

/// The checker's working type: ldh-ir's `Type`, or a state of checking.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Work {
    Known(Type),
    IntLit(i64),
    FixedLit,
    NoneLit,
    Unknown,
}

impl Val {
    pub fn work(&self) -> Work {
        match self {
            Val::Typed(e) => Work::Known(e.ty.clone()),
            Val::Lit {
                lit: Lit::Int(v), ..
            } => Work::IntLit(*v),
            Val::Lit {
                lit: Lit::Fixed(_), ..
            } => Work::FixedLit,
            Val::Lit { lit: Lit::None, .. } => Work::NoneLit,
            Val::Unknown { .. } => Work::Unknown,
        }
    }

    pub fn origin(&self) -> Origin {
        match self {
            Val::Typed(e) => e.origin,
            Val::Lit { origin, .. } | Val::Unknown { origin, .. } => *origin,
        }
    }

    /// Unknown at `origin`, after `why`.
    pub fn unknown(origin: Origin, why: Reported) -> Val {
        Val::Unknown { origin, why }
    }
}
