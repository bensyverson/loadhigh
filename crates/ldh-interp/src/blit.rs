//! `blit(picture, col, row)` (04 §7; question 520 (a), rulings ▸
//! Eighty-eighth round 7): the picture drawn as background tiles from cell
//! (col, row) of the first hardware map, through the write queue as one
//! entry per tile row of the picture's width, each cell the picture's tile
//! there. The picture's size in tiles is the typed AST's
//! (`AssetData::Picture`). A picture that would run past the map's right
//! or bottom edge stops the run, since what the ROM writes there is open
//! (question 573); one on a `double` map needs the `double` lane, which
//! queue.rs does not build (question 450).

use ldh_ir::ast::{AssetData, Expr};
use ldh_target::Write;

use crate::error::{R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::screen::Cell;
use crate::trail::Env;
use crate::value::Val;

/// What a blit past the hardware map's right or bottom edge stops as.
const PAST_EDGE: &str = "a blit past the hardware map's edge";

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
        let Some(AssetData::Picture { tiles }) = self
            .model
            .typed
            .assets
            .get(picture.index())
            .map(|a| &a.data)
        else {
            return Err(Unsupported::new(crate::value::MISTYPED, at).into());
        };
        let (width, height) = (tiles.width, tiles.height);
        if self.scene_map_is_double() {
            return Err(Unsupported::new(DOUBLE, at).into());
        }
        let maps = self.model.profile().maps;
        let fits = |start: i64, n: u16, of: u16| {
            u16::try_from(start)
                .ok()
                .filter(|s| u32::from(*s) + u32::from(n) <= u32::from(of))
        };
        let (Some(col), Some(row)) = (
            fits(col, width, maps.width_tiles),
            fits(row, height, maps.height_tiles),
        ) else {
            return Err(Unsupported::new(PAST_EDGE, at).into());
        };
        for r in 0..height {
            let address = maps
                .cell_address(0, col, row + r)
                .ok_or_else(|| Unsupported::new(PAST_EDGE, at))?;
            let cells: Vec<Cell> = (0..width)
                .map(|c| Cell::Picture {
                    picture,
                    col: c,
                    row: r,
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
