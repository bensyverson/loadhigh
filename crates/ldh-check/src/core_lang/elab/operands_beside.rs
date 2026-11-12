//! A literal refused beside its typed partner, worded as today's checker
//! words it where its wording is its own: an integer row compared with a
//! literal (literal_compared.rs, rulings ▸ Fiftieth round 5), and a literal
//! `px` does not hold beside a `px` (arith_refusals.rs ▸
//! literal_beside_fixed, 04 Revision 87).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, Origin, Type};
use ldh_tables::Scalar;

use super::operands::At;
use super::{Elab, Lit, Site, Val};

impl<'a> Elab<'a, '_> {
    /// Literal `lit` at `origin` beside `px` partner, where `px` does not
    /// hold it and today's checker says so its own way: an integer literal
    /// in arithmetic, a fixed-point one anywhere beside the partner. None
    /// where `fit` words it.
    pub(super) fn literal_beside_px(
        &mut self,
        at: &At,
        (lit, origin): (Lit, Origin),
        site: &Site,
    ) -> Option<Val> {
        let refused = match lit {
            Lit::Int(x) => {
                !at.compares()
                    && !x
                        .checked_mul(256)
                        .is_some_and(|r| (Scalar::Px.lo()..=Scalar::Px.hi()).contains(&r))
            }
            Lit::Fixed(f) => !f.fits(Scalar::Px),
            _ => false,
        };
        if !refused {
            return None;
        }
        let shown = self.parenthesized_origin(origin);
        let d = self
            .catalog(
                Code::LiteralRange,
                shown,
                &[
                    ("value", self.text(shown)),
                    ("ty", "px"),
                    ("max", "32,767.996"),
                    ("place", &site.range),
                ],
            )
            .with_remedy("use a value px holds");
        let why = self.report(d);
        Some(Val::unknown(origin, why))
    }

    /// D-TYPE-MISMATCH at integer literal `x` (at `origin`) compared with
    /// row `row` (on the right where `lit_left`): a row is never made by a
    /// literal; the remedy compares the number, or a row by name.
    pub(super) fn row_beside_literal(
        &mut self,
        at: &At,
        (x, origin): (i64, Origin),
        row: &Typed,
        lit_left: bool,
    ) -> Val {
        let Type::Row(t, w) = row.ty else {
            unreachable!("a row")
        };
        let (o, n) = (self.text(row.origin), self.text(origin));
        let table = self.decls.tables.name(t.0);
        let int = match x {
            v if v > i64::from(u16::MAX) => "u32",
            v if v > i64::from(u8::MAX) => "u16",
            _ => w.scalar().name(),
        };
        let op = at.text.as_str();
        let ordered = |a: &str, z: &str| {
            if lit_left {
                format!("{z} {op} {a}")
            } else {
                format!("{a} {op} {z}")
            }
        };
        let number = ordered(&format!("{o} as {int}"), n);
        let names = self
            .decls
            .syms
            .tables
            .get(table)
            .map(|s| s.names.as_slice())
            .unwrap_or_default();
        let remedy = if x < 0 {
            let from_zero = ordered(&format!("{o} as {int}"), "0");
            match names.first() {
                Some(first) if at.equality() => format!(
                    "a row's number is never negative: compare a row name, such as {}",
                    ordered(o, &format!("{table}.{first}"))
                ),
                _ => format!("a row's number is never negative: compare it from 0, as {from_zero}"),
            }
        } else if !at.equality() {
            format!("compare the number: {number}")
        } else {
            let named = usize::try_from(x).ok().and_then(|i| names.get(i));
            match (named, names.first()) {
                (Some(r), _) => format!(
                    "compare the number, {number}, or the row it numbers, {}",
                    ordered(o, &format!("{table}.{r}"))
                ),
                (None, Some(first)) => format!(
                    "{table} has no row {x}: compare a row name, such as {}, or the number, {number}",
                    ordered(o, &format!("{table}.{first}"))
                ),
                (None, None) => format!("compare the number: {number}"),
            }
        };
        let want = self.decls.name(&row.ty);
        let place = format!("a comparison with {o}");
        let d = self
            .catalog(
                Code::TypeMismatch,
                origin,
                &[("want", &want), ("place", &place), ("got", n), ("expr", n)],
            )
            .with_remedy(remedy);
        let why = self.report(d);
        Val::unknown(origin, why)
    }
}
