//! D-BLIT-CANVAS-HANDLE (04 §7 ▸ Canvases, Revision 1661; 08 Revision
//! 1690): a `blit` of a canvas held in a variable or place, which names no
//! canvas at the call. D-BLIT-OUTSIDE-MAP (rulings ▸ Eighty-ninth round 5, question 573 (a)):
//! a `blit(picture, col, row)`, or a canvas's (08 Revision 1598), the checker can see runs past the hardware
//! map's right or bottom edge. Each queue entry is one tile row, so a row
//! that crosses the map's last column would run on into the next map row,
//! and rows past the last row into the next map or out of video memory.
//! For a named picture, a column or a row that is a constant from which
//! the picture's width or height runs past the map is refused at that
//! coordinate, each axis alone; a picture wider or taller than the map is
//! refused at the picture, wherever it starts. What is not known until the
//! run is the interpreter's debug check, `blit_outside_map`, as
//! D-TEXT-OUTSIDE-MAP's is (text_bounds.rs).

use ldh_diag::Code;
use ldh_ir::ast::{
    Arg as IrArg, AssetKind, Builtin, Call as IrCall, Callee as IrCallee, Expr as Typed,
    ExprKind as TKind, Name as IrName, Origin, Type,
};

use super::{Elab, Reported, Val};

impl Elab<'_, '_> {
    /// `blit(…)` at `origin`, its arguments typed: the call, or its
    /// refusal.
    pub(super) fn blitted(&mut self, origin: Origin, ret: Type, args: Vec<IrArg>) -> Val {
        if let [IrArg::Value(p), IrArg::Value(col), IrArg::Value(row)] = args.as_slice()
            && let Err(why) = self
                .blit_named(p)
                .and_then(|()| self.blit_bounds(p, col, row))
        {
            return Val::Typed(self.error_expr_of(origin, ret, why));
        }
        Val::Typed(Typed {
            ty: ret,
            origin,
            kind: TKind::Call(IrCall {
                callee: IrCallee::Builtin(Builtin::Blit),
                args,
            }),
        })
    }

    /// A canvas `p` blitted must be named at the call: a scene shows the
    /// canvas whose name it writes, and a handle's canvas is not one any
    /// scene names (04 §7 ▸ Canvases), so its tiles have no slots there.
    fn blit_named(&mut self, p: &Typed) -> Result<(), Reported> {
        if p.ty != Type::Asset(AssetKind::Canvas) || matches!(p.kind, TKind::Name(IrName::Asset(_)))
        {
            return Ok(());
        }
        let handle = self.text(p.origin).trim().to_owned();
        let d = self.catalog(Code::BlitCanvasHandle, p.origin, &[("handle", &handle)]);
        Err(self.report(d))
    }

    /// Picture `p` blitted from (`col`, `row`): refused where the checker
    /// can see it runs past the map.
    fn blit_bounds(&mut self, p: &Typed, col: &Typed, row: &Typed) -> Result<(), Reported> {
        let TKind::Name(IrName::Asset(id)) = p.kind else {
            return Ok(());
        };
        let name = self.decls.assets.name(id.0);
        // A canvas is blitted as a picture is (03 ▸ A canvas): its sides
        // are whole tiles, or D-CANVAS-SIZE refuses it.
        let canvas = self
            .decls
            .canvas_sizes
            .get(name)
            .map(|px| ldh_ir::ast::Size {
                width: px.width / 8,
                height: px.height / 8,
            });
        let (kind, tiles) = match (self.decls.picture_tiles.get(name), canvas) {
            (Some(t), _) => ("picture", *t),
            (None, Some(t)) => ("canvas", t),
            (None, None) => return Ok(()),
        };
        let maps = &crate::check_sources::DEFAULT_TARGET.profile().maps;
        for (axis, n, size, at) in [
            (Axis::Column, tiles.width, maps.width_tiles, col),
            (Axis::Row, tiles.height, maps.height_tiles, row),
        ] {
            let (n, size) = (u32::from(n), u32::from(size));
            if n > size {
                return Err(self.larger_than_map(p.origin, (kind, name), axis, n, size));
            }
            let Some(v) = self.constant_value(at).and_then(|v| u32::try_from(v).ok()) else {
                continue;
            };
            if v + n > size {
                let d = self.catalog(
                    Code::BlitOutsideMap,
                    at.origin,
                    &[
                        ("kind", kind),
                        ("name", name),
                        ("n", &n.to_string()),
                        ("extent", axis.extent()),
                        ("axis", axis.word()),
                        ("value", &v.to_string()),
                        ("target", target()),
                        ("last", &(size - 1).to_string()),
                        ("max", &(size - n).to_string()),
                    ],
                );
                // The last start that fits, where the coordinate is written
                // as a literal: the picture moves, so a suggestion.
                let d = match crate::expr::parse_int(self.text(at.origin)) {
                    Some(_) => self.suggesting(d, at.origin, &(size - n).to_string()),
                    None => d,
                };
                return Err(self.report(d));
            }
        }
        Ok(())
    }

    /// A picture (or a canvas, `kind`) `n` tiles along `axis`, more than
    /// the map's `size`.
    fn larger_than_map(
        &mut self,
        at: Origin,
        (kind, name): (&str, &str),
        axis: Axis,
        n: u32,
        size: u32,
    ) -> Reported {
        let d = self.catalog_also(
            Code::BlitOutsideMap,
            at,
            &[
                ("kind", kind),
                ("name", name),
                ("n", &n.to_string()),
                ("extent", axis.extent()),
                ("axis", axis.word()),
                ("target", target()),
                ("size", &size.to_string()),
                ("max", "0"),
            ],
        );
        let d = d.with_remedy(format!(
            "draw {name} at most {size} tiles {}, {} pixels, to blit it",
            axis.extent(),
            size * 8
        ));
        self.report(d)
    }
}

/// A map coordinate's axis.
#[derive(Clone, Copy)]
enum Axis {
    Column,
    Row,
}

impl Axis {
    fn word(self) -> &'static str {
        match self {
            Axis::Column => "column",
            Axis::Row => "row",
        }
    }

    /// The picture's extent along this axis.
    fn extent(self) -> &'static str {
        match self {
            Axis::Column => "wide",
            Axis::Row => "tall",
        }
    }
}

/// The name of the target the checker checks for.
fn target() -> &'static str {
    crate::check_sources::DEFAULT_TARGET.profile().target.name()
}
