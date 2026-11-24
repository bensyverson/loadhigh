//! `blit(picture, col, row)` (04 §7; question 520 (a), rulings ▸
//! Eighty-eighth round 7): the picture drawn as background tiles from cell
//! (col, row) of the first hardware map, through the write queue as one
//! entry per tile row of the picture's width, each cell the picture's tile
//! there. The picture's size in tiles is the typed AST's
//! (`AssetData::Picture`). A picture that would run past the map's right
//! or bottom edge is a debug check (question 573 (a); the checker refuses
//! the constant case, D-BLIT-OUTSIDE-MAP); one on a `double` map needs the
//! `double` lane, which queue.rs does not build (question 450).

use ldh_ir::ast::{AssetData, Expr};
use ldh_target::Write;

use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::screen::Cell;
use crate::trail::Env;
use crate::value::Val;

/// What a blit on a `double` map's background stops as.
const DOUBLE: &str = "a blit on a `double` map (the `double` lane)";

impl<'a> Exec<'_, 'a> {
    /// `blit(picture, col, row)` called as a statement.
    pub(crate) fn blit_stmt(
        &mut self,
        [picture, col, row]: [&'a Expr; 3],
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Flow<'a>> {
        let Val::Asset(picture) = self.value(picture, env, base)? else {
            return Err(Unsupported::new(crate::value::MISTYPED, at).into());
        };
        let col = self.value(col, env, base)?.int(at)?;
        let row = self.value(row, env, base)?.int(at)?;
        let (width, height) = match self
            .model
            .typed
            .assets
            .get(picture.index())
            .map(|a| &a.data)
        {
            Some(AssetData::Picture { tiles }) => (tiles.width, tiles.height),
            // A canvas blits as a picture does, its tiles numbered column
            // by column (canvas.rs).
            Some(AssetData::Canvas { size, .. }) => (size.width / 8, size.height / 8),
            _ => return Err(Unsupported::new(crate::value::MISTYPED, at).into()),
        };
        let canvas = self
            .model
            .canvases
            .place(picture)
            .map(|i| self.model.canvases.list[i]);
        if self.scene_map_is_double() {
            return Err(Unsupported::new(DOUBLE, at).into());
        }
        let maps = self.model.profile().maps;
        let fits = |start: i64, n: u16, of: u16| {
            u16::try_from(start)
                .ok()
                .filter(|s| u32::from(*s) + u32::from(n) <= u32::from(of))
        };
        let outside = || DebugCheck::BlitOutsideMap {
            col,
            row,
            width,
            height,
        };
        let (Some(c), Some(r0)) = (
            fits(col, width, maps.width_tiles),
            fits(row, height, maps.height_tiles),
        ) else {
            return Err(outside().into());
        };
        for r in 0..height {
            let address = maps.cell_address(0, c, r0 + r).ok_or_else(outside)?;
            let cells: Vec<Cell> = (0..width)
                .map(|c| match canvas {
                    Some(cv) => Cell::Canvas {
                        canvas: picture,
                        tile: cv.tile_at_cell(c as u8, r as u8),
                    },
                    None => Cell::Picture {
                        picture,
                        col: c,
                        row: r,
                    },
                })
                .collect();
            let w = Write {
                address,
                length: width,
            };
            self.queue_write(w, Some(&cells))?;
        }
        Ok(Flow::Next)
    }
}
