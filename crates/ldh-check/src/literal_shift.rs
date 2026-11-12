//! A literal shifted by a count that is no constant must have its type
//! written (rulings ▸ Fifty-first round 7): `255 << c` is D-ANNOTATION-NEEDED
//! at `255`, whose remedy writes `(255 as u8) << c`, the smallest type the
//! literal fits, and says that bits shifted past that type's width are
//! dropped. The literal never takes its context's type, even where the
//! context would give the same one. "A literal" is any left operand the
//! checker types as one (a literal, parenthesized or negated, literals it
//! folds, a fixed-point literal) or an untyped top-level `let` it folds
//! from literals, whose uses are its literal (question 380). A constant
//! count (a literal, folded literals, a top-level `let` the checker folds:
//! const_values.rs) keeps the shift exact, as two literals are; a typed left
//! operand, a typed constant and a literal-only local (typed by 03 ▸
//! Inference) shift as their type.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, Expr};

use crate::check::Checker;
use crate::ty::Ty;

/// The literal a shift's left operand is, for the remedy's type.
enum Literal {
    Int(i64),
    Fixed,
}

/// The smallest integer type holding `v`: unsigned for a value of 0 or
/// more, signed for a negative one; None past 32 bits.
fn smallest(v: i64) -> Option<&'static str> {
    let unsigned = [("u8", 255), ("u16", 65_535), ("u32", 4_294_967_295)];
    let signed = [("i8", -128), ("i16", -32_768), ("i32", -2_147_483_648)];
    if v >= 0 {
        unsigned
            .into_iter()
            .find(|(_, hi)| v <= *hi)
            .map(|(t, _)| t)
    } else {
        signed.into_iter().find(|(_, lo)| v >= *lo).map(|(t, _)| t)
    }
}

/// The fixed-point type of a literal written `text`: `fx` where it holds
/// the value (-128 up to 128), `px` past that.
fn fixed_type(text: &str) -> &'static str {
    match text.replace('_', "").parse::<f64>() {
        Ok(v) if !(-128.0..128.0).contains(&v) => "px",
        _ => "fx",
    }
}

impl<'a> Checker<'a, '_> {
    /// What `e`, typed `t`, is as a shift's left operand when it is a
    /// literal (none of the typed forms above).
    fn shifted_literal(&self, e: Expr<'a>, t: &Ty) -> Option<Literal> {
        match t.numeric() {
            Ty::IntLit(v) => Some(Literal::Int(*v)),
            Ty::FixedLit => Some(Literal::Fixed),
            Ty::Unknown => self.const_value(e).map(Literal::Int),
            _ => None,
        }
    }

    /// Whether count `e`, typed `t`, is a constant or cannot be judged
    /// (Unknown, already some other diagnostic's).
    fn constant_count(&self, e: Expr<'a>, t: &Ty) -> bool {
        matches!(t.numeric(), Ty::IntLit(_) | Ty::Unknown) || self.const_value(e).is_some()
    }

    /// D-ANNOTATION-NEEDED at the left operand of shift `b`, typed `l`,
    /// where it is a literal and the count, typed `r`, is no constant;
    /// whether it reported.
    #[inline(never)]
    pub(crate) fn literal_shifted(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty) -> bool {
        let (Some(lhs), Some(rhs)) = (b.lhs(), b.rhs()) else {
            return false;
        };
        if self.constant_count(rhs, r) {
            return false;
        }
        let Some(lit) = self.shifted_literal(lhs, l) else {
            return false;
        };
        let name = lhs.syntax().text().trim();
        let ty = match lit {
            Literal::Int(v) => smallest(v),
            Literal::Fixed => Some(fixed_type(name)),
        };
        let whole = b.0.text();
        let (s, e) = (b.0.range().0, lhs.syntax().range());
        let why = format!(
            "{} shifts it by a count that is not a constant",
            whole.trim()
        );
        let remedy = match ty {
            Some(ty) => format!(
                "write the literal's type: {}({name} as {ty}){}; bits shifted past that type's width are dropped",
                &whole[..e.0 - s],
                whole[e.1 - s..].trim_end()
            ),
            None => "write the literal's type; bits shifted past that type's width are dropped"
                .to_owned(),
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
