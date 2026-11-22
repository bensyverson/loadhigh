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

use ldh_ir::ast::{self, ExprKind, MenuOption, MenuSource, Name, Wait};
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

    /// A menu's `start` known only at the `await`, and the sites it takes:
    /// one per item it can name, the last `start` the menu gives counting,
    /// as the interpreter's menu.rs reads its options in order.
    pub(crate) fn run_time_start<'w>(&self, w: &'w Wait) -> Option<(&'w ast::Expr, usize)> {
        let Wait::Menu(m) = w else { return None };
        let MenuSource::Items(items) = &m.source else {
            return None;
        };
        let e = m.options.iter().rev().find_map(|x| match x {
            MenuOption::Start(e) => Some(e),
            _ => None,
        })?;
        crate::fold::fold(self.m.p, e)
            .is_none()
            .then_some((e, items.len().max(1)))
    }

    /// Whether `e` is known at compile time, as [`Lower::constant`] takes
    /// it.
    pub(crate) fn known(&self, e: &ast::Expr) -> bool {
        crate::fold::fold(self.m.p, e).is_some_and(|v| v.ty().frac() == 0)
    }

    /// A menu's `disabled` items known only at the `await`, in the order
    /// the menu gives them, and the sites each takes: one per item it can
    /// name and one for any value naming none, which disables nothing, as
    /// the interpreter's menu.rs reads them.
    pub(crate) fn run_time_disabled<'w>(&self, w: &'w Wait) -> Option<(Vec<&'w ast::Expr>, usize)> {
        let Wait::Menu(m) = w else { return None };
        let MenuSource::Items(items) = &m.source else {
            return None;
        };
        let es: Vec<&ast::Expr> = m
            .options
            .iter()
            .filter_map(|x| match x {
                MenuOption::Disabled(es) => Some(es),
                _ => None,
            })
            .flatten()
            .filter(|e| !self.known(e))
            .collect();
        (!es.is_empty()).then_some((es, items.len() + 1))
    }

    /// `await w` laid out as a site per value of what it is known by only
    /// at the `await`: its texts' index `pick` (a site per value below its
    /// count, the last for any past it) and its menu's `start` (a site per
    /// item, item 0's for any value naming none, from which the
    /// interpreter moves on as from 0) and each of its run-time `disabled`
    /// items (a site per item, and the last for any value naming none), a
    /// site per combination; and when `keep`, its `Choice` in temporaries
    /// after it.
    pub(crate) fn await_picked(
        &mut self,
        o: &ast::Origin,
        w: &Wait,
        pick: Option<(&ast::Expr, usize)>,
        start: Option<(&ast::Expr, usize)>,
        disabled: Option<(Vec<&ast::Expr>, usize)>,
        keep: bool,
    ) -> Result<Option<(Operand, Operand)>, LowerError> {
        let name = match pick {
            Some((index, _)) => {
                let ExprKind::Name(name) = index.kind else {
                    return Err(LowerError::Internal("a pick by no name".into()));
                };
                Some(name)
            }
            None => None,
        };
        let (picks, starts) = (pick.map_or(1, |p| p.1), start.map_or(1, |s| s.1));
        let (des, values) = disabled.unwrap_or_default();
        let combos = (0..des.len()).try_fold(1usize, |n, _| n.checked_mul(values));
        if !des.is_empty()
            && combos
                .and_then(|c| c.checked_mul(picks * starts))
                .is_none_or(|n| n > MOST_CASES)
        {
            return Err(self.unsupported(
                &format!(
                    "a menu laid out as more than {MOST_CASES} sites (a site per value of each run-time `disabled` item, times its run-time `start`'s and its texts' picks)"
                ),
                o,
            ));
        }
        if picks * starts > MOST_CASES {
            return Err(self.unsupported(
                &format!(
                    "a menu laid out as more than {MOST_CASES} sites (a site per value of its run-time `start`, times its texts' picks)"
                ),
                o,
            ));
        }
        let pv = pick.map(|(index, _)| self.expr(index)).transpose()?;
        let sv = start.map(|(e, _)| self.expr(e)).transpose()?;
        let dvs = des
            .iter()
            .map(|e| self.expr(e))
            .collect::<Result<Vec<_>, _>>()?;
        // Each pick's block, the last taking every value past the others;
        // then in each, each start's, item 0's taking every other value.
        let mut blocks = Vec::with_capacity(picks * starts);
        let by_pick = self.switch(o, pv.as_ref(), (0..picks).collect(), picks - 1);
        for (k, b) in by_pick.into_iter().enumerate() {
            self.enter(b);
            let by_start = self.switch(o, sv.as_ref(), (1..starts).chain([0]).collect(), 0);
            let mut by_start: Vec<(usize, ldh_ir::lir::BlockId)> =
                (1..starts).chain([0]).zip(by_start).collect();
            by_start.sort_unstable_by_key(|&(s, _)| s);
            for (s, b) in by_start {
                // In each, each disabled item's, the last (naming no
                // item) taking every value past the items.
                let mut level = vec![(Vec::new(), b)];
                for dv in &dvs {
                    let mut next = Vec::with_capacity(level.len() * values);
                    for (pre, b) in level {
                        self.enter(b);
                        let by_value = self.switch(o, Some(dv), (0..values).collect(), values - 1);
                        for (v, b) in by_value.into_iter().enumerate() {
                            let mut vs: Vec<i64> = pre.clone();
                            vs.push(v as i64);
                            next.push((vs, b));
                        }
                    }
                    level = next;
                }
                blocks.extend(level.into_iter().map(|(vs, b)| (k, s, vs, b)));
            }
        }
        // Every site starts before any waits, so each reads the locals
        // the `await` sees.
        let mut sites = Vec::with_capacity(blocks.len());
        for (i, (k, s, vs, b)) in blocks.into_iter().enumerate() {
            self.enter(b);
            let saved = (self.literals.pick, self.literals.case, self.literals.start);
            let saved_disabled = self.literals.disabled.take();
            self.literals.pick = name.map(|n| (n, k as i64));
            self.literals.start = start.map(|_| s as i64);
            self.literals.disabled = (!dvs.is_empty()).then_some(vs);
            self.literals.case = i + 1;
            let site = self.wait_site(o, w);
            (self.literals.pick, self.literals.case, self.literals.start) = saved;
            self.literals.disabled = saved_disabled;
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

    /// A block per value of `values`, entered when `v` equals it, the
    /// one at `default`'s place in `values` (tested last) when it equals
    /// none of the others; one block when there is no `v`. Ends the
    /// current block.
    fn switch(
        &mut self,
        o: &ast::Origin,
        v: Option<&Operand>,
        values: Vec<usize>,
        default: usize,
    ) -> Vec<ldh_ir::lir::BlockId> {
        let blocks: Vec<_> = values.iter().map(|_| self.new_block(o)).collect();
        let Some(v) = v else {
            self.finish(o, Term::Goto(blocks[0]));
            return blocks;
        };
        for (&k, &b) in values.iter().zip(&blocks) {
            if k == default {
                continue;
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
                    then: b,
                    otherwise: next,
                },
            );
            self.enter(next);
        }
        let d = values.iter().position(|&k| k == default).unwrap_or(0);
        self.finish(o, Term::Goto(blocks[d]));
        blocks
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
