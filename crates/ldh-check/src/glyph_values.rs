//! What a drawn text can be, for D-FONT-MISSING-GLYPH (font_glyphs.rs):
//! the literal texts an expression's value can take, and which of a
//! callable's text parameters its code draws, and in what font.
//!
//! A text that is no literal is judged where it is a constant's: a
//! top-level `let`, an element of a constant array, a table's column or a
//! field of a `let` array of records (the forms ldh-lower picked_waits.rs
//! picks at an `await`), an `if`'s two arms, and an argument left out for
//! its default. An element at a constant index is the one it picks (a
//! literal, or a top-level `let` the checker folds: question 985, each
//! scene saying its own language's element); at any other index it is
//! every element. A call of a `fn` is each value the fn returns, a
//! parameter returned being the call's argument for it (settled once per
//! fn, callees first, so a chain of fns costs its length); a `let` that
//! only renames another is followed at no depth. A local's value, a field
//! of an actor or a scene, an array or record a fn takes as a parameter
//! and picks from, and a template's holes are not followed.

use std::collections::{HashMap, HashSet};

use ldh_ir::ast::{
    self, Arg, AssetId, CallableId, Callee, Expr, ExprKind, MenuSource, Mutability, Name, ParamIx,
    StmtKind, Wait,
};
use ldh_ir::reach::{default_of, direct_callees, expr_children, stmt_roots, visit};

/// How deep a tree of constants is followed (an `if`'s arms, an element,
/// a field, a default); a chain of `let`s each naming the one before costs
/// none. The checker refuses a cycle of constants, so this only bounds a
/// refused program's tree.
const DEPTH: usize = 32;

/// A value an expression can be: a literal as written where it is
/// declared, or (only inside a fn) the argument its caller passes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Shape<'p> {
    Lit(&'p Expr),
    Param(ParamIx),
}

impl PartialEq for Shape<'_> {
    /// A literal is the one node, not an equal one elsewhere.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Shape::Lit(a), Shape::Lit(b)) => std::ptr::eq(*a, *b),
            (Shape::Param(a), Shape::Param(b)) => a == b,
            _ => false,
        }
    }
}

/// By callable: the values its `return`s give (empty for a proc, a task
/// and a fn that returns none).
pub(crate) type Returns<'p> = Vec<Vec<Shape<'p>>>;

/// The values each `fn` of `p` returns, settled callees first so that a
/// call finds its callee's values already known.
pub(crate) fn returns(p: &ast::Program) -> Returns<'_> {
    let mut rets: Returns<'_> = vec![Vec::new(); p.callables.len()];
    for id in callees_first(p) {
        let c = &p.callables[id.index()];
        if c.kind != ast::CallableKind::Fn {
            continue;
        }
        let mut out: Vec<Shape<'_>> = Vec::new();
        visit(&c.body.block, &mut |s| {
            if let StmtKind::Return(Some(e)) = &s.kind {
                for v in shapes(p, &rets, e, DEPTH) {
                    if !out.contains(&v) {
                        out.push(v);
                    }
                }
            }
        });
        rets[id.index()] = out;
    }
    rets
}

/// The font a drawn text takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Drawn {
    /// A font the statement knows wherever it runs: a `text`'s clause or
    /// the game font (None: the built-in, never judged).
    Font(Option<AssetId>),
    /// The message box's font of the scene that runs the code.
    Box,
}

/// The literal texts (a `Text` or a `Template`) `e` can be.
pub(crate) fn texts<'p>(p: &'p ast::Program, r: &Returns<'p>, e: &'p Expr) -> Vec<&'p Expr> {
    let mut out = Vec::new();
    for s in shapes(p, r, e, DEPTH) {
        if let Shape::Lit(s) = s
            && matches!(s.kind, ExprKind::Text(_) | ExprKind::Template(_))
        {
            out.push(s);
        }
    }
    out
}

/// The literal arrays a dialog's `choice` can be, each item's texts.
pub(crate) fn choice_texts<'p>(p: &'p ast::Program, r: &Returns<'p>, e: &'p Expr) -> Vec<&'p Expr> {
    let mut out = Vec::new();
    for s in shapes(p, r, e, DEPTH) {
        if let Shape::Lit(s) = s
            && let ExprKind::Array(items) = &s.kind
        {
            items.iter().for_each(|i| out.extend(texts(p, r, i)));
        }
    }
    out
}

/// The constant shapes `e` can be: a literal text, array or record, as
/// written where it is declared.
fn shapes<'p>(p: &'p ast::Program, r: &Returns<'p>, e: &'p Expr, depth: usize) -> Vec<Shape<'p>> {
    // A `let` that only renames another is the other; the bound stops a
    // refused program's cycle of them.
    let mut e = e;
    for _ in 0..=p.globals.len() {
        let ExprKind::Name(Name::Global(g)) = &e.kind else {
            break;
        };
        match p.globals.get(g.index()) {
            Some(d) if d.mutability == Mutability::Let => match &d.value {
                Some(v) => e = v,
                None => break,
            },
            _ => break,
        }
    }
    let Some(depth) = depth.checked_sub(1) else {
        return Vec::new();
    };
    // The literals of `e`, each value an element or field of a literal.
    let lits = |e: &'p Expr| -> Vec<&'p Expr> {
        shapes(p, r, e, depth)
            .into_iter()
            .filter_map(|s| match s {
                Shape::Lit(l) => Some(l),
                Shape::Param(_) => None,
            })
            .collect()
    };
    match &e.kind {
        ExprKind::Text(_)
        | ExprKind::Template(_)
        | ExprKind::Array(_)
        | ExprKind::Record { .. } => {
            vec![Shape::Lit(e)]
        }
        ExprKind::Name(Name::Param(ix)) => vec![Shape::Param(*ix)],
        ExprKind::Call(c) => {
            let Callee::Fn(id) = c.callee else {
                return Vec::new();
            };
            let mut out = Vec::new();
            for v in r.get(id.index()).into_iter().flatten() {
                match v {
                    Shape::Lit(_) => out.push(*v),
                    Shape::Param(j) => {
                        if let Some(Arg::Value(a)) = c.args.get(j.index()) {
                            out.extend(shapes(p, r, a, depth));
                        }
                    }
                }
            }
            out
        }
        ExprKind::Default(d) => default_of(p, d).map_or_else(Vec::new, |v| shapes(p, r, v, depth)),
        ExprKind::If {
            then, otherwise, ..
        } => {
            let mut out = shapes(p, r, then, depth);
            out.extend(shapes(p, r, otherwise, depth));
            out
        }
        ExprKind::Index { base, index } => {
            let at = constant_index(p, index, depth);
            let mut out = Vec::new();
            for s in lits(base) {
                let ExprKind::Array(items) = &s.kind else {
                    continue;
                };
                match at {
                    Some(i) => {
                        if let Some(item) = items.get(i) {
                            out.extend(shapes(p, r, item, depth));
                        }
                    }
                    None => items
                        .iter()
                        .for_each(|i| out.extend(shapes(p, r, i, depth))),
                }
            }
            out
        }
        ExprKind::Field { base, field } => {
            if let Some(cells) = table_cells(p, base, *field, depth) {
                return cells
                    .into_iter()
                    .flat_map(|c| shapes(p, r, c, depth))
                    .collect();
            }
            let mut out = Vec::new();
            for s in lits(base) {
                if let ExprKind::Record { fields, .. } = &s.kind
                    && let Some(f) = fields.get(field.index())
                {
                    out.extend(shapes(p, r, f, depth));
                }
            }
            out
        }
        _ => Vec::new(),
    }
}

/// Column `field` of the table rows `base` names (`T[i]`, every row at an
/// index that is no constant, or a named row `T.ROW`), each row's cell or
/// the record's default where the table leaves the column out; None where
/// `base` names no table's row.
fn table_cells<'p>(
    p: &'p ast::Program,
    base: &'p Expr,
    field: ast::FieldIx,
    depth: usize,
) -> Option<Vec<&'p Expr>> {
    let (table, rows): (&ast::TableDecl, Vec<usize>) = match &base.kind {
        ExprKind::Index { base: t, index } => {
            let ExprKind::Name(Name::Table(t)) = t.kind else {
                return None;
            };
            let d = p.tables.get(t.index())?;
            match constant_index(p, index, depth) {
                Some(i) => (d, vec![i]),
                None => (d, (0..d.rows.len()).collect()),
            }
        }
        ExprKind::Row(t, r) => (p.tables.get(t.index())?, vec![r.index()]),
        _ => return None,
    };
    let column = table.columns.iter().position(|c| *c == field);
    let mut out = Vec::new();
    for r in rows {
        let Some(row) = table.rows.get(r) else {
            continue;
        };
        let cell = match column {
            Some(j) => row.cells.get(j),
            None => p
                .records
                .get(table.record.index())
                .and_then(|rec| rec.fields.get(field.index()))
                .and_then(|f| f.default.as_ref()),
        };
        out.extend(cell);
    }
    Some(out)
}

/// The value of index `e` where it is a constant: an integer literal, or
/// a top-level `let` whose value is one, converted or not.
fn constant_index(p: &ast::Program, e: &Expr, depth: usize) -> Option<usize> {
    let depth = depth.checked_sub(1)?;
    match &e.kind {
        ExprKind::Const(v) => usize::try_from(v.raw()).ok(),
        ExprKind::Convert { value, .. } => constant_index(p, value, depth),
        ExprKind::Name(Name::Global(g)) => {
            let d = p.globals.get(g.index())?;
            if d.mutability != Mutability::Let {
                return None;
            }
            constant_index(p, d.value.as_ref()?, depth)
        }
        _ => None,
    }
}

/// By callable and parameter: the fonts each text parameter is drawn in,
/// by the callable's own draws and those of the callables it passes the
/// parameter on to.
pub(crate) type ParamDraws = HashMap<(CallableId, ParamIx), HashSet<Drawn>>;

/// The draws of every callable's text parameters in program `p`, whose
/// game font is `game`.
pub(crate) fn param_draws(p: &ast::Program, game: Option<AssetId>) -> ParamDraws {
    let mut draws = ParamDraws::new();
    let order = callees_first(p);
    // Each pass carries a parameter's fonts up every chain of calls: the
    // call graph is acyclic (04 §5) and `order` puts each callable after
    // its callees, so the first pass settles them and the second finds no
    // change (passes in declaration order once took one per link of a
    // chain: leaf `xskPjX`). A refused program's cycle settles in more.
    for _ in 0..=p.callables.len() {
        let mut changed = false;
        for &id in &order {
            let c = &p.callables[id.index()];
            let mut found: Vec<(ParamIx, Drawn)> = Vec::new();
            visit(&c.body.block, &mut |s| {
                sites(s, game, &mut |site| match site {
                    Site::Draw(e, d) => {
                        if let ExprKind::Name(Name::Param(ix)) = e.kind {
                            found.push((ix, d));
                        }
                    }
                    Site::Choice(e) => {
                        if let ExprKind::Name(Name::Param(ix)) = e.kind {
                            found.push((ix, Drawn::Box));
                        }
                    }
                    Site::Arg(callee, j, e) => {
                        if let ExprKind::Name(Name::Param(ix)) = e.kind
                            && let Some(ds) = draws.get(&(callee, j))
                        {
                            found.extend(ds.iter().map(|d| (ix, *d)));
                        }
                    }
                })
            });
            for (ix, d) in found {
                changed |= draws.entry((id, ix)).or_default().insert(d);
            }
        }
        if !changed {
            break;
        }
    }
    draws
}

/// Every callable of `p`, each after the callables it calls, through the
/// defaults it leaves out too (where a cycle lets it, which only a refused
/// program has): a depth-first post-order over `direct_callees`, kept on a
/// stack of its own, not the thread's, since a chain of calls is as long
/// as the program.
fn callees_first(p: &ast::Program) -> Vec<CallableId> {
    let callees: Vec<Vec<CallableId>> = p
        .callables
        .iter()
        .map(|c| direct_callees(p, &c.body.block))
        .collect();
    let mut placed = vec![false; p.callables.len()];
    let mut order = Vec::with_capacity(p.callables.len());
    for root in 0..p.callables.len() {
        if placed[root] {
            continue;
        }
        placed[root] = true;
        // Each callable entered, and how many of its callees are seen.
        let mut stack = vec![(root, 0usize)];
        while let Some((at, next)) = stack.last_mut() {
            let Some(&callee) = callees[*at].get(*next) else {
                order.push(CallableId(*at as u32));
                stack.pop();
                continue;
            };
            *next += 1;
            if !placed[callee.index()] {
                placed[callee.index()] = true;
                stack.push((callee.index(), 0));
            }
        }
    }
    order
}

/// A place statement code draws a text, or passes one on.
pub(crate) enum Site<'s> {
    /// A text drawn in a font.
    Draw(&'s Expr, Drawn),
    /// A dialog's choice, its items drawn in the box's font.
    Choice(&'s Expr),
    /// Argument `j` of a call of a callable, by value.
    Arg(CallableId, ParamIx, &'s Expr),
}

/// Every site of statement `s`'s own (not its nested blocks'), its
/// expressions' awaits and calls included; `game` is the game font.
pub(crate) fn sites<'s>(s: &'s ast::Stmt, game: Option<AssetId>, f: &mut dyn FnMut(Site<'s>)) {
    match &s.kind {
        StmtKind::Text(t) => f(Site::Draw(&t.text, Drawn::Font(t.font.or(game)))),
        StmtKind::Await(w) => wait(w, game, f),
        StmtKind::Call(c) => call(c, game, f),
        _ => {}
    }
    let mut exprs = stmt_roots(s);
    while let Some(e) = exprs.pop() {
        match &e.kind {
            ExprKind::Await(w) => wait(w, game, f),
            ExprKind::Call(c) => call(c, game, f),
            _ => {}
        }
        exprs.extend(expr_children(e));
    }
}

fn wait<'s>(w: &'s Wait, game: Option<AssetId>, f: &mut dyn FnMut(Site<'s>)) {
    match w {
        Wait::Say { text, .. } => f(Site::Draw(text, Drawn::Box)),
        Wait::Dialog { text, choice } => {
            f(Site::Draw(text, Drawn::Box));
            if let Some(c) = choice {
                f(Site::Choice(c));
            }
        }
        Wait::Menu(m) => {
            if let MenuSource::Items(items) = &m.source {
                items
                    .iter()
                    .for_each(|i| f(Site::Draw(i, Drawn::Font(game))));
            }
        }
        Wait::Task(c) => call(c, game, f),
        Wait::Fade { .. } => {}
    }
}

fn call<'s>(c: &'s ast::Call, game: Option<AssetId>, f: &mut dyn FnMut(Site<'s>)) {
    match c.callee {
        Callee::Builtin(ast::Builtin::Center) => {
            if let Some(Arg::Value(text)) = c.args.first() {
                f(Site::Draw(text, Drawn::Font(game)));
            }
        }
        Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) => {
            for (j, a) in c.args.iter().enumerate() {
                if let Arg::Value(e) = a {
                    f(Site::Arg(id, ParamIx(j as u32), e));
                }
            }
        }
        _ => {}
    }
}
