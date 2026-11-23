//! A canvas's built-ins' names, `blit`'s canvas, and its read-only fields
//! (03 ▸ A canvas, Revision 1542): `width` and
//! `height`, `u8`, its size in pixels, and `pending`, a `bool`. Through a
//! handle each is `Builtin::Canvas` of the handle; on a canvas named by its
//! declaration the sides are constants, as an array's `len` is (03 ▸
//! Arrays), and `pending` reads that canvas. Any other member is
//! D-UNKNOWN-NAME, with the nearest field; a write is D-BUILTIN-READONLY
//! (place_base.rs).

use ldh_ir::ast::{
    Arg as IrArg, AssetKind, Builtin, Call as IrCall, Callee as IrCallee, CanvasOp, Expr as Typed,
    ExprKind as TKind, Name, Origin, Type,
};
use ldh_tables::{Scalar, Value};

use super::super::tree::{Call, Ident, Place};
use super::{Elab, Reported, Val};
use crate::builtins::CANVAS_FIELDS;

/// The field `name` names, and its type.
fn field(name: &str) -> Option<(CanvasOp, Type)> {
    Some(match name {
        "width" => (CanvasOp::Width, Type::U8),
        "height" => (CanvasOp::Height, Type::U8),
        "pending" => (CanvasOp::Pending, Type::BOOL),
        _ => return None,
    })
}

/// The canvas built-in named `name` (builtins.rs ▸ CANVAS_DRAWS,
/// CANVAS_READS).
pub(super) fn built_in(name: &str) -> Option<CanvasOp> {
    Some(match name {
        "plot" => CanvasOp::Plot,
        "hline" => CanvasOp::Hline,
        "vline" => CanvasOp::Vline,
        "stamp" => CanvasOp::Stamp,
        "fill" => CanvasOp::Fill,
        "ink_at" => CanvasOp::InkAt,
        "extent" => CanvasOp::Extent,
        _ => return None,
    })
}

/// Field `op` read through handle `base`.
fn through(op: CanvasOp, base: Typed) -> TKind {
    TKind::Call(IrCall {
        callee: IrCallee::Builtin(Builtin::Canvas(op)),
        args: vec![IrArg::Value(base)],
    })
}

impl<'a> Elab<'a, '_> {
    /// Whether call `c`'s first argument is a canvas, typed quietly, so its
    /// binding reports what it would (tile_calls.rs ▸ map_tile_type):
    /// `blit` takes a canvas wherever it takes a picture (03 ▸ A canvas).
    pub(super) fn canvas_first(&mut self, c: &Call<'a>) -> bool {
        let Some(first) = c.args.first().and_then(super::call_args::written_value) else {
            return false;
        };
        let quiet = std::mem::replace(&mut self.quiet, true);
        let v = self.synth(first);
        self.quiet = quiet;
        matches!(
            v,
            Val::Typed(Typed {
                ty: Type::Asset(AssetKind::Canvas),
                ..
            })
        )
    }

    /// Member `f` of canvas handle `e`, at `at`: its node and type.
    #[allow(clippy::type_complexity)]
    pub(super) fn canvas_field(
        &mut self,
        e: &Typed,
        f: Ident<'a>,
        at: Origin,
    ) -> Result<(Box<dyn FnOnce(Box<Typed>) -> TKind>, Type), Reported> {
        match field(f.text) {
            Some((op, ty)) => Ok((Box::new(move |base| through(op, *base)), ty)),
            None => {
                let written = self.text(e.origin).to_owned();
                Err(self.canvas_lacks(&written, f, at))
            }
        }
    }

    /// `d.m` for canvas `d` named by its declaration, `d` at `base`: a side
    /// as its constant, `pending` read through the canvas's handle.
    pub(super) fn named_canvas_member(
        &mut self,
        origin: Origin,
        base: Origin,
        d: &str,
        m: Ident<'a>,
        at: Origin,
    ) -> Val {
        let Some((op, ty)) = field(m.text) else {
            let why = self.canvas_lacks(d, m, at);
            return Val::unknown(origin, why);
        };
        let side = match op {
            CanvasOp::Width => self.decls.canvas_sizes.get(d).map(|s| s.width),
            CanvasOp::Height => self.decls.canvas_sizes.get(d).map(|s| s.height),
            _ => None,
        };
        // A side past a `u8` is D-CANVAS-SIZE's, so no constant stands for
        // it: the read goes through the handle, typed as the field is.
        if let Some(n) = side.filter(|&n| n <= 255) {
            return Val::Typed(Typed {
                ty,
                origin,
                kind: TKind::Const(Value::new(i64::from(n), Scalar::U8)),
            });
        }
        let Some((id, _)) = self.decls.asset(d) else {
            let why = self.defect(origin, format!("a canvas with no id: {d}"));
            return Val::unknown(origin, why);
        };
        let handle = Typed {
            ty: Type::Asset(AssetKind::Canvas),
            origin: base,
            kind: TKind::Name(Name::Asset(id)),
        };
        Val::Typed(Typed {
            ty,
            origin,
            kind: through(op, handle),
        })
    }

    /// Place `p` through member `f` of a canvas: D-BUILTIN-READONLY over
    /// the place up to `f` where `f` is a field (a write, a compound
    /// assignment, a lend), else D-UNKNOWN-NAME at `f`.
    pub(super) fn canvas_place(&mut self, p: &Place<'a>, f: Ident<'a>) -> Reported {
        let src = self.files[p.origin.file.0 as usize].source();
        let written = src[p.origin.span.start as usize..f.span.start as usize]
            .trim()
            .trim_end_matches('.')
            .trim_end()
            .to_owned();
        let at = super::members::ident_origin(p.origin, f.span);
        if field(f.text).is_none() {
            return self.canvas_lacks(&written, f, at);
        }
        let mut upto = p.origin;
        upto.span.end = f.span.end;
        let text = format!("{written}.{}", f.text);
        let d = self.catalog(ldh_diag::Code::BuiltinReadonly, upto, &[("place", &text)]);
        self.report(d)
    }

    /// D-UNKNOWN-NAME for member `m` of canvas `written`, with the nearest
    /// of its three fields.
    fn canvas_lacks(&mut self, written: &str, m: Ident<'a>, at: Origin) -> Reported {
        let near = crate::nearest::closest(m.text, CANVAS_FIELDS.into_iter())
            .into_iter()
            .map(|f| format!("{written}.{f}"))
            .collect::<Vec<_>>();
        self.unknown_named(&format!("{written}.{}", m.text), &near, at)
    }
}
