//! Where a program stamps (04 §7 ▸ Canvases, Revision 1860): every call of
//! `stamp(c, s, frame, x, y)` in a scene's, a kind's or a callable's code,
//! reached or not, so a host knows to convert the sprite art a run needs
//! and the lowering which sprites' frames to bake.

use crate::ast::{
    self, Arg, AssetId, Block, Builtin, Call, Callee, CanvasOp, Expr, ExprKind, Name, Program,
    StmtKind,
};
use crate::reach::visit;

/// Every `stamp` call of `p`, in scenes, kinds and callables.
pub fn calls(p: &Program) -> Vec<&Call> {
    fn block<'p>(b: &'p Block, out: &mut Vec<&'p Call>) {
        visit(b, &mut |s| {
            if let StmtKind::Call(c) = &s.kind
                && matches!(c.callee, Callee::Builtin(Builtin::Canvas(CanvasOp::Stamp)))
            {
                out.push(c);
            }
        });
    }
    let mut out = Vec::new();
    for s in &p.scenes {
        s.handlers
            .iter()
            .for_each(|h| block(&h.body.block, &mut out));
        block(&s.script.block, &mut out);
    }
    for k in &p.kinds {
        k.handlers
            .iter()
            .for_each(|h| block(&h.body.block, &mut out));
        block(&k.script.block, &mut out);
    }
    for c in &p.callables {
        block(&c.body.block, &mut out);
    }
    out
}

/// The sprite a `stamp` call names, when its sprite argument is a
/// declared sprite's name; None for one held in a place, which the checker
/// refuses (D-STAMP-SPRITE-HANDLE), so only an unchecked tree has one.
pub fn sprite_of(c: &Call) -> Option<AssetId> {
    match c.args.get(1)? {
        Arg::Value(Expr {
            kind: ExprKind::Name(Name::Asset(a)),
            ..
        }) => Some(*a),
        _ => None,
    }
}

/// Whether `p` calls `stamp` anywhere.
pub fn any(p: &Program) -> bool {
    !calls(p).is_empty()
}

/// A sprite's place among the program's sprites in the typed AST's order
/// (by name, as `picture_index` counts pictures):
/// `stamp`'s sprite operand and [`crate::lir::Program::stamps`]' index.
pub fn sprite_index(p: &ast::Program, a: AssetId) -> Option<usize> {
    let sprite = |d: &ast::AssetDecl| matches!(d.data, ast::AssetData::Sprite { .. });
    sprite(p.assets.get(a.index())?)
        .then(|| p.assets[..a.index()].iter().filter(|d| sprite(d)).count())
}
