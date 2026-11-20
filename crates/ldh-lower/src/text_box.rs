//! A scene's `messages` box on the ROM (patterns.md Errata 112): which
//! boxes the window shows (a box from row Y > 0 down to the screen's last
//! row, from line 8Y), and where a fixed-layer cell is in the window's
//! map. Split from text_waits.rs.

use ldh_ir::ast::{Origin, SceneSetting, fixed_layer};

use crate::LowerError;
use crate::code::Lower;
use crate::model::Model;

/// The screen's rows (dmg).
const SCREEN_ROWS: u8 = 18;

/// How each scene shows its fixed layer through the window, for the
/// backend: a top HUD's rows (`hud_rows`), and the first row of a box
/// that runs down to the screen's last (`box_top`), as (hud rows, box
/// top). A box shows from line 8Y with objects on, as the interpreter
/// draws it (ldh-interp screen.rs ▸ top_hud_rows: only a top HUD turns
/// them off).
pub(crate) fn boxes(m: &Model<'_>) -> Result<Vec<(u8, u8)>, LowerError> {
    let mut out = Vec::with_capacity(m.scenes.len());
    for (si, &s) in m.scenes.iter().enumerate() {
        let d = &m.p.scenes[s.index()];
        let hud = crate::settings::hud_rows(m, si);
        let found = d.settings.iter().find_map(|x| match *x {
            SceneSetting::Messages {
                rows, at_row, font, ..
            } => Some((rows, at_row, font)),
            _ => None,
        });
        let refuse = |what: &str| LowerError::Unsupported {
            what: what.into(),
            at: m.at(&d.origin),
        };
        out.push(match found {
            None => (hud, 0),
            Some((_, _, Some(_))) => {
                return Err(refuse(
                    "a `messages … font` (a declared font is stage 5's)",
                ));
            }
            Some((rows, at_row, None))
                if hud == 0
                    && at_row > 0
                    && u16::from(at_row) + u16::from(rows) == u16::from(SCREEN_ROWS) =>
            {
                (0, at_row)
            }
            Some(_) if hud > 0 => {
                return Err(refuse(
                    "a `messages` box beside a top HUD (a second window segment)",
                ));
            }
            Some(_) => {
                return Err(refuse(
                    "a `messages` box that does not run down to the screen's last row, or starts at row 0 (its window split is not built)",
                ));
            }
        });
    }
    Ok(out)
}

/// The window map's row of fixed-layer row `row` in a scene shown as
/// `(hud, top)` by [`boxes`]: the same row, or `row − top` in a box.
fn window_row((_, top): (u8, u8), row: u16) -> Option<u16> {
    if top == 0 {
        Some(row)
    } else {
        row.checked_sub(u16::from(top))
    }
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
        let boxes = boxes(self.m)?;
        let scenes = self.run_scenes.clone().unwrap_or_default();
        let mut found = None;
        for s in scenes {
            let w = window_row(boxes[s], r).ok_or_else(|| {
                self.unsupported("a fixed-layer write above a message box's window", o)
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

    /// Whether a fixed-layer cell is placed apart from its row in some
    /// scene the code runs in (a box down to the last row).
    pub(crate) fn fixed_moved(&self) -> bool {
        let Ok(boxes) = boxes(self.m) else {
            return false;
        };
        let scenes = self.run_scenes.clone().unwrap_or_default();
        scenes.iter().any(|&s| boxes[s].1 > 0)
    }
}
