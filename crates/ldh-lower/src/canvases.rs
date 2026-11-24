//! Canvases on the cartridge (04 §7 ▸ Canvases; 06 ▸ Memory layout ▸
//! Canvases, Revision 1545). Which canvases a program has, their sizes,
//! which scene owns each and which scenes name each are
//! [`ldh_ir::canvas`]'s, the reading the interpreter takes too. Here:
//!
//! - **Where each lives**: a canvas a scene owns (not `saved`, named by
//!   that scene alone, no handle to it flowing: 04 Revision 1660) in its
//!   scene's arm of the union, page-aligned (memory.rs ▸ union); any
//!   other with the statics, as a `var` (statics.rs). Each is its buffer (`wCanvas_<name>`) and its dirty
//!   bits followed by the trickle's cursor (`wCanvasDirty_<name>`).
//! - **A canvas value** is its index among the program's canvases in
//!   declaration order, a `u8` the trace leaves out, as a picture's is.
//! - **The built-ins** are [`Op::CanvasDraw`] and [`Op::CanvasRead`] of
//!   that handle; a named canvas's `width` and `height` the checker folds
//!   already.

use ldh_ir::ast::{self, Arg, AssetData, AssetId, CanvasOp, Origin, declaration_order};
use ldh_ir::lir::{Canvas, CanvasDraw, CanvasRead, Op, Operand};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::model::Model;

/// The prefix of a canvas's buffer's word, before its name.
pub(crate) const BUFFER: &str = "wCanvas_";
/// The prefix of a canvas's dirty bits' and cursor's word.
pub(crate) const DIRTY: &str = "wCanvasDirty_";

/// One canvas: its shared reading, its name, the LIR scenes that own and
/// name it, and, for one kept with the statics, where.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub name: String,
    pub c: ldh_ir::canvas::Canvas,
    pub scene: Option<usize>,
    pub named_by: Vec<usize>,
    /// Its buffer's and its dirty bits' addresses, once placed.
    pub at: Option<(u16, u16)>,
}

impl Entry {
    /// The dirty bits' bytes and the cursor's two.
    pub fn dirty_bytes(&self) -> u16 {
        self.c.tiles().div_ceil(8) + 2
    }

    pub fn buffer_bytes(&self) -> u16 {
        self.c.tiles() * ldh_ir::canvas::TILE_BYTES as u16
    }
}

/// The program's canvases in declaration order.
pub(crate) fn of(m: &Model<'_>) -> Vec<Entry> {
    let set = ldh_ir::canvas::canvases(m.p);
    let lir = |s: ast::SceneId| m.scenes.iter().position(|&x| x == s);
    set.list
        .iter()
        .map(|c| Entry {
            name: m.p.assets[c.asset.index()].name.clone(),
            c: *c,
            scene: c.scene.and_then(lir),
            named_by: set.naming.scenes_naming(c.asset).filter_map(lir).collect(),
            at: None,
        })
        .collect()
}

/// Canvas asset `a`'s index among the program's canvases, in declaration
/// order: the value its handle holds at run time.
pub(crate) fn index(p: &ast::Program, a: AssetId) -> Option<usize> {
    let target = p.assets.get(a.index())?;
    matches!(target.data, AssetData::Canvas { .. }).then_some(())?;
    declaration_order(p)
        .into_iter()
        .filter(|d| matches!(d.data, AssetData::Canvas { .. }))
        .position(|d| std::ptr::eq(d, target))
}

/// The statics' words of each canvas that is not one scene's, placed by
/// `word` (name, bytes) in declaration order.
pub(crate) fn place_statics(list: &mut [Entry], word: &mut dyn FnMut(String, u16) -> u16) {
    for e in list.iter_mut().filter(|e| e.scene.is_none()) {
        let buffer = word(format!("{BUFFER}{}", e.name), e.buffer_bytes());
        let dirty = word(format!("{DIRTY}{}", e.name), e.dirty_bytes());
        e.at = Some((buffer, dirty));
    }
}

/// The LIR's canvases: each placed with the statics or, a scene's own, at
/// its place in `arm` (memory.rs ▸ union, in `list`'s order), its tiles
/// from video-memory tile `first` on, each canvas after the last. Refused
/// past the 256 tiles one background map indexes.
pub(crate) fn lir(
    list: &[Entry],
    arm: &[(u16, u16)],
    first: usize,
) -> Result<Vec<Canvas>, LowerError> {
    let mut arm = arm.iter();
    let mut next = first;
    let mut out = Vec::with_capacity(list.len());
    for e in list {
        let (buffer, dirty) = match e.at {
            Some(at) => at,
            None => *arm
                .next()
                .ok_or_else(|| LowerError::Internal(format!("canvas `{}` unplaced", e.name)))?,
        };
        let tiles = usize::from(e.c.tiles());
        if next + tiles > 256 {
            return Err(LowerError::Limit {
                what: format!(
                    "canvas `{}`'s {tiles} tiles, from tile {next}, run past the 256 tiles one background map indexes: \
                     every canvas of every scene is placed at once, after the {first} {taken} the blank tile, \
                     font glyphs, maps, sprites and pictures take, so all the canvases together must fit in {}",
                    e.name,
                    256usize.saturating_sub(first),
                    taken = if first == 1 { "tile" } else { "tiles" },
                ),
                remedy: "make a canvas smaller, or draw into one canvas from both scenes"
                    .to_owned(),
            });
        }
        out.push(Canvas {
            name: e.name.clone(),
            cols: e.c.cols,
            rows: e.c.rows,
            buffer,
            dirty,
            first_tile: next as u16,
            saved: e.c.saved,
            scene: e.scene,
            named_by: e.named_by.clone(),
        });
        next += tiles;
    }
    Ok(out)
}

/// Each canvas as the picture a `blit` of it draws, after the declared
/// pictures: its cells' tile numbers, tile (col, row) being col × rows +
/// row from its first slot (ldh-ir canvas.rs ▸ tile_at_cell), rows top to
/// bottom; no tiles of its own to load, since the trickle lands them.
pub(crate) fn pictures(list: &[Canvas]) -> Vec<ldh_ir::lir::Picture> {
    list.iter()
        .map(|c| ldh_ir::lir::Picture {
            name: c.name.clone(),
            width: c.cols,
            height: c.rows,
            first_tile: c.first_tile,
            tiles: Vec::new(),
            cells: (0..c.rows)
                .flat_map(|r| {
                    (0..c.cols).map(move |col| {
                        (c.first_tile + u16::from(col) * u16::from(c.rows) + u16::from(r)) as u8
                    })
                })
                .collect(),
        })
        .collect()
}

impl Lower<'_> {
    /// A drawing built-in called as a statement.
    pub(crate) fn canvas_draw(
        &mut self,
        o: &Origin,
        op: CanvasOp,
        c: &ast::Call,
    ) -> Result<(), LowerError> {
        let draw = match op {
            CanvasOp::Plot => CanvasDraw::Plot,
            CanvasOp::Hline => CanvasDraw::Hline,
            CanvasOp::Vline => CanvasDraw::Vline,
            CanvasOp::Fill => CanvasDraw::Fill,
            CanvasOp::Stamp => return self.canvas_stamp(o, c),
            _ => return Err(LowerError::Internal("a canvas read as a statement".into())),
        };
        let (canvas, args) = self.canvas_args(o, c, draw.arity())?;
        self.op(o, Op::CanvasDraw { draw, canvas, args });
        Ok(())
    }

    /// `stamp(c, s, frame, x, y)`: the sprite is a constant, its index
    /// among the program's sprites (stamps.rs bakes its frames), so the
    /// op's arguments are that, the frame, x and y.
    fn canvas_stamp(&mut self, o: &Origin, c: &ast::Call) -> Result<(), LowerError> {
        let [
            Arg::Value(handle),
            Arg::Value(_),
            Arg::Value(frame),
            Arg::Value(x),
            Arg::Value(y),
        ] = c.args.as_slice()
        else {
            return Err(LowerError::Internal("a `stamp` of other arguments".into()));
        };
        // D-STAMP-SPRITE-HANDLE refuses this in the checker (04 §7
        // Revision 1923); a typed AST built any other way stops here.
        let Some(a) = ldh_ir::canvas::stamps::sprite_of(c) else {
            return Err(self.unsupported(
                "a `stamp` of a sprite held in a place (name the sprite at the call)",
                o,
            ));
        };
        let decl = &self.m.p.assets[a.index()];
        if !decl.parts.is_empty() {
            return Err(self.unsupported(
                &format!(
                    "a `stamp` of the parted sprite `{}` (its look changes at run time)",
                    decl.name
                ),
                o,
            ));
        }
        let index = ldh_ir::canvas::stamps::sprite_index(self.m.p, a)
            .ok_or_else(|| LowerError::Internal("a `stamp` of no sprite".into()))?;
        let canvas = self.expr(handle)?;
        let mut args = vec![Operand::Imm {
            value: index as i64,
            ty: Scalar::U8,
        }];
        for e in [frame, x, y] {
            let v = self.expr(e)?;
            if v.ty().bytes() != 1 {
                return Err(LowerError::Internal(
                    "a canvas built-in's argument wider than a byte".into(),
                ));
            }
            args.push(v);
        }
        self.op(
            o,
            Op::CanvasDraw {
                draw: CanvasDraw::Stamp,
                canvas,
                args,
            },
        );
        Ok(())
    }

    /// A reading built-in or field into `dst`.
    pub(crate) fn canvas_read_into(
        &mut self,
        o: &Origin,
        op: CanvasOp,
        c: &ast::Call,
        dst: Operand,
    ) -> Result<(), LowerError> {
        let read = match op {
            CanvasOp::InkAt => CanvasRead::InkAt,
            CanvasOp::Extent => CanvasRead::Extent,
            CanvasOp::Width => CanvasRead::Width,
            CanvasOp::Height => CanvasRead::Height,
            CanvasOp::Pending => CanvasRead::Pending,
            _ => return Err(LowerError::Internal("a canvas drawing as a value".into())),
        };
        let (canvas, args) = self.canvas_args(o, c, read.arity())?;
        self.op(
            o,
            Op::CanvasRead {
                read,
                canvas,
                args,
                dst,
            },
        );
        Ok(())
    }

    /// The handle and the `n` arguments after it, each one byte.
    fn canvas_args(
        &mut self,
        o: &Origin,
        c: &ast::Call,
        n: usize,
    ) -> Result<(Operand, Vec<Operand>), LowerError> {
        let mut vals = Vec::with_capacity(c.args.len());
        for a in &c.args {
            match a {
                Arg::Value(v) => vals.push(v),
                Arg::Inout(_) => return Err(self.unsupported("an `&` argument", o)),
            }
        }
        let Some((handle, rest)) = vals.split_first() else {
            return Err(LowerError::Internal(
                "a canvas built-in of no canvas".into(),
            ));
        };
        if rest.len() != n {
            return Err(LowerError::Internal(format!(
                "a canvas built-in of {} arguments where it takes {n}",
                rest.len()
            )));
        }
        let canvas = self.expr(handle)?;
        let mut args = Vec::with_capacity(n);
        for e in rest {
            let v = self.expr(e)?;
            if v.ty().bytes() != 1 {
                return Err(LowerError::Internal(
                    "a canvas built-in's argument wider than a byte".into(),
                ));
            }
            args.push(v);
        }
        Ok((canvas, args))
    }
}
