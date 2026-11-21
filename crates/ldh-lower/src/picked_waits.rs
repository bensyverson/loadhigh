//! A dialog's or menu's texts, or a say's in a variable-font box, picked
//! at the `await` by an index (04 Revision 1132; leaves jhPZgQ, VpFY4j): each text that is no literal is an element
//! of a constant array of literal texts (a top-level `let`'s, a table's
//! column, a field of a `let` array of records) at one index that names a
//! place, a local or a parameter, as a game's language setting picks its
//! words (rulings ▸ Hundred-twenty-second round 1). The step lays a menu
//! or a dialog's choice out at compile time (text_menus.rs, say_waits.rs),
//! so each value the index takes is a site of its own, laid out with the
//! texts at that value, and the code picks one at the `await`, where the
//! interpreter reads the texts. An index past the arrays takes the last
//! site, where the interpreter stops with its index check, as for any
//! array the ROM reads (table_rows.rs).

use ldh_ir::ast::{self, ExprKind, MenuSource, Name, Wait};
use ldh_ir::lir::{Compare, Cond, Operand, Term};

use crate::LowerError;
use crate::code::Lower;

/// The most sites one wait is laid out as.
const MOST_CASES: usize = 16;

/// The element `e` is, a text or a record, where it is an element of a
/// constant array at a constant index or at `pick`'s index's value.
pub(crate) fn picked_text<'p>(
    p: &'p ast::Program,
    e: &ast::Expr,
    pick: Option<(Name, i64)>,
) -> Option<&'p ast::Expr> {
    let at = |index: &ast::Expr| -> Option<usize> {
        let v = match (&index.kind, pick) {
            (ExprKind::Name(n), Some((m, v))) if *n == m => v,
            _ => crate::fold::fold(p, index)?.raw(),
        };
        usize::try_from(v).ok()
    };
    match &e.kind {
        ExprKind::Name(Name::Global(g)) => {
            let d = &p.globals[g.index()];
            (d.mutability == ast::Mutability::Let)
                .then_some(d.value.as_ref())
                .flatten()
        }
        ExprKind::Index { base, index } => match &picked_text(p, base, pick)?.kind {
            ExprKind::Array(items) => items.get(at(index)?),
            _ => None,
        },
        ExprKind::Field { base, field } => {
            if let ExprKind::Index { base: t, index } = &base.kind
                && let ExprKind::Name(Name::Table(t)) = t.kind
            {
                let d = &p.tables[t.index()];
                let row = d.rows.get(at(index)?)?;
                return match d.columns.iter().position(|c| c == field) {
                    Some(j) => row.cells.get(j),
                    None => p.records[d.record.index()].fields[field.index()]
                        .default
                        .as_ref(),
                };
            }
            match &picked_text(p, base, pick)?.kind {
                ExprKind::Record { fields, .. } => fields.get(field.index()),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The index an element `e` picks by, and how many elements its array
/// holds; None where `e` is no element of a constant array at an index
/// that names a place, a local or a parameter.
fn pick_of(p: &ast::Program, e: &ast::Expr) -> Option<(Name, usize)> {
    match &e.kind {
        ExprKind::Field { base, .. } => pick_of(p, base),
        ExprKind::Index { base, index } => {
            let ExprKind::Name(n) = index.kind else {
                return None;
            };
            if crate::fold::fold(p, index).is_some() {
                return None;
            }
            let len = match &base.kind {
                ExprKind::Name(Name::Table(t)) => p.tables[t.index()].rows.len(),
                _ => match &picked_text(p, base, None)?.kind {
                    ExprKind::Array(items) => items.len(),
                    _ => return None,
                },
            };
            Some((n, len))
        }
        _ => None,
    }
}

/// Whether `e` is a literal text, holes or none.
fn literal(e: &ast::Expr) -> bool {
    matches!(e.kind, ExprKind::Text(_) | ExprKind::Template(_))
}

impl Lower<'_> {
    /// The index a dialog's or a menu's texts (or a variable-font say's) are
    /// picked by, and the sites it takes: None where every text is a
    /// literal, or one is neither a literal nor an element [`pick_of`]
    /// finds, all at one index, whose every value gives a literal.
    pub(crate) fn picker<'w>(
        &self,
        o: &ast::Origin,
        w: &'w Wait,
    ) -> Option<(&'w ast::Expr, usize)> {
        let mut texts: Vec<&ast::Expr> = Vec::new();
        match w {
            Wait::Dialog { text, choice } => {
                texts.push(text);
                if let Some(c) = choice
                    && let ExprKind::Array(items) = &c.kind
                {
                    texts.extend(items);
                }
            }
            // A say in a variable font is laid out at compile time as a
            // dialog's text is; in a fixed font it types a stored text.
            Wait::Say { text, .. } if self.var_box(o).ok().flatten().is_some() => {
                texts.push(text);
            }
            Wait::Menu(m) => match &m.source {
                MenuSource::Items(items) => texts.extend(items),
                _ => return None,
            },
            _ => return None,
        }
        let p = self.m.p;
        let mut found: Option<(&ast::Expr, Name, usize)> = None;
        for t in texts.into_iter().filter(|t| !literal(t)) {
            let (n, len) = pick_of(p, t)?;
            let ExprKind::Index { index, .. } = &index_of(t)?.kind else {
                return None;
            };
            found = match found {
                None => Some((index, n, len)),
                Some((_, m, _)) if m != n => return None,
                Some((i, m, l)) => Some((i, m, l.min(len))),
            };
            let (_, _, len) = found?;
            for v in 0..len {
                if !picked_text(p, t, Some((n, v as i64))).is_some_and(literal) {
                    return None;
                }
            }
        }
        let (index, _, cases) = found?;
        (1..=MOST_CASES).contains(&cases).then_some((index, cases))
    }

    /// `await w` whose texts `index` picks, a site per value below `cases`,
    /// and when `keep`, its `Choice` in temporaries after it.
    pub(crate) fn await_picked(
        &mut self,
        o: &ast::Origin,
        w: &Wait,
        index: &ast::Expr,
        cases: usize,
        keep: bool,
    ) -> Result<Option<(Operand, Operand)>, LowerError> {
        let ExprKind::Name(name) = index.kind else {
            return Err(LowerError::Internal("a pick by no name".into()));
        };
        let v = self.expr(index)?;
        let starts: Vec<_> = (0..cases).map(|_| self.new_block(o)).collect();
        for (k, &start) in starts.iter().enumerate() {
            if k + 1 == cases {
                self.finish(o, Term::Goto(start));
                break;
            }
            let next = self.new_block(o);
            let cond = Cond::Compare {
                op: Compare::Eq,
                a: v.clone(),
                b: Operand::Imm {
                    value: k as i64,
                    ty: v.ty(),
                },
            };
            self.finish(
                o,
                Term::If {
                    cond,
                    then: start,
                    otherwise: next,
                },
            );
            self.enter(next);
        }
        // Every site starts before any waits, so each reads the locals
        // the `await` sees.
        let mut sites = Vec::with_capacity(cases);
        for (k, &start) in starts.iter().enumerate() {
            self.enter(start);
            let saved = (self.literals.pick, self.literals.case);
            self.literals.pick = Some((name, k as i64));
            self.literals.case = k + 1;
            let site = self.wait_site(o, w);
            (self.literals.pick, self.literals.case) = saved;
            sites.push((site?, self.here(o)));
        }
        let join = self.new_block(o);
        let mut kept = None;
        for (site, from) in sites {
            self.enter(from);
            self.wait_steps(o, site)?;
            if keep {
                let r = self.wait_result(o, site)?;
                if kept.as_ref().is_some_and(|k| *k != r) {
                    return Err(LowerError::Internal("picked sites' results apart".into()));
                }
                kept = Some(r);
            }
            self.finish(o, Term::Goto(join));
        }
        self.enter(join);
        Ok(kept)
    }
}

/// The `Index` an element picks through.
fn index_of(e: &ast::Expr) -> Option<&ast::Expr> {
    match &e.kind {
        ExprKind::Field { base, .. } => index_of(base),
        ExprKind::Index { .. } => Some(e),
        _ => None,
    }
}
