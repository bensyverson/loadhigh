//! A literal shifted by a count that is no constant must have its type
//! written (rulings ▸ Fifty-first round 7): `255 << c` is D-ANNOTATION-NEEDED
//! at `255`, whose remedy writes `(255 as u8) << c`, the smallest type the
//! literal fits, and says that bits shifted past that type's width are
//! dropped. The literal never takes its context's type, even where the
//! context would give the same one. "A literal" is any left operand the
//! checker types as one (a literal, parenthesized, negated or complemented,
//! literals it folds), an untyped top-level `let` it folds from literals,
//! whose uses are its literal (question 380), an `if` whose every value is
//! a literal (review rv30 F1: the remedy names the smallest type holding
//! them all), and an event binder no `emit` types, which holds whatever
//! literal an `emit` passed (04 ▸ Events; review rv30 F2). A fixed-point
//! literal is refused whatever the count, since its raw bits depend on its
//! type (rulings ▸ Fifty-first round 10). A shift whose value goes straight
//! into a number place (through parentheses) names the place's type
//! instead, where it holds the literal (rulings ▸ Fifty-second round 5:
//! `gs = 1 << n` with `gs: i8` gets `(1 as i8) << n`, which `u8` would
//! make a D-NARROWING once written; into `fx` or `px` it names that type,
//! since no integer goes into fixed point implicitly, rulings ▸
//! Fifty-ninth round 2); a complemented literal is held when it flips
//! within the type (complement.rs). A constant count (a literal,
//! folded literals, a top-level `let` the checker folds: const_values.rs)
//! keeps an integer shift exact, as two literals are; a typed left operand,
//! a typed constant and a literal-only local (typed by 03 ▸ Inference)
//! shift as their type.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, BinOp, Expr, UnOp};

use crate::check::{Checker, LocalKind};
use crate::literal_locals::int_holding;
use crate::literal_scan::{Lit, literal};
use crate::ty::{IntTy, Ty};
use crate::write::holds_fixed;

/// The type of the number place a shift's value goes straight into.
#[derive(Clone, Copy)]
pub(crate) enum ShiftPlace {
    Int(IntTy),
    Fx,
    Px,
}

impl ShiftPlace {
    /// The place for expected type `want`, where it is a number place.
    fn of(want: &Ty) -> Option<Self> {
        match want {
            Ty::Int(t) => Some(Self::Int(*t)),
            Ty::Fx => Some(Self::Fx),
            Ty::Px => Some(Self::Px),
            _ => None,
        }
    }

    /// Whether the place holds a shifted literal `lhs` of values `lo..=hi`.
    fn holds(self, lhs: Expr<'_>, lo: i64, hi: i64) -> bool {
        let fixed = |t: Ty| {
            [lo, hi].iter().all(|v| {
                v.checked_mul(256)
                    .is_some_and(|raw| holds_fixed(&t, raw) == Some(true))
            })
        };
        match self {
            Self::Int(t) => place_holds(t, lhs, lo, hi),
            Self::Fx => fixed(Ty::Fx),
            Self::Px => fixed(Ty::Px),
        }
    }

    fn ty(self) -> Ty {
        match self {
            Self::Int(t) => Ty::Int(t),
            Self::Fx => Ty::Fx,
            Self::Px => Ty::Px,
        }
    }
}

/// The literal a shift's left operand is, for the remedy's type.
enum Literal {
    /// An integer literal, or an `if` of them: the least and the greatest
    /// value it can be.
    Int(i64, i64),
    Fixed,
    /// An event binder no `emit` types: its type is the author's to name.
    Binder,
}

/// The fixed-point type of literal `e`: `fx` where it holds the value
/// (-128 up to 128), `px` past that, read through parentheses and a sign;
/// `fx` where the value is not read (a sum of fixed-point literals).
fn fixed_type(e: Expr<'_>) -> &'static str {
    match literal(e, false) {
        Some(Lit::Fixed(v, _)) if holds_fixed(&Ty::Fx, v) == Some(false) => "px",
        _ => "fx",
    }
}

/// Whether place type `t` holds a shifted literal `lhs` of values
/// `lo..=hi`: each value, or, for one complemented literal, the value it
/// flips to (`~0` in a `u8`).
fn place_holds(t: IntTy, lhs: Expr<'_>, lo: i64, hi: i64) -> bool {
    if t.holds(lo) && t.holds(hi) {
        return true;
    }
    let mut inner = lhs;
    while let Expr::Paren(p) = inner {
        match p.inner() {
            Some(i) => inner = i,
            None => return false,
        }
    }
    let complement = matches!(inner, Expr::Unary(u) if u.op() == Some(UnOp::BitNot));
    complement && lo == hi && t.holds(crate::complement::flipped(lo, t))
}

impl<'a> Checker<'a, '_> {
    /// The type of shift `b` where its context expects `want`: typed as
    /// usual, with a number `want` marked as its place's type for its
    /// literal's remedy; None (type it as usual) for any other operator or
    /// context. Out of line: it runs from `expecting_inner`, on the
    /// nested-call cycle (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn shift_expecting(&mut self, b: BinExpr<'a>, want: &Ty) -> Option<Ty> {
        let (Some(BinOp::Shl | BinOp::Shr), Some(place)) = (b.op(), ShiftPlace::of(want)) else {
            return None;
        };
        let saved = self.shift_place.replace((self.key(b.0), place));
        let ty = self.expr(Expr::Binary(b));
        self.shift_place = saved;
        Some(ty)
    }

    /// The type a literal remedy names for shift `b`, of left operand
    /// `lhs` of values `lo..=hi`: its place's, where the shift goes
    /// straight into one that holds it, else the smallest type holding it.
    fn remedy_type(&self, b: BinExpr<'a>, lhs: Expr<'a>, lo: i64, hi: i64) -> Option<Ty> {
        match self.shift_place {
            Some((key, place)) if key == self.key(b.0) && place.holds(lhs, lo, hi) => {
                Some(place.ty())
            }
            _ => int_holding(lo, hi),
        }
    }

    /// What `e`, typed `t`, is as a shift's left operand when it is a
    /// literal (none of the typed forms above).
    fn shifted_literal(&self, e: Expr<'a>, t: &Ty) -> Option<Literal> {
        match t.numeric() {
            Ty::IntLit(v) => Some(Literal::Int(*v, *v)),
            Ty::FixedLit => Some(Literal::Fixed),
            Ty::Unknown => match self.const_value(e) {
                Some(v) => Some(Literal::Int(v, v)),
                None => self.untyped_literal(e),
            },
            _ => None,
        }
    }

    /// The literal an Unknown `e` holds when it is an `if` of literal
    /// values (through parentheses and `else if`) or an untyped event
    /// binder.
    fn untyped_literal(&self, e: Expr<'a>) -> Option<Literal> {
        let mut inner = e;
        while let Expr::Paren(p) = inner {
            inner = p.inner()?;
        }
        match inner {
            Expr::Name(n) => {
                let l = self.local(n.name()?.text)?;
                matches!(l.kind, LocalKind::Binder).then_some(Literal::Binder)
            }
            Expr::If(_) => self.literal_arms(inner),
            _ => None,
        }
    }

    /// The values `if` expression `e` can take, where each is a literal the
    /// walk typed as one, or folds. Iterative, so a chain of `else if`s
    /// costs no stack.
    fn literal_arms(&self, e: Expr<'a>) -> Option<Literal> {
        let (mut lo, mut hi, mut fixed) = (i64::MAX, i64::MIN, false);
        let mut todo = vec![e];
        while let Some(e) = todo.pop() {
            match e {
                Expr::Paren(p) => todo.push(p.inner()?),
                Expr::If(i) => {
                    todo.push(i.then_value()?);
                    todo.push(i.else_value()?);
                }
                _ => {
                    let t = self.out.expr_types.get(&self.key(e.syntax()))?;
                    let v = match t.numeric() {
                        Ty::IntLit(v) => *v,
                        Ty::FixedLit => {
                            fixed = true;
                            continue;
                        }
                        Ty::Unknown => self.const_value(e)?,
                        _ => return None,
                    };
                    (lo, hi) = (lo.min(v), hi.max(v));
                }
            }
        }
        Some(if fixed {
            Literal::Fixed
        } else {
            Literal::Int(lo, hi)
        })
    }

    /// Whether count `e`, typed `t`, is a constant or cannot be judged
    /// (Unknown, already some other diagnostic's).
    fn constant_count(&self, e: Expr<'a>, t: &Ty) -> bool {
        matches!(t.numeric(), Ty::IntLit(_) | Ty::Unknown) || self.const_value(e).is_some()
    }

    /// D-ANNOTATION-NEEDED at the left operand of shift `b`, typed `l`,
    /// where it is a literal and the count, typed `r`, is no constant, or
    /// it is a fixed-point literal; whether it reported.
    #[inline(never)]
    pub(crate) fn literal_shifted(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty) -> bool {
        let (Some(lhs), Some(rhs)) = (b.lhs(), b.rhs()) else {
            return false;
        };
        let Some(lit) = self.shifted_literal(lhs, l) else {
            return false;
        };
        if !matches!(lit, Literal::Fixed) && self.constant_count(rhs, r) {
            return false;
        }
        let name = lhs.syntax().text().trim();
        let whole = b.0.text();
        let (s, e) = (b.0.range().0, lhs.syntax().range());
        let why = match lit {
            Literal::Fixed => format!(
                "{} shifts a fixed-point literal, whose raw bits depend on its type",
                whole.trim()
            ),
            _ => format!(
                "{} shifts it by a count that is not a constant",
                whole.trim()
            ),
        };
        // `as` binds tighter than an operator, so a sum is parenthesized
        // to be cast whole.
        let operand = match lhs {
            Expr::Binary(_) => format!("({name})"),
            _ => name.to_owned(),
        };
        let (before, after) = (&whole[..e.0 - s], whole[e.1 - s..].trim_end());
        let ty = match lit {
            Literal::Int(lo, hi) => self.remedy_type(b, lhs, lo, hi).map(|t| t.to_string()),
            Literal::Fixed => Some(fixed_type(lhs).to_owned()),
            Literal::Binder => None,
        };
        let dropped = "bits shifted past that type's width are dropped";
        let remedy = match (ty, lit) {
            (Some(ty), _) => {
                format!("write the literal's type: {before}({operand} as {ty}){after}; {dropped}")
            }
            (None, Literal::Binder) => format!(
                "write its type: {before}({operand} as T){after}, T the type its emits' values fit; {dropped}"
            ),
            (None, _) => format!("write the literal's type; {dropped}"),
        };
        let d = self
            .diagnostic(
                Code::AnnotationNeeded,
                e.0,
                e.1,
                &[("name", name), ("why", &why), ("example", "")],
            )
            .with_remedy(remedy);
        self.out.diags.push(d);
        true
    }
}
