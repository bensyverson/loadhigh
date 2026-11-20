//! The locals a block's statements write: the base of an assignment's
//! place, or of an `&` argument (a `proc`'s or a ring operation's), in a
//! statement or nested in an expression. A local held in temporaries
//! needs real storage for every leaf it may be written through
//! (parts.rs ▸ let_parts), and a binder must not name the temporaries of
//! one (matches.rs ▸ held_leaves; review rv165 F1, F5).

use std::collections::HashSet;

use ldh_ir::ast::{self, Arg, ExprKind, Name, PlaceBase, StmtKind};

use crate::reach::{expr_children, stmt_roots};
use crate::statics::visit;

/// The slots of the locals `block` (and every block nested in it) writes.
pub(crate) fn written_locals(block: &ast::Block) -> HashSet<u32> {
    let mut out = HashSet::new();
    visit(block, &mut |s| {
        match &s.kind {
            StmtKind::Assign { place, .. } => place_base(place, &mut out),
            StmtKind::Call(c) | StmtKind::Await(ast::Wait::Task(c)) => call(c, &mut out),
            _ => {}
        }
        for e in stmt_roots(s) {
            expr(e, &mut out);
        }
    });
    out
}

fn place_base(p: &ast::Place, out: &mut HashSet<u32>) {
    if let PlaceBase::Name(Name::Local(slot)) = &p.base {
        out.insert(slot.0);
    }
    for seg in &p.segs {
        if let ast::PlaceSeg::Index { index, .. } = seg {
            expr(index, out);
        }
    }
}

fn call(c: &ast::Call, out: &mut HashSet<u32>) {
    for a in &c.args {
        if let Arg::Inout(p) = a {
            place_base(p, out);
        }
    }
}

fn expr(e: &ast::Expr, out: &mut HashSet<u32>) {
    match &e.kind {
        ExprKind::Call(c) | ExprKind::ChainCall(c) => call(c, out),
        ExprKind::Await(w) => {
            if let ast::Wait::Task(c) = &**w {
                call(c, out);
            }
        }
        _ => {}
    }
    for x in expr_children(e) {
        expr(x, out);
    }
}
