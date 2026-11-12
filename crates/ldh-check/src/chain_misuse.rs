//! D-OPTIONAL-RESULT (rulings ▸ Fifty-first round 13; the optional-chaining
//! design ▸ P3): a chain's optional value is used up where it stands, by
//! `if let`, `guard let`, `let … else`, `match`, `??`, `==` or `!=`.
//! Stored, passed, returned, ordered or used in arithmetic, it is refused,
//! one message per misuse, at the chain. Not fixable: the default is the
//! writer's choice.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, BinOp, Expr, Node};

use crate::check::Checker;
use crate::ty::Ty;

/// How a chained optional value is used where a plain one is needed.
pub(crate) enum Misuse<'s> {
    /// Stored in the named local, field or global.
    Stored(&'s str),
    /// Passed to the named callable.
    Passed(&'s str),
    Returned,
    /// An operand of this operator.
    Operand(BinOp),
}

impl Misuse<'_> {
    fn words(&self) -> String {
        match self {
            Misuse::Stored(n) => format!("stored in {n}"),
            Misuse::Passed(f) => format!("passed to {f}"),
            Misuse::Returned => "returned".to_owned(),
            Misuse::Operand(op) => operand_words(*op).to_owned(),
        }
    }
}

/// What an operand of `op` is said to be.
fn operand_words(op: BinOp) -> &'static str {
    match op {
        BinOp::Add | BinOp::SatAdd => "added",
        BinOp::Sub | BinOp::SatSub => "subtracted",
        BinOp::Mul => "multiplied",
        BinOp::Div | BinOp::Rem => "divided",
        BinOp::BitAnd => "combined with &",
        BinOp::BitOr => "combined with |",
        BinOp::BitXor => "combined with ^",
        BinOp::Shl | BinOp::Shr => "shifted",
        BinOp::Lt => "compared with <",
        BinOp::Le => "compared with <=",
        BinOp::Gt => "compared with >",
        BinOp::Ge => "compared with >=",
        _ => "used as a plain value",
    }
}

/// Whether `op` orders or computes, so an optional operand is refused: not
/// `==`, `!=` (P8), the logic operators or a range.
fn refuses_optional(op: BinOp) -> bool {
    !matches!(
        op,
        BinOp::Eq | BinOp::Ne | BinOp::And | BinOp::Or | BinOp::Range | BinOp::RangeIncl
    )
}

/// Whether `t` is the optional value a chain ends in: an optional of
/// anything but a reference, a `Dir` (both storable: design ▸ P2), a
/// sprite's frame or animation, or a type the checker does not know.
pub(crate) fn is_chained_value(t: &Ty) -> bool {
    let Ty::Optional(inner) = t else { return false };
    !(inner.is_actor_ref()
        || matches!(&**inner, Ty::Enum(e) if e == "Dir")
        || matches!(&**inner, Ty::Unknown | Ty::Anim(_) | Ty::Frame(_)))
}

/// The default a remedy offers for a value of type `t`, where one reads
/// naturally.
fn default_of(t: &Ty) -> Option<&'static str> {
    match t.numeric() {
        Ty::Int(_) | Ty::IntLit(_) | Ty::Fx | Ty::Px | Ty::FixedLit => Some("0"),
        Ty::Bool => Some("false"),
        Ty::V2 | Ty::Vel2 => Some("(0, 0)"),
        _ => None,
    }
}

/// The name a remedy binds the value of chain `e` to: its last member.
fn bound_name<'a>(e: Expr<'a>) -> &'a str {
    match e {
        Expr::OptField(f) => f.name().map_or("v", |n| n.text),
        Expr::Field(f) => f.name().map_or("v", |n| n.text),
        Expr::Paren(p) => p.inner().map_or("v", bound_name),
        _ => "v",
    }
}

impl<'a> Checker<'a, '_> {
    /// D-OPTIONAL-RESULT when `t`, the type of `e`, is a chain's optional
    /// value used as `misuse` says; whether it was.
    #[inline(never)]
    pub(crate) fn optional_result(&mut self, t: &Ty, e: Expr<'a>, misuse: Misuse<'_>) -> bool {
        if !is_chained_value(t) {
            return false;
        }
        let inner = crate::optional_chain::present(t);
        let value = e.syntax().text().trim();
        let name = bound_name(e);
        let default = default_of(inner);
        let (start, end) = e.syntax().range();
        let d = self.diagnostic(
            Code::OptionalResult,
            start,
            end,
            &[
                ("value", value),
                ("use", &misuse.words()),
                ("default", default.unwrap_or("0")),
                ("name", name),
            ],
        );
        let d = match default {
            Some(_) => d,
            None => d.with_remedy(format!("unwrap it: if let {name} = {value} {{ … }}")),
        };
        self.out.diags.push(d);
        true
    }

    /// The type local `name` takes from initializer `value`, typed `v`:
    /// Unknown after D-OPTIONAL-RESULT when it is a chain's optional value,
    /// which no local holds. With a written type (`typed`) check_value
    /// reports it instead.
    pub(crate) fn stored_untyped(
        &mut self,
        v: Ty,
        value: Option<Expr<'a>>,
        name: Option<&str>,
        typed: bool,
    ) -> Ty {
        match (value, name) {
            (Some(e), Some(n)) if !typed && self.optional_result(&v, e, Misuse::Stored(n)) => {
                Ty::Unknown
            }
            _ => v,
        }
    }

    /// D-OPTIONAL-RESULT at the first operand of `b`, typed `l` and `r`,
    /// that is a chain's optional value, when `b`'s operator orders or
    /// computes; whether one was.
    #[inline(never)]
    pub(crate) fn optional_operand(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty) -> bool {
        let Some(op) = b.op().filter(|op| refuses_optional(*op)) else {
            return false;
        };
        [(b.lhs(), l), (b.rhs(), r)]
            .into_iter()
            .any(|(e, t)| e.is_some_and(|e| self.optional_result(t, e, Misuse::Operand(op))))
    }

    /// [`Self::optional_operand`] for operands given as nodes, as a
    /// compound assignment's place and value are.
    #[inline(never)]
    pub(crate) fn optional_operand_nodes(
        &mut self,
        op: BinOp,
        operands: &[(Option<Node<'a>>, &Ty); 2],
    ) -> bool {
        operands.iter().any(|(n, t)| {
            n.and_then(Expr::cast)
                .is_some_and(|e| self.optional_result(t, e, Misuse::Operand(op)))
        })
    }
}
