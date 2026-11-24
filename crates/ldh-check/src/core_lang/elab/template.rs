//! A template string (03 ▸ Templates): each hole `Nothing` (03:57), its
//! literal settled, a chain's optional value refused, and its format
//! judged, D-HOLE-FORMAT, moved here from the walk with its wording and
//! span (holes.rs ▸ hole_format; question 428 (c)).

use ldh_diag::Code;
use ldh_ir::ast::{
    Expr as Typed, ExprKind as TKind, IndexWidth, Origin, TableId, TemplatePart as TPart, Type,
};
use ldh_syntax::ast::Literal;

use super::super::tree::{Expr, ExprKind, TemplatePart};
use super::work::Upstream;
use super::{Elab, Reported, Site, Val};

impl<'a> Elab<'a, '_> {
    /// A template string: each hole `Nothing`, its literal settled, a
    /// chain's optional value refused (`"{b?.hp}"`: no text is defined for
    /// none), its format judged (D-HOLE-FORMAT).
    #[inline(never)]
    pub(super) fn template(&mut self, origin: Origin, parts: &[TemplatePart<'a>]) -> Val {
        let mut out = Vec::new();
        let mut why = None;
        // Each formatted hole, by its index among the holes, with its
        // value's type (None where it has none): D-HOLE-FORMAT's input.
        let mut formatted: Vec<(usize, Option<Type>)> = Vec::new();
        let mut i = 0;
        for p in parts {
            let (expr, format) = match p {
                TemplatePart::Text(t) => {
                    out.push(TPart::Text(crate::glyphs::glyphs(t)));
                    continue;
                }
                TemplatePart::Hole { expr, format } => (expr, format),
            };
            let index = i;
            i += 1;
            let Some(e) = expr else {
                why = Some(Reported::upstream(Upstream::Parser));
                continue;
            };
            let v = self.hole_value(e);
            let v = self.settle(v);
            match v {
                Val::Typed(value) => {
                    if let Some(inner) = super::fit_typed::chained_value(&value.ty) {
                        let mut site = Site::cast("");
                        site.misuse = "printed".to_owned();
                        why = Some(self.optional_result(value.origin, inner, &site));
                        continue;
                    }
                    if format.is_some() {
                        formatted.push((index, Some(value.ty.clone())));
                    } else if let Type::Row(t, w) = value.ty {
                        self.unnamed_row(&value, t, w);
                    }
                    out.push(TPart::Hole {
                        value,
                        format: format.map(str::to_owned),
                    });
                }
                Val::Unknown { why: w, .. } => {
                    if format.is_some() {
                        formatted.push((index, None));
                    }
                    why = Some(w);
                }
                v => why = Some(self.defect(v.origin(), "a hole left untyped".to_owned())),
            }
        }
        if !formatted.is_empty() {
            self.hole_formats(origin, &formatted);
        }
        match why {
            Some(why) => Val::unknown(origin, why),
            None => Val::Typed(Typed {
                ty: Type::Text,
                origin,
                kind: TKind::Template(out),
            }),
        }
    }

    /// A hole's value, typed alone. `rand(…)` there is D-PROC-IN-EXPRESSION,
    /// a proc call in an expression (const_let.rs, effects), its one
    /// report: its bounds, which nothing gives a type, are not asked for
    /// one (one fault, one error), though each is judged for its own
    /// faults, `rand(0, true)`'s `bool` (review rv89 F3).
    #[inline(never)]
    fn hole_value(&mut self, e: &Expr<'a>) -> Val {
        let ExprKind::Call(c) = &e.kind else {
            return self.synth(e);
        };
        if !self.builtin_rand(e) {
            return self.synth(e);
        }
        let quiet = std::mem::replace(&mut self.quiet, true);
        let v = self.synth(e);
        self.quiet = quiet;
        if !matches!(v, Val::Typed(_)) {
            self.rand_alone(c);
        }
        v
    }

    /// D-HOLE-ROW-UNNAMED for bare hole `value` of `t.Row` (rulings ▸
    /// Hundred-tenth round 1, question 837 (c)): it shows the row's name,
    /// and where `t` has a row written with none it is refused, whichever
    /// row the value is, since the checker cannot tell. A formatted hole is
    /// D-HOLE-FORMAT's (question 890 (b)).
    #[inline(never)]
    fn unnamed_row(&mut self, value: &Typed, t: TableId, w: IndexWidth) {
        let table = self.decls.tables.name(t.0);
        let Some(row) = self
            .decls
            .syms
            .tables
            .get(table)
            .and_then(|s| s.first_unnamed)
        else {
            return;
        };
        let expr = self.text(value.origin);
        let d = self.catalog(
            Code::HoleRowUnnamed,
            value.origin,
            &[
                ("hole", &format!("{{{expr}}}")),
                ("ty", &format!("{table}.Row")),
                ("row", &row.to_string()),
                ("table", table),
                ("expr", expr),
                ("int", w.scalar().name()),
            ],
        );
        // The cast the remedy names shows the row's number (diagnostics
        // audit ▸ Part 1): another text, so a suggestion.
        let plain = expr
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.');
        let cast = if plain {
            format!("{expr} as {}", w.scalar().name())
        } else {
            format!("({expr}) as {}", w.scalar().name())
        };
        let d = self.suggesting(d, value.origin, &cast);
        self.report(d);
    }

    /// Whether `e` calls the built-in `rand`.
    fn builtin_rand(&self, e: &Expr<'a>) -> bool {
        let ExprKind::Call(c) = &e.kind else {
            return false;
        };
        let super::super::tree::Callee::Expr(f) = &c.callee else {
            return false;
        };
        matches!(f.kind, ExprKind::Name("rand"))
            && self.names.by_origin.get(&f.origin) == Some(&super::super::resolve::Res::Builtin)
    }

    /// D-HOLE-FORMAT for each formatted hole of the template at `origin`,
    /// by its index among the template's holes, with its value's type
    /// (None where the value has none, which still names a format 03 does
    /// not define), as the walk judged it.
    #[inline(never)]
    fn hole_formats(&mut self, origin: Origin, formatted: &[(usize, Option<Type>)]) {
        let Some(lit) = self.cst_node(origin).and_then(Literal::cast) else {
            return;
        };
        let holes: Vec<_> = lit.holes().collect();
        let parse = &self.files[origin.file.0 as usize];
        let diags = formatted
            .iter()
            .filter_map(|(i, ty)| {
                let ty = ty
                    .as_ref()
                    .map_or(crate::ty::Ty::Unknown, |t| self.decls.old(t));
                crate::holes::hole_format(parse, *holes.get(*i)?, &ty)
            })
            .collect();
        self.report_moved(diags);
    }
}
