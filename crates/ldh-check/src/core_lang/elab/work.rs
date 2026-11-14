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
    /// A name the resolver could not find: it reported D-UNKNOWN-NAME; or
    /// a field it refused to unwrap, D-UNWRAP-NOT-LOCAL.
    Resolver,
    /// A form the desugarer refused and reported: a destructuring's
    /// component count (desugar/binding.rs).
    Desugarer,
    /// A rule outside the three judges that today's checker applies and
    /// reports (a pattern's shape, a name of the wrong kind), in a program
    /// it refused.
    Checker,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Lit {
    Int(i64),
    /// `~x` on an integer literal of exact value `x`: exactly `!x` (04 §6,
    /// bitwise), except straight into an integer place or beside a typed
    /// integer partner, where it flips within that type (rulings ▸
    /// Fifty-second round 8; 04 Revision 84): `~0` into a `u8` is 255.
    Not(i64),
    Fixed(Fixed),
    /// A fixed-point value folded from literals alone, exactly (04:82):
    /// rounded to its nearest 256th only where a type meets it.
    Exact(super::exact::Ratio),
    /// `none`, which only an optional place types.
    None,
}

impl Lit {
    /// An integer literal's exact value; None for any other.
    pub fn int(self) -> Option<i64> {
        match self {
            Lit::Int(v) => Some(v),
            Lit::Not(x) => Some(!x),
            _ => None,
        }
    }

    /// A fixed-point literal's exact value; None for any other.
    pub fn ratio(self) -> Option<super::exact::Ratio> {
        match self {
            Lit::Fixed(f) if f.raw != i64::MAX => Some(super::exact::Ratio::of_raw(f.raw)),
            Lit::Exact(r) => Some(r),
            _ => None,
        }
    }
}

/// A fixed-point literal's value in 256ths, after 04 Revision 94's
/// rounding (nearest, ties away from zero), and the other 256th beside
/// its exact value; `raw` is `i64::MAX` past `px`, which no type holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
#[derive(Clone, Debug)]
pub(crate) enum Val {
    /// A typed-AST expression: a concrete type, every conversion a node.
    Typed(Typed),
    /// A literal no context has typed yet: only under `Nothing`, until
    /// `fit`, a partner (`operands`) or the default types it.
    Lit { lit: Lit, origin: Origin },
    /// An `if` whose values are all literals, waiting for its context as
    /// one literal does (rulings ▸ Fifty-ninth round 4).
    Pending(Box<PendingIf>),
    /// An operation on `if`s of literals folded past
    /// operands_pending.rs's tree limit: its values, waiting as an `if` of
    /// literals does, and the operation that computes them once a type is
    /// known (operands_set.rs).
    Set(Box<ValueSet>),
    /// After an error: it silences the checks that would follow from it.
    Unknown { origin: Origin, why: Reported },
}

/// An operation whose operands wait (literals, `if`s of literals, value
/// sets) and whose every value is known: what it folds to value by value
/// (rulings ▸ Fifty-ninth round 4), each distinct value once, and how to
/// compute it in a type that holds every value involved.
#[derive(Clone, Debug)]
pub(crate) struct ValueSet {
    pub values: Vec<Lit>,
    pub form: SetForm,
    pub origin: Origin,
}

#[derive(Clone, Debug)]
pub(crate) enum SetForm {
    /// `l op r`, an arithmetic operator.
    Binary {
        at: super::operands::At,
        l: Val,
        r: Val,
    },
    /// `-x`.
    Neg { x: Val },
    /// `x << n` or `x >> n`, `n` a constant count at `count`.
    Shift {
        at: super::operands::At,
        x: Val,
        n: i64,
        count: Origin,
    },
}

/// An `if` expression whose condition is typed and whose two values are
/// literals, or such `if`s, still waiting (if_expr.rs).
#[derive(Clone, Debug)]
pub(crate) struct PendingIf {
    pub cond: Typed,
    pub then: Val,
    pub otherwise: Val,
    pub origin: Origin,
}

/// The checker's working type: ldh-ir's `Type`, or a state of checking.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Work {
    Known(Type),
    IntLit(i64),
    FixedLit,
    NoneLit,
    /// An `if` of literals still waiting for its context.
    LiteralIf,
    Unknown,
}

impl Val {
    pub fn work(&self) -> Work {
        match self {
            Val::Typed(e) => Work::Known(e.ty.clone()),
            Val::Lit { lit, .. } => match lit.int() {
                Some(v) => Work::IntLit(v),
                None if *lit == Lit::None => Work::NoneLit,
                None => Work::FixedLit,
            },
            Val::Pending(_) | Val::Set(_) => Work::LiteralIf,
            Val::Unknown { .. } => Work::Unknown,
        }
    }

    pub fn origin(&self) -> Origin {
        match self {
            Val::Typed(e) => e.origin,
            Val::Pending(p) => p.origin,
            Val::Set(s) => s.origin,
            Val::Lit { origin, .. } | Val::Unknown { origin, .. } => *origin,
        }
    }

    /// Whether it is a literal, an `if` of literals or a value set, still
    /// waiting.
    pub fn waiting(&self) -> bool {
        matches!(self, Val::Lit { .. } | Val::Pending(_) | Val::Set(_))
    }

    /// Whether it is, or an `if` of literals holds, a value set.
    pub fn holds_set(&self) -> bool {
        let mut stack = vec![self];
        while let Some(v) = stack.pop() {
            match v {
                Val::Set(_) => return true,
                Val::Pending(p) => {
                    stack.push(&p.then);
                    stack.push(&p.otherwise);
                }
                _ => {}
            }
        }
        false
    }

    /// Unknown at `origin`, after `why`.
    pub fn unknown(origin: Origin, why: Reported) -> Val {
        Val::Unknown { origin, why }
    }
}
