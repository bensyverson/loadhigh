//! Which canvases' handles flow (04 §7 ▸ Canvases, Revision 1660; review
//! rv264 F1): a canvas mentioned anywhere in the program other than as
//! the canvas argument of a canvas built-in or field or of `blit`, so
//! assigned, stored in a `var`, a field, a record or an array, bound by a
//! `let`, passed, returned or compared, in a test's `set` too. Such a
//! canvas can be reached through a handle from code that never names it,
//! so it is program state, never one scene's; the walk covers every
//! piece of code, reached or not, as the ruling reads "every mention".

use std::collections::{BTreeSet, HashSet};

use crate::ast::{
    self, Arg, AssetId, Builtin, Call, Callee, ExprKind, Name, Program, StmtKind, TestStmt,
};
use crate::reach::{expr_children, place_exprs, stmt_roots, visit};

/// The canvases of `canvases` whose handle flows somewhere in `p`.
pub fn flowed(p: &Program, canvases: &HashSet<AssetId>) -> BTreeSet<AssetId> {
    let mut w = Walk {
        canvases,
        exprs: Vec::new(),
        out: BTreeSet::new(),
    };
    for s in &p.scenes {
        w.owner(s.fields.iter(), &s.handlers, &s.script);
        for setting in &s.settings {
            if let ast::SceneSetting::Map(e) = setting {
                w.exprs.push(e);
            }
        }
    }
    for k in &p.kinds {
        w.owner(k.fields.iter().map(|f| &f.decl), &k.handlers, &k.script);
    }
    for c in &p.callables {
        w.exprs
            .extend(c.params.iter().filter_map(|x| x.default.as_ref()));
        w.block(&c.body.block);
    }
    let fields = (p.records.iter().flat_map(|r| &r.fields))
        .chain(p.protocols.iter().flat_map(|x| &x.fields))
        .chain(
            (p.unions.iter())
                .flat_map(|u| &u.variants)
                .flat_map(|v| &v.fields),
        );
    w.exprs.extend(fields.filter_map(|f| f.default.as_ref()));
    w.exprs
        .extend(p.globals.iter().filter_map(|g| g.value.as_ref()));
    w.exprs
        .extend(p.tables.iter().flat_map(|t| &t.rows).flat_map(|r| &r.cells));
    w.exprs
        .extend(p.rasters.iter().flat_map(|r| &r.bands).map(|b| &b.value));
    // The only asset that holds expressions is a map, in its legend
    // spawns' arguments.
    for a in &p.assets {
        if let ast::AssetData::Map(m) = &a.data {
            w.exprs
                .extend(m.spawns.iter().flat_map(|s| &s.args).map(|a| &a.value));
        }
    }
    for t in &p.tests {
        w.block(&t.body.block);
    }
    w.run();
    w.out
}

/// The walk: a worklist of expressions, so a deep one costs heap, not
/// stack.
struct Walk<'p> {
    canvases: &'p HashSet<AssetId>,
    exprs: Vec<&'p ast::Expr>,
    out: BTreeSet<AssetId>,
}

impl<'p> Walk<'p> {
    /// An owner's fields' defaults, its handlers' tests and bodies, and its
    /// script.
    fn owner(
        &mut self,
        fields: impl Iterator<Item = &'p ast::FieldDecl>,
        handlers: &'p [ast::Handler],
        script: &'p ast::Body,
    ) {
        self.exprs.extend(fields.filter_map(|f| f.default.as_ref()));
        for h in handlers {
            self.exprs.extend(h.when.as_ref());
            if let ast::Trigger::When(e) = &h.trigger {
                self.exprs.push(e);
            }
            self.block(&h.body.block);
        }
        self.block(&script.block);
    }

    /// A block's statements' expressions, a test statement's included.
    fn block(&mut self, block: &'p ast::Block) {
        let mut found: Vec<&'p ast::Stmt> = Vec::new();
        visit(block, &mut |s| found.push(s));
        for s in found {
            match &s.kind {
                StmtKind::Call(c) => self.call(c),
                StmtKind::Test(t) => self.test(t),
                _ => self.exprs.extend(stmt_roots(s)),
            }
        }
    }

    fn test(&mut self, t: &'p TestStmt) {
        match t {
            TestStmt::Set { place, value } => {
                self.exprs.push(value);
                self.exprs.extend(place_exprs(place));
            }
            TestStmt::HoldFor { frames: x, .. } | TestStmt::Tick(x) | TestStmt::Expect(x) => {
                self.exprs.push(x)
            }
            TestStmt::HoldUntil { cond, within, .. } => self.exprs.extend([cond, within]),
            TestStmt::ExpectWithin { frames, cond } => self.exprs.extend([frames, cond]),
            TestStmt::Press(_)
            | TestStmt::Release(_)
            | TestStmt::Screen { .. }
            | TestStmt::Seed(_)
            | TestStmt::Sav(_)
            | TestStmt::PowerCycle => {}
        }
    }

    fn run(&mut self) {
        while let Some(e) = self.exprs.pop() {
            match &e.kind {
                ExprKind::Name(Name::Asset(id)) if self.canvases.contains(id) => {
                    self.out.insert(*id);
                }
                ExprKind::Call(c) | ExprKind::ChainCall(c) => self.call(c),
                _ => self.exprs.extend(expr_children(e)),
            }
        }
    }

    /// A call's operands, a canvas built-in's or `blit`'s canvas argument
    /// passed over when it is a canvas's name: the one mention that lets
    /// no handle out.
    fn call(&mut self, c: &'p Call) {
        let direct = matches!(
            c.callee,
            Callee::Builtin(Builtin::Canvas(_) | Builtin::Blit)
        );
        for (i, a) in c.args.iter().enumerate() {
            match a {
                Arg::Value(x) if direct && i == 0 && self.names_a_canvas(x) => {}
                Arg::Value(x) => self.exprs.push(x),
                Arg::Inout(place) => self.exprs.extend(place_exprs(place)),
            }
        }
    }

    fn names_a_canvas(&self, e: &ast::Expr) -> bool {
        matches!(&e.kind, ExprKind::Name(Name::Asset(id)) if self.canvases.contains(id))
    }
}
