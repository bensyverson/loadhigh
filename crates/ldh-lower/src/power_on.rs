//! Computed power-on starts (04 ▸ Power-on). The start image holds the
//! numbers the lowering folds (fold.rs); a start it cannot fold (a `var`
//! started from a `fn` call, from another `var`, from a record built of
//! them) and a top-level `let` it cannot fold are computed by code that
//! power-on runs once, after the image is written and before tick 0: each
//! such `let` into its own WRAM cell first, then each such `var`, in the
//! order the interpreter starts them (each used std module's first, then
//! the program's, file by file, in declaration order). A `let` that folds
//! keeps folding, so a program that folds every start lowers as before.
//!
//! A `let` gets a cell only when code the lowering reaches names it: the
//! trails, their `when` conditions, the computed starts, the other cells'
//! definitions, and every `proc`, `fn` and default these reach. A
//! constant no path reads is not computed, which only an evaluation that
//! faults could show, and the checker refuses one (D-LET-FAULTS). A name
//! this scan misses finds no cell and is refused where it is lowered, so a
//! miss never builds a program that reads a cell never written.
//!
//! A start may read a map (a `let` cannot: the checker). No scene has
//! started, so a `ram` map's cells are its data there; the `ram` maps a
//! start can read are listed, so that their shadows are placed where
//! power-on can load them all at once (scene_maps.rs).

use std::collections::HashMap;

use ldh_ir::ast::{
    self, Arg, AssetData, AssetId, Builtin, Callee, ExprKind, GlobalId, MapCells, Name, PlaceBase,
    PlaceSeg, StmtKind,
};
use ldh_ir::lir::{EndAction, ScriptOwner, Term};

use crate::LowerError;
use crate::code::{Lower, ScriptCode, Turn};
use crate::composite::size;
use crate::model::Model;
use crate::reach::{expr_children, stmt_roots, visit_reach};
use crate::statics::{Slot, Statics};

/// The starts power-on computes, each list in the order it runs.
#[derive(Clone, Debug, Default)]
pub(crate) struct PowerOn {
    /// The `let`s kept in cells, each after every cell its definition
    /// reads.
    pub lets: Vec<GlobalId>,
    /// The `var`s whose start is code, in start order.
    pub vars: Vec<GlobalId>,
    /// The `ram` maps a computed `var`'s start can read: one it names,
    /// or, through any other map value, every one of that value's tileset.
    pub maps: Vec<AssetId>,
}

impl PowerOn {
    pub fn is_empty(&self) -> bool {
        self.lets.is_empty() && self.vars.is_empty()
    }

    /// Each cell's slot by its global's id, its word `wLet_<name>` placed
    /// by `word` (name, bytes; the address).
    pub fn cells(
        &self,
        m: &Model<'_>,
        word: &mut dyn FnMut(String, u16) -> u16,
    ) -> Vec<(u32, Slot)> {
        let mut out = Vec::new();
        for &g in &self.lets {
            let d = &m.p.globals[g.index()];
            // needs_cell held only a `let` whose type has leaves.
            let Some(leaves) = crate::composite::leaves(m.p, &d.ty, m.refs) else {
                continue;
            };
            let offset = word(format!("wLet_{}", d.name), size(&leaves));
            out.push((g.0, Slot { offset, leaves }));
        }
        out
    }

    /// Finds the computed starts of `m`'s program.
    pub fn of(m: &Model<'_>) -> PowerOn {
        let p = m.p;
        let mut vars: Vec<GlobalId> = m
            .vars
            .iter()
            .copied()
            .filter(|&g| {
                let d = &p.globals[g.index()];
                // A saved var whose type holds text is always computed: its
                // text leaves are wide (question 996 (a)), and a folded
                // narrow value cannot fill them; the code stores it, which
                // the wide path lowers.
                let text = d.saved && crate::composite::holds_text(p, &d.ty);
                d.value
                    .as_ref()
                    .is_some_and(|v| text || !folds(m, v, &d.ty))
            })
            .collect();
        // 04 ▸ Power-on: the std modules' files, numbered after the
        // program's, start first (ldh-interp model.rs ▸
        // vars_in_start_order).
        let own = m.own_files();
        vars.sort_by_key(|&g| {
            let o = &p.globals[g.index()].origin;
            ((o.file.0 as usize) < own, o.file.0, o.span.start)
        });

        // Every `let` reached, and what each cell's definition reads.
        let mut reads: HashMap<u32, Vec<GlobalId>> = HashMap::new();
        let mut found: Vec<GlobalId> = Vec::new();
        let mut roots = Vec::new();
        for t in m
            .kind_trails
            .iter()
            .chain(&m.scene_trails)
            .flatten()
            .filter(|t| !t.is_branch())
        {
            named_in_block(m, t.block, &mut roots);
            if let Some(w) = t.when {
                named_in_expr(m, w, &mut roots);
            }
        }
        for &g in &vars {
            named_in_block(m, &vec![assign(p, g)], &mut roots);
        }
        // The raster fills' bands (raster.rs).
        for band in crate::raster::shown_bands(m) {
            named_in_expr(m, &band.value, &mut roots);
        }
        let mut work = roots;
        while let Some(g) = work.pop() {
            if reads.contains_key(&g.0) {
                continue;
            }
            let mut own = Vec::new();
            named_in_block(m, &vec![assign(p, g)], &mut own);
            work.extend(own.iter().copied());
            reads.insert(g.0, own);
            found.push(g);
        }

        // Each cell after the cells its definition reads (the checker
        // refuses a cycle, D-RECURSION), from declaration order, without
        // recursion, since a chain of constants may be long.
        found.sort_by_key(|g| {
            let o = &p.globals[g.index()].origin;
            (o.file.0, o.span.start)
        });
        let mut lets = Vec::new();
        let mut done: HashMap<u32, bool> = HashMap::new();
        for &root in &found {
            let mut stack = vec![(root, 0usize)];
            while let Some((g, next)) = stack.pop() {
                if next == 0 && done.contains_key(&g.0) {
                    continue;
                }
                done.entry(g.0).or_insert(false);
                let deps = &reads[&g.0];
                match deps.get(next) {
                    Some(&d) => {
                        stack.push((g, next + 1));
                        if !done.contains_key(&d.0) {
                            stack.push((d, 0));
                        }
                    }
                    None => {
                        done.insert(g.0, true);
                        lets.push(g);
                    }
                }
            }
        }
        let maps = ram_maps_read(m, &vars);
        PowerOn { lets, vars, maps }
    }
}

/// [`PowerOn::maps`] for the computed starts `vars`.
fn ram_maps_read(m: &Model<'_>, vars: &[GlobalId]) -> Vec<AssetId> {
    let p = m.p;
    // Each map value read: a named map, or a tileset's (None: any).
    let mut named: Vec<AssetId> = Vec::new();
    let mut handles: Vec<Option<AssetId>> = Vec::new();
    for &g in vars {
        visit_reach(m, &vec![assign(p, g)], &mut |s| {
            let mut stack: Vec<&ast::Expr> = stmt_roots(s).into_iter().collect();
            if let StmtKind::Assign { place, .. } = &s.kind {
                stack.extend(place.segs.iter().filter_map(|seg| match seg {
                    PlaceSeg::Index { index, .. } => Some(&**index),
                    _ => None,
                }));
            }
            let mut seen: Vec<ast::DefaultOf> = Vec::new();
            while let Some(e) = stack.pop() {
                if let ExprKind::Default(d) = &e.kind {
                    if !seen.contains(d) {
                        seen.push(*d);
                        stack.extend(crate::composite::default_of(p, d));
                    }
                    continue;
                }
                if let ExprKind::Call(c) = &e.kind
                    && matches!(
                        c.callee,
                        Callee::Builtin(Builtin::TileAt | Builtin::PropsAt)
                    )
                    && let Some(Arg::Value(map)) = c.args.first()
                {
                    match (&map.kind, &map.ty) {
                        (ExprKind::Name(Name::Asset(a)), _) => named.push(*a),
                        (_, ast::Type::Map(tileset)) => handles.push(Some(*tileset)),
                        _ => handles.push(None),
                    }
                }
                stack.extend(expr_children(e));
            }
        });
    }
    (0..p.assets.len() as u32)
        .map(AssetId)
        .filter(|a| match &p.assets[a.index()].data {
            AssetData::Map(d) if d.storage.cells == MapCells::Ram => {
                named.contains(a) || handles.iter().any(|t| t.is_none_or(|t| t == d.tileset))
            }
            _ => false,
        })
        .collect()
}

/// Whether `e`, a start of type `t`, folds to its leaves' numbers.
fn folds(m: &Model<'_>, e: &ast::Expr, t: &ast::Type) -> bool {
    let n = crate::composite::leaves(m.p, t, m.refs).map(|l| l.len());
    crate::composite::fold_leaves_in(m.p, e, m.refs).is_some_and(|v| Some(v.len()) == n)
}

/// Whether global `g` is a `let` that needs a cell: one whose definition
/// does not fold and whose type has leaves (any other is refused where it
/// is read, as before).
fn needs_cell(m: &Model<'_>, g: GlobalId) -> bool {
    let d = &m.p.globals[g.index()];
    d.mutability != ast::Mutability::Var
        && crate::composite::leaves(m.p, &d.ty, m.refs).is_some()
        && d.value.as_ref().is_some_and(|v| !folds(m, v, &d.ty))
}

/// `g = its definition`, the statement power-on runs for a start.
fn assign(p: &ast::Program, g: GlobalId) -> ast::Stmt {
    let d = &p.globals[g.index()];
    let value = d.value.clone().expect("a computed start has a value");
    ast::Stmt {
        origin: d.origin,
        kind: StmtKind::Assign {
            place: ast::Place::base(d.ty.clone(), d.origin, PlaceBase::Name(Name::Global(g))),
            value,
        },
    }
}

/// The cell `let`s code `block` reaches names, through its calls.
fn named_in_block(m: &Model<'_>, block: &ast::Block, out: &mut Vec<GlobalId>) {
    visit_reach(m, block, &mut |s| {
        for e in stmt_roots(s) {
            named_in_expr(m, e, out);
        }
        if let StmtKind::Assign { place, .. } = &s.kind {
            for seg in &place.segs {
                if let PlaceSeg::Index { index, .. } = seg {
                    named_in_expr(m, index, out);
                }
            }
        }
    });
}

/// The cell `let`s `e` names, through the defaults it leaves out. The
/// bodies of the callables it calls are `visit_reach`'s.
fn named_in_expr(m: &Model<'_>, e: &ast::Expr, out: &mut Vec<GlobalId>) {
    let mut seen: Vec<ast::DefaultOf> = Vec::new();
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        match &e.kind {
            ExprKind::Name(Name::Global(g)) => {
                if needs_cell(m, *g) && !out.contains(g) {
                    out.push(*g);
                }
            }
            ExprKind::Default(d) => {
                if !seen.contains(d) {
                    seen.push(*d);
                    stack.extend(crate::composite::default_of(m.p, d));
                }
            }
            _ => stack.extend(expr_children(e)),
        }
    }
}

/// The code power-on runs: each cell's definition stored, then each
/// computed `var`'s start, ending in a return; None with none. It is
/// lowered with the trails, so the `fn`s it calls are lowered as routines
/// (routines.rs), then taken out as the program's power-on routine
/// (program.rs). The owner is a stand-in: a start names no field (03 ▸
/// Records, D-VAR-NOT-STARTED), and it runs in no scene.
pub(crate) fn code(
    m: &Model<'_>,
    statics: &Statics,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<Option<ScriptCode>, LowerError> {
    let power = &statics.power_on;
    if power.is_empty() {
        return Ok(None);
    }
    let stmts: ast::Block = power
        .lets
        .iter()
        .chain(&power.vars)
        .map(|&g| assign(m.p, g))
        .collect();
    let o = &stmts[0].origin;
    let mut l = Lower::new(
        m,
        statics,
        ScriptOwner::Scene(0),
        EndAction::Ret,
        site_count,
        site_pooled,
        literals,
    );
    l.turn = Turn::NESTED;
    l.run_scenes = Some(Vec::new());
    let entry = l.new_block(o);
    l.enter(entry);
    l.block(&stmts)?;
    if l.reached() {
        l.finish(o, Term::Return);
    }
    Ok(Some(l.finish_script(entry)))
}
