//! The fixed layer on the ROM (patterns.md Errata 112, 229): which screen
//! rows each scene's window shows, a top HUD's and its overlay's, a bottom
//! HUD's and the `messages` box's, as window segments (04 §7), and where a
//! fixed-layer cell is in the window's map. Split from text_waits.rs.

use ldh_ir::ast::{Origin, fixed_layer};

use crate::LowerError;
use crate::code::Lower;
use crate::model::Model;

/// How a scene shows its fixed layer through the window, for the backend:
/// its top HUD's rows, above which objects are off (ldh-interp screen.rs ▸
/// top_hud_rows), and the screen rows the window shows, bit r for row r
/// (ldh-target's `FixedLayer::rows`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Window {
    pub hud_top: u8,
    pub rows: u32,
}

/// Each scene's [`Window`]. A box's font is its say's (text_waits.rs).
pub(crate) fn windows(m: &Model<'_>) -> Result<Vec<Window>, LowerError> {
    let screen = &m.profile().screen;
    let mut out = Vec::with_capacity(m.scenes.len());
    for &s in &m.scenes {
        let d = &m.p.scenes[s.index()];
        let layer = fixed_layer(&d.settings);
        let rows = layer
            .rows(screen)
            .into_iter()
            .filter(|&r| r < 32)
            .fold(0u32, |acc, r| acc | 1 << r);
        out.push(Window {
            hud_top: layer.hud_top,
            rows,
        });
    }
    Ok(out)
}

impl Lower<'_> {
    /// The cell (`col`, `row`) of the fixed layer in the window's map of
    /// every scene the code runs in, or refused by name where they differ
    /// or it is off the map (patterns.md Errata 112), or where its row is
    /// not shown ([`Lower::fixed_run`]).
    pub(crate) fn fixed_cell(&self, col: i64, row: i64, o: &Origin) -> Result<u16, LowerError> {
        self.fixed_run(col, row, 1, o)
    }

    /// [`Lower::fixed_cell`] of a run of `n` glyphs from (`col`, `row`),
    /// refused by name where a row it reaches, running on from the map's
    /// last column into the next, is none of the rows the fixed layer of a
    /// scene the code runs in shows, which stops the interpreter
    /// (ldh-interp draw.rs ▸ fixed_rows_shown, FixedRowUndeclared): every
    /// such cell is known here (review rv163 F2; patterns.md Errata 150).
    pub(crate) fn fixed_run(
        &self,
        col: i64,
        row: i64,
        n: usize,
        o: &Origin,
    ) -> Result<u16, LowerError> {
        self.fixed_rows_shown(col, row, n, o)?;
        let off = || self.unsupported("a write outside the map", o);
        let (c, r) = u16::try_from(col)
            .ok()
            .zip(u16::try_from(row).ok())
            .ok_or_else(off)?;
        let windows = windows(self.m)?;
        let scenes = self.run_scenes.clone().unwrap_or_default();
        let mut found = None;
        for s in scenes {
            let w = ldh_ir::lir::window_row(windows[s].rows, r).ok_or_else(|| {
                self.unsupported("a fixed-layer write on a row the window does not show", o)
            })?;
            if found.is_some_and(|f| f != w) {
                return Err(self.unsupported(
                    "a fixed-layer write in code that runs in scenes whose windows place it apart",
                    o,
                ));
            }
            found = Some(w);
        }
        let w = found.unwrap_or(r);
        self.m.profile().maps.cell_address(1, c, w).ok_or_else(off)
    }

    /// The interpreter's fixed_rows_shown, judged in every scene the code
    /// runs in.
    fn fixed_rows_shown(&self, col: i64, row: i64, n: usize, o: &Origin) -> Result<(), LowerError> {
        let profile = self.m.profile();
        let width = i64::from(profile.maps.width_tiles);
        let reach = match (col, i64::try_from(n)) {
            (0.., Ok(n @ 1..)) if col < width => (col + n - 1) / width,
            _ => 0,
        };
        for s in self.run_scenes.clone().unwrap_or_default() {
            let d = &self.m.p.scenes[self.m.scenes[s].index()];
            let rows = fixed_layer(&d.settings).rows(&profile.screen);
            for r in row..=row.saturating_add(reach) {
                if !u16::try_from(r).is_ok_and(|r| rows.contains(&r)) {
                    return Err(self.unsupported(
                        "a fixed-layer write on a row a scene it runs in does not show (the interpreter stops there: fixed_row_undeclared)",
                        o,
                    ));
                }
            }
        }
        Ok(())
    }

    /// Whether the fixed layer of some scene the code runs in shows `row`.
    pub(crate) fn fixed_row_shown_somewhere(&self, row: i64) -> bool {
        let profile = self.m.profile();
        self.run_scenes
            .clone()
            .unwrap_or_default()
            .iter()
            .any(|&s| {
                let d = &self.m.p.scenes[self.m.scenes[s].index()];
                let rows = fixed_layer(&d.settings).rows(&profile.screen);
                u16::try_from(row).is_ok_and(|r| rows.contains(&r))
            })
    }

    /// Whether a fixed-layer cell is placed apart from its row in some
    /// scene the code runs in: its window shows rows that are not the
    /// screen's first ones, so a row's next window row is not its next.
    pub(crate) fn fixed_moved(&self) -> bool {
        let Ok(windows) = windows(self.m) else {
            return false;
        };
        let scenes = self.run_scenes.clone().unwrap_or_default();
        scenes
            .iter()
            .any(|&s| windows[s].rows & windows[s].rows.wrapping_add(1) != 0)
    }
}
