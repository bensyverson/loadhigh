//! D-STAMP-SPRITE-HANDLE (04 §7 ▸ Canvases, Revision 1860; 08 Revision
//! 1923): a `stamp` whose sprite is held in a variable or place. The
//! cartridge bakes the frames of each sprite a `stamp` names, so the sprite
//! must be named at the call; the interpreter could draw a held one, which
//! left the two executors disagreeing until the lowering stopped it.

use ldh_diag::Code;
use ldh_ir::ast::{
    Arg as IrArg, AssetKind, Builtin, Call as IrCall, Callee as IrCallee, CanvasOp, Expr as Typed,
    ExprKind as TKind, Name as IrName, Origin, Type,
};

use super::{Elab, Val};

impl Elab<'_, '_> {
    /// `stamp(…)` at `origin`, its arguments typed: the call, or its
    /// refusal. The arguments after the sprite are not judged beside it.
    pub(super) fn stamped(&mut self, origin: Origin, ret: Type, args: Vec<IrArg>) -> Val {
        if let Some(IrArg::Value(s)) = args.get(1)
            && let Err(why) = self.stamp_named(s)
        {
            return Val::Typed(self.error_expr_of(origin, ret, why));
        }
        Val::Typed(Typed {
            ty: ret,
            origin,
            kind: TKind::Call(IrCall {
                callee: IrCallee::Builtin(Builtin::Canvas(CanvasOp::Stamp)),
                args,
            }),
        })
    }

    /// Sprite `s` stamped must be the name of a declared sprite: a handle
    /// is a run-time value, and the sheet baked for it is chosen by the
    /// name written at the call.
    fn stamp_named(&mut self, s: &Typed) -> Result<(), super::Reported> {
        if s.ty != Type::Asset(AssetKind::Sprite) || matches!(s.kind, TKind::Name(IrName::Asset(_)))
        {
            return Ok(());
        }
        let handle = self.text(s.origin).trim().to_owned();
        let d = self.catalog(Code::StampSpriteHandle, s.origin, &[("handle", &handle)]);
        Err(self.report(d))
    }
}
