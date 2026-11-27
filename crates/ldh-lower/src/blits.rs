//! `blit(picture, col, row)` on the ROM (04 §7; question 520 (a);
//! patterns.md Errata 260): the picture queued on the visible lane from
//! cell (col, row) of the first hardware map, one entry a tile row of its
//! width, each cell its tile, as the interpreter queues it (ldh-interp
//! blit.rs). A picture named at the blit is a compile-time index
//! ([`BlitPicture::Fixed`]); one held in a place, a table cell or a call's
//! result, is read at run time ([`BlitPicture::Computed`]), its value the
//! picture's index among the program's pictures (03 ▸ Asset handles; 06 ▸
//! Optimization passes specializes a fixed one). Each picture a `blit`
//! names, or a computed handle could name, has its tiles placed in video
//! memory past the maps' tiles, in the background's ids ([`place`]), from
//! the art the host converted
//! (ldh-assets' `pictures`); one with no art shows the blank tile in every
//! cell, as the interpreter draws a picture it holds no art for.

use ldh_ir::ast::{self, Arg, AssetData, AssetId, Origin};
use ldh_ir::lir::{BLANK_TILE, BlitPicture, Op, Picture, PictureArt};

use crate::LowerError;
use crate::code::{Lower, ScriptCode};

fn unsupported(what: String) -> LowerError {
    LowerError::Unsupported {
        what,
        at: String::new(),
    }
}

/// Picture asset `a`'s index among the program's pictures, in declaration
/// order: [`Op::Blit`]'s and [`ldh_ir::lir::Program::pictures`]' index, and
/// the value a picture handle holds at run time (03 ▸ Asset handles).
pub(crate) fn picture_index(p: &ast::Program, a: AssetId) -> Option<usize> {
    matches!(p.assets.get(a.index())?.data, AssetData::Picture { .. }).then(|| {
        p.assets[..a.index()]
            .iter()
            .filter(|d| matches!(d.data, AssetData::Picture { .. }))
            .count()
    })
}

/// How many pictures the program declares: a canvas's picture's index is
/// past them.
pub(crate) fn picture_count(p: &ast::Program) -> usize {
    (p.assets.iter())
        .filter(|d| matches!(d.data, AssetData::Picture { .. }))
        .count()
}

impl Lower<'_> {
    /// `blit(picture, col, row)` called as a statement.
    pub(crate) fn blit_stmt(&mut self, o: &Origin, c: &ast::Call) -> Result<(), LowerError> {
        let [Arg::Value(p), Arg::Value(col), Arg::Value(row)] = c.args.as_slice() else {
            return Err(LowerError::Internal("a `blit` of other arguments".into()));
        };
        let picture = match p.kind {
            // A named canvas blits as a picture of its tile numbers, listed
            // after the pictures (canvases.rs ▸ pictures).
            ast::ExprKind::Name(ast::Name::Asset(a))
                if let Some(c) = crate::canvases::index(self.m.p, a) =>
            {
                BlitPicture::Fixed(picture_count(self.m.p) + c)
            }
            // D-BLIT-CANVAS-HANDLE refuses this in the checker (04 §7
            // Revision 1690); a typed AST built any other way stops here.
            _ if matches!(p.ty, ast::Type::Asset(ast::AssetKind::Canvas)) => {
                return Err(self.unsupported("a `blit` of a canvas held in a place", o));
            }
            ast::ExprKind::Name(ast::Name::Asset(a)) => BlitPicture::Fixed(
                picture_index(self.m.p, a)
                    .ok_or_else(|| LowerError::Internal("a `blit` of no picture".into()))?,
            ),
            // A handle held in a place or computed by a call: its value is
            // the picture's index among the program's pictures.
            _ => BlitPicture::Computed(self.expr(p)?),
        };
        if self.scene_map_double() {
            return Err(self.unsupported(
                "a `blit` on a `double` map (the `double` lane, question 450)",
                o,
            ));
        }
        let allow_tear = self.allow_tear("`blit`", o)?;
        let col = self.expr(col)?;
        let row = self.expr(row)?;
        self.op(
            o,
            Op::Blit {
                picture,
                col,
                row,
                allow_tear,
            },
        );
        Ok(())
    }
}

/// Every picture of `p` in declaration order, the ones a [`Op::Blit`] in
/// `code` draws with their tiles from tile `first` on, each from its art
/// in `art` (by name) where the host gave it; a picture no `blit` names
/// takes no tiles, but one a computed handle could select (any picture,
/// when some `blit`'s picture is computed) is placed as if named. Refused
/// by name past the 256 tiles one background map indexes.
pub(crate) fn place(
    p: &ast::Program,
    code: &[ScriptCode],
    art: &[PictureArt],
    first: usize,
    tile_bytes: usize,
) -> Result<Vec<Picture>, LowerError> {
    let mut any_computed = false;
    let used: Vec<usize> = code
        .iter()
        .flat_map(|c| &c.blocks)
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            Op::Blit {
                picture: BlitPicture::Fixed(picture),
                ..
            } => Some(*picture),
            Op::Blit {
                picture: BlitPicture::Computed(_),
                ..
            } => {
                any_computed = true;
                None
            }
            _ => None,
        })
        .collect();
    let mut next = first;
    let mut out = Vec::new();
    for d in &p.assets {
        let AssetData::Picture { tiles: size } = &d.data else {
            continue;
        };
        let index = out.len();
        let (Ok(width), Ok(height)) = (u8::try_from(size.width), u8::try_from(size.height)) else {
            return Err(unsupported(format!(
                "picture `{}` of {}x{} tiles (a side past a byte)",
                d.name, size.width, size.height
            )));
        };
        let cells = usize::from(width) * usize::from(height);
        let given = art
            .iter()
            .find(|a| a.name == d.name)
            .filter(|_| any_computed || used.contains(&index));
        let Some(given) = given else {
            out.push(Picture {
                name: d.name.clone(),
                width,
                height,
                first_tile: 0,
                tiles: Vec::new(),
                cells: vec![BLANK_TILE; cells],
            });
            continue;
        };
        if given.cells.len() != cells {
            return Err(unsupported(format!(
                "picture `{}`'s art of {} cells where it declares {width}x{height}",
                d.name,
                given.cells.len()
            )));
        }
        let count = given.tiles.len().div_ceil(tile_bytes);
        if next + count > 256 {
            return Err(unsupported(format!(
                "picture `{}`'s tiles past the 256 one background map indexes (from tile {next}, {count} tiles)",
                d.name
            )));
        }
        let numbers = given
            .cells
            .iter()
            .map(|&t| {
                let Some(t) = t else {
                    return Ok(BLANK_TILE);
                };
                u8::try_from(next + usize::from(t))
                    .ok()
                    .filter(|_| usize::from(t) < count)
                    .ok_or_else(|| {
                        LowerError::Internal(format!(
                            "picture `{}`: a cell of tile {t} of {count}",
                            d.name
                        ))
                    })
            })
            .collect::<Result<Vec<u8>, _>>()?;
        let mut tiles = given.tiles.clone();
        tiles.resize(count * tile_bytes, 0);
        out.push(Picture {
            name: d.name.clone(),
            width,
            height,
            first_tile: next as u16,
            tiles,
            cells: numbers,
        });
        next += count;
    }
    Ok(out)
}
